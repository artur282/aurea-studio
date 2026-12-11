//! Peak waveform generation for converted bundles.
//!
//! FFmpeg decodes the final Opus file to mono float samples; the pipeline keeps
//! the peak of fixed 100 ms windows and downsamples those windows to a small
//! bar array. The result is cached beside the bundle and is optional: export
//! and conversion never depend on it.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use aurea_core::CoreError;
use serde::{Deserialize, Serialize};

/// Current cache schema.
pub const WAVEFORM_VERSION: u32 = 1;
/// Default number of bars.
pub const DEFAULT_BUCKETS: usize = 600;
const SAMPLE_RATE: u32 = 8_000;
const WINDOW_SAMPLES: usize = 800;
const CACHE_FILE: &str = "book.waveform.json";

/// Downsampled amplitude envelope of the final audiobook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waveform {
    pub version: u32,
    pub duration_ms: i64,
    pub buckets: Vec<u8>,
    pub source_bytes: u64,
    pub source_modified: u64,
}

/// Loads the cached waveform or builds it from `book.opus`.
pub fn load_or_build(
    bundle_dir: &Path,
    ffmpeg: &Path,
    buckets: usize,
    refresh: bool,
) -> Result<Waveform, CoreError> {
    let opus = bundle_dir.join("book.opus");
    let metadata = std::fs::metadata(&opus).map_err(|error| {
        CoreError::NotFound(format!(
            "{} is missing; convert the book first ({error})",
            opus.display()
        ))
    })?;
    let source_bytes = metadata.len();
    let source_modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let cache_path = bundle_dir.join(CACHE_FILE);
    if !refresh {
        if let Ok(text) = std::fs::read_to_string(&cache_path) {
            if let Ok(cached) = serde_json::from_str::<Waveform>(&text) {
                if cached.version == WAVEFORM_VERSION
                    && cached.source_bytes == source_bytes
                    && cached.source_modified == source_modified
                    && !cached.buckets.is_empty()
                {
                    return Ok(cached);
                }
            }
        }
    }

    let waveform = build(&opus, ffmpeg, buckets, source_bytes, source_modified)?;
    write_cache(&cache_path, &waveform)?;
    Ok(waveform)
}

fn build(
    opus: &Path,
    ffmpeg: &Path,
    buckets: usize,
    source_bytes: u64,
    source_modified: u64,
) -> Result<Waveform, CoreError> {
    if buckets == 0 {
        return Err(CoreError::InvalidInput(
            "the waveform needs at least one bucket".to_owned(),
        ));
    }
    let mut child = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-i",
            opus.to_str().unwrap_or_default(),
            "-ac",
            "1",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "-f",
            "f32le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CoreError::Io(format!("cannot run ffmpeg: {error}")))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| CoreError::Audio("ffmpeg produced no stdout".to_owned()))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| CoreError::Audio("ffmpeg produced no stderr".to_owned()))?;

    let mut windows = Vec::new();
    let mut pending = Vec::new();
    let mut window_peak = 0_f32;
    let mut window_samples = 0_usize;
    let mut samples = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = stdout
            .read(&mut buffer)
            .map_err(|error| CoreError::Audio(format!("cannot read ffmpeg output: {error}")))?;
        if read == 0 {
            break;
        }
        pending.extend_from_slice(&buffer[..read]);
        let complete = pending.len() / 4 * 4;
        for chunk in pending[..complete].as_chunks::<4>().0 {
            let sample = f32::from_le_bytes(*chunk).abs();
            samples += 1;
            window_peak = window_peak.max(sample);
            window_samples += 1;
            if window_samples == WINDOW_SAMPLES {
                windows.push(scale(window_peak));
                window_peak = 0.0;
                window_samples = 0;
            }
        }
        pending.drain(..complete);
    }
    if window_samples > 0 {
        windows.push(scale(window_peak));
    }
    let status = child
        .wait()
        .map_err(|error| CoreError::Audio(format!("ffmpeg did not finish: {error}")))?;
    if !status.success() {
        let message = read_to_string(&mut stderr);
        return Err(CoreError::Audio(format!(
            "ffmpeg could not decode {}: {message}",
            opus.display()
        )));
    }
    if samples == 0 {
        return Err(CoreError::Audio(format!(
            "{} contains no audio samples",
            opus.display()
        )));
    }
    Ok(Waveform {
        version: WAVEFORM_VERSION,
        duration_ms: (samples * 1000 / u64::from(SAMPLE_RATE)) as i64,
        buckets: downsample(&windows, buckets),
        source_bytes,
        source_modified,
    })
}

fn scale(peak: f32) -> u8 {
    (peak.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8
}

fn downsample(windows: &[u8], buckets: usize) -> Vec<u8> {
    if buckets == 0 {
        return Vec::new();
    }
    if windows.is_empty() {
        return vec![0; buckets];
    }
    (0..buckets)
        .map(|bucket| {
            let start = bucket * windows.len() / buckets;
            let end = ((bucket + 1) * windows.len() / buckets)
                .max(start + 1)
                .min(windows.len());
            windows[start..end].iter().copied().max().unwrap_or(0)
        })
        .collect()
}

fn read_to_string(reader: &mut impl Read) -> String {
    let mut message = String::new();
    let _ = reader.read_to_string(&mut message);
    let message = message.trim();
    if message.is_empty() {
        "unknown ffmpeg error".to_owned()
    } else {
        message.to_owned()
    }
}

fn write_cache(path: &Path, waveform: &Waveform) -> Result<(), CoreError> {
    let json = format!(
        "{}\n",
        serde_json::to_string_pretty(waveform)
            .map_err(|error| CoreError::Storage(format!("cannot serialize waveform: {error}")))?
    );
    let temporary = PathBuf::from(format!("{}.tmp", path.display()));
    std::fs::write(&temporary, json)?;
    std::fs::rename(&temporary, path)
        .map_err(|error| CoreError::Io(format!("cannot publish {}: {error}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsamples_windows_by_peak() {
        assert_eq!(downsample(&[1, 9, 2, 8], 2), vec![9, 8]);
        assert_eq!(downsample(&[7], 3), vec![7, 7, 7]);
        assert_eq!(downsample(&[], 2), vec![0, 0]);
    }

    #[test]
    fn builds_and_caches_a_waveform_with_fake_ffmpeg() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let bundle = directory.path().join("bundle");
        std::fs::create_dir_all(&bundle).unwrap();
        std::fs::write(bundle.join("book.opus"), b"opus").unwrap();
        let ffmpeg = directory.path().join("ffmpeg");
        std::fs::write(
            &ffmpeg,
            r#"#!/usr/bin/env bash
head -c 3200 /dev/zero
printf '\x00\x00\x80\x3f'
head -c 3200 /dev/zero
printf '\x00\x00\x80\x3f'
"#,
        )
        .unwrap();
        std::fs::set_permissions(&ffmpeg, std::fs::Permissions::from_mode(0o755)).unwrap();

        let waveform = load_or_build(&bundle, &ffmpeg, 10, false).unwrap();
        assert_eq!(waveform.version, WAVEFORM_VERSION);
        assert_eq!(waveform.buckets.len(), 10);
        assert_eq!(waveform.duration_ms, 200);
        assert!(waveform.buckets.contains(&255));
        assert!(bundle.join(CACHE_FILE).is_file());

        let cached = load_or_build(&bundle, Path::new("/missing"), 10, false).unwrap();
        assert_eq!(cached, waveform);
    }
}
