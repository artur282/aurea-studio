//! Voice catalog downloads for Aurea Studio.
//!
//! Voices come from the public `rhasspy/piper-voices` index on Hugging Face and
//! the Piper runtime comes from the official GitHub release. Both are verified
//! before they are published into the workspace: voices by MD5 and size, Piper
//! by extracting the archive and checking that the binary runs.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use aurea_core::CoreError;
use aurea_tts::{inspect_voice, VoiceInfo};
use flate2::read::GzDecoder;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

/// Piper release used for the managed runtime.
pub const PIPER_RELEASE: &str = "2023.11.14-2";
/// Base URL of the public Piper voice repository.
pub const VOICE_BASE_URL: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/main/";
/// The voice index published by the Piper project.
pub const CATALOG_URL: &str =
    "https://huggingface.co/rhasspy/piper-voices/resolve/main/voices.json";
/// Cache file name inside the voices directory.
pub const CATALOG_FILE: &str = "catalog.json";

/// Download progress for CLI and UI rendering.
#[derive(Debug, Clone, Default)]
pub struct DownloadProgress {
    pub message: String,
    pub received: u64,
    pub total: u64,
}

/// The public voice index, keyed by voice id.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VoiceCatalog {
    pub entries: BTreeMap<String, CatalogEntry>,
}

/// One voice in the catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub num_speakers: u32,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub language: CatalogLanguage,
    #[serde(default)]
    pub files: BTreeMap<String, CatalogFile>,
}

/// Language metadata of a voice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogLanguage {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub name_native: String,
    #[serde(default)]
    pub name_english: String,
}

/// Size and checksum of one downloadable file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogFile {
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub md5_digest: String,
}

impl VoiceCatalog {
    pub fn parse(json: &str) -> Result<Self, CoreError> {
        serde_json::from_str(json)
            .map_err(|error| CoreError::InvalidInput(format!("invalid voice catalog: {error}")))
    }

    /// Downloads the index from Hugging Face.
    pub fn fetch() -> Result<Self, CoreError> {
        let body = ureq::get(CATALOG_URL)
            .call()
            .map_err(network)?
            .body_mut()
            .read_to_string()
            .map_err(network)?;
        Self::parse(&body)
    }

    /// Loads the cached index, downloading it when missing or when `refresh`.
    pub fn load(voices_root: &Path, refresh: bool) -> Result<Self, CoreError> {
        let path = voices_root.join(CATALOG_FILE);
        if !refresh {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(catalog) = Self::parse(&text) {
                    return Ok(catalog);
                }
            }
        }
        let catalog = Self::fetch()?;
        std::fs::create_dir_all(voices_root)?;
        let json = serde_json::to_string(&catalog)
            .map_err(|error| CoreError::Storage(format!("cannot serialize catalog: {error}")))?;
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, json)?;
        std::fs::rename(&temporary, &path)?;
        Ok(catalog)
    }

    pub fn get(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.get(id)
    }

    /// Voices sorted by language, then quality and id.
    pub fn voices(&self) -> Vec<&CatalogEntry> {
        let mut voices: Vec<&CatalogEntry> = self.entries.values().collect();
        voices.sort_by(|left, right| {
            (&left.language.code, quality_rank(&left.quality), &left.key).cmp(&(
                &right.language.code,
                quality_rank(&right.quality),
                &right.key,
            ))
        });
        voices
    }

    /// Distinct language families in the catalog, sorted by display name.
    pub fn languages(&self) -> Vec<(String, String)> {
        let mut languages: BTreeMap<String, String> = BTreeMap::new();
        for entry in self.entries.values() {
            let key = entry.language.family_key().to_lowercase();
            if key.is_empty() {
                continue;
            }
            let name = if !entry.language.name_english.trim().is_empty() {
                entry.language.name_english.trim().to_owned()
            } else if !entry.language.name_native.trim().is_empty() {
                entry.language.name_native.trim().to_owned()
            } else {
                key.clone()
            };
            languages.entry(key).or_insert(name);
        }
        let mut list: Vec<(String, String)> = languages.into_iter().collect();
        list.sort_by(|left, right| {
            left.1
                .to_lowercase()
                .cmp(&right.1.to_lowercase())
                .then_with(|| left.0.cmp(&right.0))
        });
        list
    }

    /// Case-insensitive search over id, language and quality.
    pub fn search(&self, query: &str) -> Vec<&CatalogEntry> {
        self.search_filtered(query, None)
    }

    /// Search over id, language and quality, optionally filtered by a language
    /// family (for example `es`) or an exact locale code (for example `es_ES`).
    pub fn search_filtered(&self, query: &str, language: Option<&str>) -> Vec<&CatalogEntry> {
        let query = query.trim().to_lowercase();
        let language = language
            .map(str::trim)
            .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("all"));
        self.voices()
            .into_iter()
            .filter(|entry| {
                let matches_query = query.is_empty()
                    || entry.key.to_lowercase().contains(&query)
                    || entry.language.code.to_lowercase().contains(&query)
                    || entry.language.name_english.to_lowercase().contains(&query)
                    || entry.quality.to_lowercase().contains(&query);
                let matches_language = language.is_none_or(|language| {
                    entry.language.family_key().eq_ignore_ascii_case(language)
                        || entry.language.code.eq_ignore_ascii_case(language)
                });
                matches_query && matches_language
            })
            .collect()
    }
}

impl CatalogLanguage {
    /// Primary language family used for grouping and filtering (for example `es`).
    pub fn family_key(&self) -> &str {
        if !self.family.trim().is_empty() {
            return self.family.trim();
        }
        self.code.split(['_', '-']).next().unwrap_or("").trim()
    }
}

/// A short natural sample phrase used to preview a catalog voice.
pub fn preview_phrase(language: &CatalogLanguage) -> &'static str {
    match language.family_key().to_lowercase().as_str() {
        "es" => "Hola, esta es una vista previa de mi voz.",
        "en" => "Hello, this is a preview of my voice.",
        "fr" => "Bonjour, voici un aperçu de ma voix.",
        "de" => "Hallo, das ist eine Vorschau meiner Stimme.",
        "it" => "Ciao, questa è un'anteprima della mia voce.",
        "pt" => "Olá, esta é uma prévia da minha voz.",
        "ru" => "Привет, это предварительный просмотр моего голоса.",
        "nl" => "Hallo, dit is een voorbeeld van mijn stem.",
        "pl" => "Cześć, to jest podgląd mojego głosu.",
        "uk" => "Привіт, це попередній перегляд мого голосу.",
        "tr" => "Merhaba, bu benim sesimin bir önizlemesi.",
        "ar" => "مرحبًا، هذه معاينة لصوتي.",
        "hi" => "नमस्ते, यह मेरी आवाज़ का पूर्वावलोकन है।",
        "zh" => "你好，这是我的声音预览。",
        "ja" => "こんにちは、これは私の声のプレビューです。",
        "ko" => "안녕하세요, 이것은 제 목소리 미리보기입니다.",
        _ => "Hello, this is a preview of my voice.",
    }
}

impl CatalogEntry {
    /// The `.onnx` model and the `.onnx.json` config, when both are present.
    pub fn voice_files(&self) -> Option<(&str, &CatalogFile, &str, &CatalogFile)> {
        let model = self
            .files
            .iter()
            .find(|(path, _)| path.ends_with(".onnx"))?;
        let config = self
            .files
            .iter()
            .find(|(path, _)| path.ends_with(".onnx.json"))?;
        Some((model.0.as_str(), model.1, config.0.as_str(), config.1))
    }

    pub fn total_size(&self) -> u64 {
        self.voice_files()
            .map(|(_, model, _, config)| model.size_bytes + config.size_bytes)
            .unwrap_or_default()
    }

    pub fn download_url(path: &str) -> String {
        format!("{VOICE_BASE_URL}{path}")
    }
}

fn quality_rank(quality: &str) -> u8 {
    match quality {
        "x_low" => 0,
        "low" => 1,
        "medium" => 2,
        "high" => 3,
        _ => 4,
    }
}

/// Downloads and installs one voice into `voices_root/<id>`.
///
/// Files are verified (size and MD5) in a staging directory and only then
/// moved into place; a failed download leaves no half-voice behind.
pub fn download_voice(
    voices_root: &Path,
    entry: &CatalogEntry,
    progress: &mut dyn FnMut(DownloadProgress),
) -> Result<VoiceInfo, CoreError> {
    download_voice_from(VOICE_BASE_URL, voices_root, entry, progress)
}

fn download_voice_from(
    base_url: &str,
    voices_root: &Path,
    entry: &CatalogEntry,
    progress: &mut dyn FnMut(DownloadProgress),
) -> Result<VoiceInfo, CoreError> {
    let id = if entry.key.is_empty() {
        return Err(CoreError::InvalidInput(
            "the catalog entry has no id".to_owned(),
        ));
    } else {
        entry.key.clone()
    };
    let (model_path, model_file, config_path, config_file) =
        entry.voice_files().ok_or_else(|| {
            CoreError::InvalidInput(format!("voice {id} has no model files in the catalog"))
        })?;
    let destination = voices_root.join(&id);
    if destination.exists() {
        return Err(CoreError::Duplicate(format!(
            "voice {id} is already installed"
        )));
    }
    let staging = voices_root.join(format!(".download-{id}"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;

    let total = model_file.size_bytes + config_file.size_bytes;
    let model_name = file_name(model_path);
    let config_name = file_name(config_path);
    let result = (|| -> Result<(), CoreError> {
        let mut received = 0_u64;
        download_file(
            &format!("{base_url}{model_path}"),
            &staging.join(&model_name),
            model_file,
            &mut |bytes| {
                received += bytes;
                progress(DownloadProgress {
                    message: format!("downloading {id}"),
                    received,
                    total,
                });
            },
        )?;
        download_file(
            &format!("{base_url}{config_path}"),
            &staging.join(&config_name),
            config_file,
            &mut |bytes| {
                received += bytes;
                progress(DownloadProgress {
                    message: format!("downloading {id}"),
                    received,
                    total,
                });
            },
        )?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }
    std::fs::rename(&staging, &destination).map_err(|error| {
        let _ = std::fs::remove_dir_all(&staging);
        CoreError::Io(format!("cannot publish voice {id}: {error}"))
    })?;
    inspect_voice(&destination).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&destination);
    })
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

fn download_file(
    url: &str,
    destination: &Path,
    expected: &CatalogFile,
    progress: &mut dyn FnMut(u64),
) -> Result<(), CoreError> {
    let mut response = ureq::get(url).call().map_err(network)?;
    let mut reader = response.body_mut().as_reader();
    let mut output = std::fs::File::create(destination).map_err(|error| {
        CoreError::Io(format!("cannot create {}: {error}", destination.display()))
    })?;
    let mut hasher = Md5::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut received = 0_u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| CoreError::Io(format!("download failed: {error}")))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
        received += read as u64;
        progress(read as u64);
    }
    if expected.size_bytes != 0 && received != expected.size_bytes {
        let _ = std::fs::remove_file(destination);
        return Err(CoreError::Network(format!(
            "{} has {} bytes, expected {}",
            destination.display(),
            received,
            expected.size_bytes
        )));
    }
    let digest = hex(&hasher.finalize());
    if !expected.md5_digest.is_empty() && digest != expected.md5_digest.to_lowercase() {
        let _ = std::fs::remove_file(destination);
        return Err(CoreError::Network(format!(
            "checksum mismatch for {}",
            destination.display()
        )));
    }
    Ok(())
}

/// Downloads or reuses the managed Piper runtime and returns its path.
pub fn install_piper(
    bin_root: &Path,
    force: bool,
    progress: &mut dyn FnMut(DownloadProgress),
) -> Result<PathBuf, CoreError> {
    let binary = bin_root.join("piper").join(piper_binary_name());
    if binary.is_file() && !force {
        return Ok(binary);
    }
    let url = piper_asset_url()?;
    let staging = bin_root.join(".piper-staging");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let archive = staging.join(if url.ends_with(".zip") {
        "piper.zip"
    } else {
        "piper.tar.gz"
    });
    let result = (|| -> Result<PathBuf, CoreError> {
        download_stream(&url, &archive, progress)?;
        extract_piper_archive(&archive, &staging)?;
        let extracted = staging.join("piper");
        let target = bin_root.join("piper");
        if target.exists() {
            std::fs::remove_dir_all(&target)?;
        }
        std::fs::rename(&extracted, &target)
            .map_err(|error| CoreError::Io(format!("cannot publish the Piper runtime: {error}")))?;
        let binary = target.join(piper_binary_name());
        if !binary.is_file() {
            return Err(CoreError::Network(
                "the Piper archive did not contain a piper binary".to_owned(),
            ));
        }
        verify_piper(&binary)?;
        Ok(binary)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// Returns the managed Piper binary when present, otherwise the one in PATH.
pub fn resolve_piper(bin_root: &Path) -> Result<PathBuf, CoreError> {
    let managed = bin_root.join("piper").join(piper_binary_name());
    if managed.is_file() {
        return Ok(managed);
    }
    aurea_tts::find_binary("piper").map_err(|_| {
        CoreError::MissingDependency(
            "piper is not installed; run `aurea-studio piper install` or install it in PATH"
                .to_owned(),
        )
    })
}

/// Official Piper release asset for this OS and architecture.
pub fn piper_asset_url() -> Result<String, CoreError> {
    let asset = piper_asset_name(std::env::consts::OS, std::env::consts::ARCH)?;
    Ok(format!(
        "https://github.com/rhasspy/piper/releases/download/{PIPER_RELEASE}/{asset}"
    ))
}

fn piper_asset_name(os: &str, arch: &str) -> Result<&'static str, CoreError> {
    match (os, arch) {
        ("linux", "x86_64") => Ok("piper_linux_x86_64.tar.gz"),
        ("linux", "aarch64") => Ok("piper_linux_aarch64.tar.gz"),
        ("linux", "arm") => Ok("piper_linux_armv7l.tar.gz"),
        ("macos", "x86_64") => Ok("piper_macos_x64.tar.gz"),
        ("macos", "aarch64") => Ok("piper_macos_aarch64.tar.gz"),
        ("windows", "x86_64") => Ok("piper_windows_amd64.zip"),
        _ => Err(CoreError::UnsupportedFormat(format!(
            "no managed Piper runtime for {os}/{arch}"
        ))),
    }
}

fn piper_binary_name() -> &'static str {
    if cfg!(windows) {
        "piper.exe"
    } else {
        "piper"
    }
}

fn extract_piper_archive(archive: &Path, destination: &Path) -> Result<(), CoreError> {
    if archive
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
    {
        return extract_zip_archive(archive, destination);
    }
    let file = std::fs::File::open(archive)
        .map_err(|error| CoreError::Io(format!("cannot open {}: {error}", archive.display())))?;
    let decoder = GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    tar.unpack(destination)
        .map_err(|error| CoreError::Io(format!("cannot extract the Piper archive: {error}")))
}

fn extract_zip_archive(archive: &Path, destination: &Path) -> Result<(), CoreError> {
    let file = std::fs::File::open(archive)
        .map_err(|error| CoreError::Io(format!("cannot open {}: {error}", archive.display())))?;
    let mut zip = ZipArchive::new(file)
        .map_err(|error| CoreError::Io(format!("invalid Piper zip: {error}")))?;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| CoreError::Io(format!("invalid Piper zip entry: {error}")))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let output = destination.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&output)?;
            continue;
        }
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(&output)?;
        std::io::copy(&mut entry, &mut file)?;
    }
    Ok(())
}

fn verify_piper(binary: &Path) -> Result<(), CoreError> {
    let output = Command::new(binary)
        .arg("--version")
        .output()
        .map_err(|error| CoreError::Io(format!("cannot run piper: {error}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(CoreError::Io(
            "the downloaded Piper binary did not run".to_owned(),
        ))
    }
}

fn download_stream(
    url: &str,
    destination: &Path,
    progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), CoreError> {
    let mut response = ureq::get(url).call().map_err(network)?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = response.body_mut().as_reader();
    let mut output = std::fs::File::create(destination).map_err(|error| {
        CoreError::Io(format!("cannot create {}: {error}", destination.display()))
    })?;
    let mut buffer = [0_u8; 64 * 1024];
    let mut received = 0_u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| CoreError::Io(format!("download failed: {error}")))?;
        if read == 0 {
            break;
        }
        output.write_all(&buffer[..read])?;
        received += read as u64;
        progress(DownloadProgress {
            message: "downloading Piper".to_owned(),
            received,
            total,
        });
    }
    if total != 0 && received != total {
        let _ = std::fs::remove_file(destination);
        return Err(CoreError::Network(format!(
            "{} has {received} bytes, expected {total}",
            destination.display()
        )));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn network(error: ureq::Error) -> CoreError {
    CoreError::Network(error.to_string())
}

#[cfg(test)]
mod tests;
