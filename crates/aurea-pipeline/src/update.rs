//! GitHub release checks and self-update for Aurea Studio.
//!
//! The check compares the running version with the latest published release.
//! Installing downloads the platform asset and `SHA256SUMS`, verifies the
//! SHA-256 digest and replaces the running binary (or AppImage, Windows
//! executable or macOS app bundle) atomically enough to leave the app usable
//! on the next start.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use aurea_core::CoreError;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Latest release endpoint on GitHub.
pub const RELEASES_URL: &str = "https://api.github.com/repos/artur282/aurea-studio/releases/latest";
/// Fallback release page when a response has no `html_url`.
pub const RELEASES_PAGE: &str = "https://github.com/artur282/aurea-studio/releases";

/// One downloadable file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// Result of comparing the running build with the latest GitHub release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub url: String,
    pub available: bool,
    pub asset: Option<ReleaseAsset>,
    pub checksums_url: Option<String>,
}

/// Progress callback payload for update downloads.
#[derive(Debug, Clone, Default)]
pub struct UpdateProgress {
    pub message: String,
    pub received: u64,
    pub total: u64,
}

/// The version compiled into this binary.
pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Path to the running executable, recovering the real file when an in-place
/// update has replaced it. Linux reports a replaced running executable as
/// `<path> (deleted)`, which cannot be spawned for a restart.
pub fn current_executable() -> Result<PathBuf, CoreError> {
    let executable = std::env::current_exe()
        .map_err(|error| CoreError::Io(format!("cannot locate the running executable: {error}")))?;
    Ok(recover_replaced_executable(executable))
}

#[cfg(target_os = "linux")]
fn recover_replaced_executable(path: PathBuf) -> PathBuf {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    const DELETED: &[u8] = b" (deleted)";
    let bytes = path.as_os_str().as_bytes();
    let Some(stripped) = bytes.strip_suffix(DELETED) else {
        return path;
    };
    if path.exists() {
        return path;
    }
    let candidate = PathBuf::from(std::ffi::OsString::from_vec(stripped.to_vec()));
    if candidate.exists() {
        candidate
    } else {
        path
    }
}

#[cfg(not(target_os = "linux"))]
fn recover_replaced_executable(path: PathBuf) -> PathBuf {
    path
}

/// Checks the latest published release without downloading it.
pub fn check() -> Result<UpdateInfo, CoreError> {
    let endpoint =
        std::env::var("AUREA_STUDIO_UPDATE_URL").unwrap_or_else(|_| RELEASES_URL.to_owned());
    let body = get_text(&endpoint)?;
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| CoreError::Network(format!("invalid release response: {error}")))?;
    parse_release(&value)
}

fn parse_release(value: &serde_json::Value) -> Result<UpdateInfo, CoreError> {
    let tag = value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| CoreError::Network("the release has no tag_name".to_owned()))?;
    let latest = tag.trim_start_matches('v').to_owned();
    let current = current_version().to_owned();
    let url = value
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(RELEASES_PAGE)
        .to_owned();
    let assets = value
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let name = item.get("name")?.as_str()?.to_owned();
                    let url = item.get("browser_download_url")?.as_str()?.to_owned();
                    let size = item
                        .get("size")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0);
                    Some(ReleaseAsset { name, url, size })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let available = is_newer(&latest, &current)?;
    let appimage = std::env::var_os("APPIMAGE").is_some_and(|value| !value.is_empty());
    let asset = select_asset(
        &assets,
        std::env::consts::OS,
        std::env::consts::ARCH,
        appimage,
    );
    let checksums_url = assets
        .iter()
        .find(|asset| asset.name == "SHA256SUMS")
        .map(|asset| asset.url.clone());
    Ok(UpdateInfo {
        current,
        latest,
        url,
        available,
        asset,
        checksums_url,
    })
}

fn select_asset(
    assets: &[ReleaseAsset],
    os: &str,
    arch: &str,
    appimage: bool,
) -> Option<ReleaseAsset> {
    let arch_token = match (os, arch) {
        ("linux", "x86_64") | ("macos", "x86_64") | ("windows", "x86_64") => "x86_64",
        ("linux", "aarch64") | ("macos", "aarch64") | ("windows", "aarch64") => "aarch64",
        _ => return None,
    };
    assets
        .iter()
        .find(|asset| {
            let name = asset.name.as_str();
            if os == "linux" && appimage {
                return name.ends_with(".AppImage")
                    && name.starts_with("aurea-studio-")
                    && name.contains(&format!("-{arch_token}.AppImage"));
            }
            match os {
                "linux" => name.ends_with(&format!("-{arch_token}-unknown-linux-gnu.tar.gz")),
                "macos" => name.ends_with(&format!("-{arch_token}-apple-darwin.dmg")),
                "windows" => name.ends_with(&format!("-{arch_token}-pc-windows-msvc.zip")),
                _ => false,
            }
        })
        .cloned()
}

fn is_newer(latest: &str, current: &str) -> Result<bool, CoreError> {
    let latest = parse_version(latest)?;
    let current = parse_version(current)?;
    Ok(latest > current)
}

fn parse_version(value: &str) -> Result<(u64, u64, u64), CoreError> {
    let base = value.trim().trim_start_matches('v');
    let base = base.split('-').next().unwrap_or(base);
    let mut parts = base.split('.');
    let major = parse_number(parts.next(), value)?;
    let minor = parse_number(parts.next(), value)?;
    let patch = parse_number(parts.next(), value)?;
    if parts.next().is_some() {
        return Err(CoreError::InvalidInput(format!(
            "unexpected version '{value}'"
        )));
    }
    Ok((major, minor, patch))
}

fn parse_number(part: Option<&str>, value: &str) -> Result<u64, CoreError> {
    part.ok_or_else(|| CoreError::InvalidInput(format!("unexpected version '{value}'")))?
        .parse()
        .map_err(|_| CoreError::InvalidInput(format!("unexpected version '{value}'")))
}

fn parse_checksums(text: &str) -> BTreeMap<String, String> {
    let mut checksums = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        if hash.len() == 64 && hash.chars().all(|character| character.is_ascii_hexdigit()) {
            checksums.insert(
                name.trim_start_matches('*').to_owned(),
                hash.to_ascii_lowercase(),
            );
        }
    }
    checksums
}

/// Downloads, verifies and installs the release described by `info`.
pub fn install(
    info: &UpdateInfo,
    progress: &mut dyn FnMut(UpdateProgress),
) -> Result<(), CoreError> {
    if !info.available {
        return Err(CoreError::InvalidInput(format!(
            "Aurea Studio {} is already up to date",
            info.current
        )));
    }
    let asset = info.asset.as_ref().ok_or_else(|| {
        CoreError::UnsupportedFormat(format!(
            "no release asset matches this platform; download it from {}",
            info.url
        ))
    })?;
    let checksums_url = info
        .checksums_url
        .as_ref()
        .ok_or_else(|| CoreError::Network("the release has no SHA256SUMS asset".to_owned()))?;
    let checksums = parse_checksums(&get_text(checksums_url)?);
    let expected = checksums
        .get(&asset.name)
        .ok_or_else(|| CoreError::Network(format!("SHA256SUMS has no entry for {}", asset.name)))?;

    let temporary =
        std::env::temp_dir().join(format!("aurea-studio-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temporary);
    fs::create_dir_all(&temporary)?;
    let result = (|| -> Result<(), CoreError> {
        let archive = temporary.join(&asset.name);
        download_file(&asset.url, &archive, progress, "downloading update")?;
        progress(UpdateProgress {
            message: "verifying update".to_owned(),
            received: asset.size,
            total: asset.size,
        });
        let actual = sha256_file(&archive)?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(CoreError::Network(format!(
                "checksum mismatch for {}: expected {expected}, got {actual}",
                asset.name
            )));
        }
        progress(UpdateProgress {
            message: "installing update".to_owned(),
            received: asset.size,
            total: asset.size,
        });
        if asset.name.ends_with(".AppImage") {
            let target = std::env::var_os("APPIMAGE")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .ok_or_else(|| {
                    CoreError::InvalidInput(
                        "APPIMAGE is not set; cannot locate the running AppImage".to_owned(),
                    )
                })?;
            replace_binary(&archive, &target)?;
        } else if asset.name.ends_with(".tar.gz") || asset.name.ends_with(".zip") {
            let target = current_executable()?;
            install_archive_file(&asset.name, &archive, &target)?;
        } else if asset.name.ends_with(".dmg") {
            install_dmg(&archive, &temporary.join("mount"))?;
        } else {
            return Err(CoreError::UnsupportedFormat(format!(
                "unsupported update asset {}",
                asset.name
            )));
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temporary);
    result
}

fn get_text(url: &str) -> Result<String, CoreError> {
    let mut response = ureq::get(url)
        .header("User-Agent", &user_agent())
        .call()
        .map_err(network)?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|error| CoreError::Network(format!("cannot read the response: {error}")))
}

fn user_agent() -> String {
    format!("aurea-studio/{}", current_version())
}

fn network(error: ureq::Error) -> CoreError {
    CoreError::Network(format!("cannot reach GitHub releases: {error}"))
}

fn download_file(
    url: &str,
    destination: &Path,
    progress: &mut dyn FnMut(UpdateProgress),
    message: &str,
) -> Result<(), CoreError> {
    let mut response = ureq::get(url)
        .header("User-Agent", &user_agent())
        .call()
        .map_err(network)?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = response.body_mut().as_reader();
    let mut output = File::create(destination).map_err(|error| {
        CoreError::Io(format!("cannot create {}: {error}", destination.display()))
    })?;
    let mut buffer = [0_u8; 64 * 1024];
    let mut received = 0_u64;
    progress(UpdateProgress {
        message: message.to_owned(),
        received,
        total,
    });
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| CoreError::Io(format!("download failed: {error}")))?;
        if read == 0 {
            break;
        }
        output.write_all(&buffer[..read])?;
        received += read as u64;
        progress(UpdateProgress {
            message: message.to_owned(),
            received,
            total,
        });
    }
    if total != 0 && received != total {
        return Err(CoreError::Network(format!(
            "{} has {received} bytes, expected {total}",
            destination.display()
        )));
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, CoreError> {
    let mut file = File::open(path)
        .map_err(|error| CoreError::Io(format!("cannot open {}: {error}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| CoreError::Io(format!("cannot read {}: {error}", path.display())))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    Ok(output)
}

fn install_archive_file(asset_name: &str, archive: &Path, target: &Path) -> Result<(), CoreError> {
    let extraction = archive
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("extracted");
    let _ = fs::remove_dir_all(&extraction);
    fs::create_dir_all(&extraction)?;
    let result = (|| -> Result<(), CoreError> {
        if asset_name.ends_with(".tar.gz") {
            let file = File::open(archive).map_err(|error| {
                CoreError::Io(format!("cannot open {}: {error}", archive.display()))
            })?;
            let decoder = GzDecoder::new(file);
            let mut tar = tar::Archive::new(decoder);
            tar.unpack(&extraction).map_err(|error| {
                CoreError::Io(format!("cannot extract the update archive: {error}"))
            })?;
        } else if asset_name.ends_with(".zip") {
            let file = File::open(archive).map_err(|error| {
                CoreError::Io(format!("cannot open {}: {error}", archive.display()))
            })?;
            let mut zip = zip::ZipArchive::new(file)
                .map_err(|error| CoreError::Io(format!("invalid update zip: {error}")))?;
            for index in 0..zip.len() {
                let mut entry = zip
                    .by_index(index)
                    .map_err(|error| CoreError::Io(format!("invalid zip entry: {error}")))?;
                let Some(relative) = entry.enclosed_name() else {
                    continue;
                };
                let output = extraction.join(relative);
                if entry.is_dir() {
                    fs::create_dir_all(&output)?;
                    continue;
                }
                if let Some(parent) = output.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut file = File::create(&output)?;
                std::io::copy(&mut entry, &mut file)?;
            }
        } else {
            return Err(CoreError::UnsupportedFormat(format!(
                "unsupported archive {asset_name}"
            )));
        }
        let binary = find_extracted_binary(&extraction)?;
        replace_binary(&binary, target)
    })();
    let _ = fs::remove_dir_all(&extraction);
    result
}

fn find_extracted_binary(directory: &Path) -> Result<PathBuf, CoreError> {
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = fs::read_dir(&current).map_err(|error| {
            CoreError::Io(format!("cannot read {}: {error}", current.display()))
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| CoreError::Io(error.to_string()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| CoreError::Io(error.to_string()))?;
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() {
                if let Some(name) = path.file_name().and_then(OsStr::to_str) {
                    if name.eq_ignore_ascii_case("aurea-studio")
                        || name.eq_ignore_ascii_case("aurea-studio.exe")
                    {
                        return Ok(path);
                    }
                }
            }
        }
    }
    Err(CoreError::NotFound(
        "the update archive did not contain the aurea-studio binary".to_owned(),
    ))
}

fn replace_binary(new_binary: &Path, target: &Path) -> Result<(), CoreError> {
    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| {
            CoreError::InvalidInput(format!("{} has no parent folder", target.display()))
        })?;
    let file_name = target
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("aurea-studio");
    let staging = parent.join(format!(".{file_name}.update"));
    let _ = fs::remove_file(&staging);
    fs::copy(new_binary, &staging).map_err(|error| {
        CoreError::Io(format!(
            "cannot stage the update next to {}: {error}",
            target.display()
        ))
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::metadata(&staging)?.permissions();
        let mut permissions = permissions;
        permissions.set_mode(0o755);
        fs::set_permissions(&staging, permissions)?;
    }
    #[cfg(windows)]
    {
        let old = parent.join(format!("{file_name}.old"));
        let _ = fs::remove_file(&old);
        if target.exists() {
            fs::rename(target, &old).map_err(|error| {
                let _ = fs::remove_file(&staging);
                CoreError::Io(format!("cannot move {} aside: {error}", target.display()))
            })?;
        }
        if let Err(error) = fs::rename(&staging, target) {
            let _ = fs::rename(&old, target);
            let _ = fs::remove_file(&staging);
            return Err(CoreError::Io(format!(
                "cannot replace {}: {error}",
                target.display()
            )));
        }
        let _ = fs::remove_file(&old);
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        fs::rename(&staging, target).map_err(|error| {
            let _ = fs::remove_file(&staging);
            CoreError::Io(format!("cannot replace {}: {error}", target.display()))
        })?;
    }
    Ok(())
}

fn install_dmg(dmg: &Path, mount: &Path) -> Result<(), CoreError> {
    let _ = fs::remove_dir_all(mount);
    fs::create_dir_all(mount)?;
    let attach = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(mount)
        .arg(dmg)
        .output()
        .map_err(|error| CoreError::MissingDependency(format!("cannot run hdiutil: {error}")))?;
    if !attach.status.success() {
        let _ = fs::remove_dir_all(mount);
        return Err(CoreError::Io(format!(
            "hdiutil attach failed: {}",
            String::from_utf8_lossy(&attach.stderr).trim()
        )));
    }
    let result = (|| -> Result<(), CoreError> {
        let app = find_app_bundle(mount)?;
        let current = current_executable()?;
        let current_app = current
            .ancestors()
            .find(|path| {
                path.extension()
                    .and_then(OsStr::to_str)
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
            })
            .ok_or_else(|| CoreError::NotFound("cannot locate the running .app bundle".to_owned()))?
            .to_path_buf();
        let parent = current_app.parent().ok_or_else(|| {
            CoreError::InvalidInput(format!("{} has no parent folder", current_app.display()))
        })?;
        let name = current_app
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("Aurea Studio.app");
        let staging = parent.join(format!(".{name}.update"));
        let old = parent.join(format!(".{name}.old"));
        let _ = fs::remove_dir_all(&staging);
        let copied = Command::new("ditto")
            .arg(&app)
            .arg(&staging)
            .status()
            .map_err(|error| CoreError::MissingDependency(format!("cannot run ditto: {error}")))?;
        if !copied.success() {
            let _ = fs::remove_dir_all(&staging);
            return Err(CoreError::Io(
                "ditto could not copy the updated app bundle".to_owned(),
            ));
        }
        let _ = fs::remove_dir_all(&old);
        if current_app.exists() {
            fs::rename(&current_app, &old).map_err(|error| {
                let _ = fs::remove_dir_all(&staging);
                CoreError::Io(format!(
                    "cannot move {} aside: {error}",
                    current_app.display()
                ))
            })?;
        }
        if let Err(error) = fs::rename(&staging, &current_app) {
            let _ = fs::rename(&old, &current_app);
            let _ = fs::remove_dir_all(&staging);
            return Err(CoreError::Io(format!(
                "cannot replace {}: {error}",
                current_app.display()
            )));
        }
        let _ = fs::remove_dir_all(&old);
        Ok(())
    })();
    let _ = Command::new("hdiutil")
        .args(["detach", "-quiet"])
        .arg(mount)
        .status();
    let _ = fs::remove_dir_all(mount);
    result
}

fn find_app_bundle(directory: &Path) -> Result<PathBuf, CoreError> {
    let entries = fs::read_dir(directory)
        .map_err(|error| CoreError::Io(format!("cannot read {}: {error}", directory.display())))?;
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::Io(error.to_string()))?;
        let path = entry.path();
        if path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
        {
            return Ok(path);
        }
    }
    Err(CoreError::NotFound(
        "the update DMG did not contain an .app bundle".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.to_owned(),
            url: format!("https://example.invalid/{name}"),
            size: 10,
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn recovers_replaced_linux_executable_path() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("aurea-studio");
        fs::write(&target, b"new binary").unwrap();
        let reported = PathBuf::from(format!("{} (deleted)", target.display()));
        assert_eq!(recover_replaced_executable(reported), target);
        assert_eq!(recover_replaced_executable(target.clone()), target);
        let missing = directory.path().join("gone");
        assert_eq!(recover_replaced_executable(missing.clone()), missing);
    }

    #[test]
    fn parses_and_compares_versions() {
        assert_eq!(parse_version("v1.2.3").unwrap(), (1, 2, 3));
        assert_eq!(parse_version("1.2.3-rc.1").unwrap(), (1, 2, 3));
        assert!(is_newer("1.2.0", "1.1.0").unwrap());
        assert!(!is_newer("1.1.0", "1.1.0").unwrap());
        assert!(!is_newer("1.0.9", "1.1.0").unwrap());
        assert!(parse_version("nope").is_err());
    }

    #[test]
    fn parses_sha256sums_with_binary_markers() {
        let hash = "A".repeat(64);
        let text = format!(
            "{hash}  aurea-studio-v1.0.0-x86_64-unknown-linux-gnu.tar.gz\n\
             {} *aurea-studio-1.0.0-x86_64.AppImage\nnot a checksum\n",
            "b".repeat(64)
        );
        let checksums = parse_checksums(&text);
        assert_eq!(
            checksums
                .get("aurea-studio-v1.0.0-x86_64-unknown-linux-gnu.tar.gz")
                .unwrap(),
            &"a".repeat(64)
        );
        assert_eq!(
            checksums.get("aurea-studio-1.0.0-x86_64.AppImage").unwrap(),
            &"b".repeat(64)
        );
        assert_eq!(checksums.len(), 2);
    }

    #[test]
    fn selects_assets_for_each_platform() {
        let assets = vec![
            asset("aurea-studio-v1.2.0-x86_64-unknown-linux-gnu.tar.gz"),
            asset("aurea-studio-1.2.0-x86_64.AppImage"),
            asset("aurea-studio-v1.2.0-x86_64-apple-darwin.dmg"),
            asset("aurea-studio-v1.2.0-aarch64-apple-darwin.dmg"),
            asset("aurea-studio-v1.2.0-x86_64-pc-windows-msvc.zip"),
            asset("SHA256SUMS"),
        ];
        assert_eq!(
            select_asset(&assets, "linux", "x86_64", false)
                .unwrap()
                .name,
            "aurea-studio-v1.2.0-x86_64-unknown-linux-gnu.tar.gz"
        );
        assert_eq!(
            select_asset(&assets, "linux", "x86_64", true).unwrap().name,
            "aurea-studio-1.2.0-x86_64.AppImage"
        );
        assert_eq!(
            select_asset(&assets, "macos", "aarch64", false)
                .unwrap()
                .name,
            "aurea-studio-v1.2.0-aarch64-apple-darwin.dmg"
        );
        assert_eq!(
            select_asset(&assets, "windows", "x86_64", false)
                .unwrap()
                .name,
            "aurea-studio-v1.2.0-x86_64-pc-windows-msvc.zip"
        );
        assert!(select_asset(&assets, "windows", "aarch64", false).is_none());
        assert!(select_asset(&assets, "linux", "riscv64", false).is_none());
    }

    #[test]
    fn installs_a_tar_gz_update_into_a_target_binary() {
        use flate2::write::GzEncoder;
        use flate2::Compression;

        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("update.tar.gz");
        let payload = b"new aurea binary";
        {
            let file = File::create(&archive).unwrap();
            let encoder = GzEncoder::new(file, Compression::default());
            let mut builder = tar::Builder::new(encoder);
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "aurea-studio", &payload[..])
                .unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }
        let target = directory.path().join("aurea-studio");
        fs::write(&target, b"old binary").unwrap();
        install_archive_file(
            "aurea-studio-v9.9.9-x86_64-unknown-linux-gnu.tar.gz",
            &archive,
            &target,
        )
        .unwrap();
        assert_eq!(fs::read(&target).unwrap(), payload);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o755);
        }
    }

    #[test]
    fn installs_a_zip_update_into_a_target_binary() {
        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("update.zip");
        let payload = b"windows aurea binary";
        {
            let file = File::create(&archive).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            writer.start_file("aurea-studio.exe", options).unwrap();
            writer.write_all(payload).unwrap();
            writer.finish().unwrap();
        }
        let target = directory.path().join("aurea-studio.exe");
        fs::write(&target, b"old binary").unwrap();
        install_archive_file(
            "aurea-studio-v9.9.9-x86_64-pc-windows-msvc.zip",
            &archive,
            &target,
        )
        .unwrap();
        assert_eq!(fs::read(&target).unwrap(), payload);
    }
}
