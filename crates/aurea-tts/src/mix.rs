//! Mixes a looping background track under speech with sidechain ducking.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use aurea_core::CoreError;

/// Builds the FFmpeg filter graph for mixing speech over a ducked background track.
pub fn background_filter(volume: f32) -> String {
    format!(
        "[0:a]asplit=2[voice][sc];[1:a]volume={volume}[bg];[bg][sc]sidechaincompress=threshold=0.02:ratio=8:attack=20:release=400[ducked];[voice][ducked]amix=inputs=2:duration=first:dropout_transition=0:normalize=0[out]"
    )
}

/// Mixes a looping background track under speech with sidechain ducking.
/// `volume` is the background gain relative to speech (0.0..=1.0).
pub fn mix_background(
    ffmpeg: &Path,
    speech: &Path,
    background: &Path,
    output: &Path,
    bitrate: &str,
    volume: f32,
) -> Result<(), CoreError> {
    if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
        return Err(CoreError::InvalidInput(format!(
            "background volume must be between 0.0 and 1.0, got {volume}"
        )));
    }
    if bitrate.trim().is_empty() {
        return Err(CoreError::InvalidInput(
            "audio bitrate must not be empty".to_owned(),
        ));
    }
    if !speech.is_file() {
        return Err(CoreError::InvalidInput(format!(
            "speech audio is not a file: {}",
            speech.display()
        )));
    }
    if !background.is_file() {
        return Err(CoreError::InvalidInput(format!(
            "background audio is not a file: {}",
            background.display()
        )));
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let args: Vec<OsString> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        speech.into(),
        "-stream_loop".into(),
        "-1".into(),
        "-i".into(),
        background.into(),
        "-filter_complex".into(),
        background_filter(volume).into(),
        "-map".into(),
        "[out]".into(),
        "-c:a".into(),
        "libopus".into(),
        "-b:a".into(),
        bitrate.trim().into(),
        "-ac".into(),
        "1".into(),
        "-f".into(),
        "opus".into(),
        output.into(),
    ];
    let result = Command::new(ffmpeg)
        .args(&args)
        .output()
        .map_err(|error| CoreError::MissingDependency(format!("cannot run ffmpeg: {error}")))?;
    if result.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&result.stderr);
    let lines: Vec<&str> = stderr.lines().rev().take(5).collect();
    let tail = lines.into_iter().rev().collect::<Vec<_>>().join("\n");
    Err(CoreError::Audio(format!("ffmpeg failed: {tail}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_graph_contains_ducking_chain() {
        let filter = background_filter(0.25);
        assert!(filter.contains("asplit=2"), "missing asplit: {filter}");
        assert!(
            filter.contains("sidechaincompress=threshold=0.02:ratio=8:attack=20:release=400"),
            "missing sidechaincompress: {filter}"
        );
        assert!(filter.contains("volume=0.25"), "missing volume: {filter}");
        assert!(
            filter.contains("amix=inputs=2:duration=first"),
            "missing amix duration=first: {filter}"
        );
        assert!(
            filter.contains("normalize=0"),
            "missing normalize=0: {filter}"
        );
        assert!(filter.contains("[out]"), "missing [out]: {filter}");
        assert!(filter.contains("[0:a]"), "missing speech input: {filter}");
        assert!(
            filter.contains("[1:a]"),
            "missing background input: {filter}"
        );

        let silent = background_filter(0.0);
        assert!(silent.contains("volume=0"), "missing zero volume: {silent}");
    }

    #[test]
    fn rejects_invalid_volume() {
        let directory = tempfile::tempdir().unwrap();
        let speech = directory.path().join("speech.wav");
        let background = directory.path().join("background.wav");
        let output = directory.path().join("out.opus");
        std::fs::write(&speech, b"wav").unwrap();
        std::fs::write(&background, b"wav").unwrap();
        let ffmpeg = directory.path().join("ffmpeg");
        for volume in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.1, 1.1] {
            let error =
                mix_background(&ffmpeg, &speech, &background, &output, "48k", volume).unwrap_err();
            assert!(
                matches!(error, CoreError::InvalidInput(_)),
                "volume {volume} should be rejected: {error}"
            );
        }
    }

    #[test]
    fn rejects_invalid_bitrate() {
        let directory = tempfile::tempdir().unwrap();
        let speech = directory.path().join("speech.wav");
        let background = directory.path().join("background.wav");
        let output = directory.path().join("out.opus");
        std::fs::write(&speech, b"wav").unwrap();
        std::fs::write(&background, b"wav").unwrap();
        let ffmpeg = directory.path().join("ffmpeg");
        for bitrate in ["", "   ", "\t\n"] {
            let error =
                mix_background(&ffmpeg, &speech, &background, &output, bitrate, 0.5).unwrap_err();
            assert!(
                matches!(error, CoreError::InvalidInput(_)),
                "bitrate {bitrate:?} should be rejected: {error}"
            );
        }
    }

    #[test]
    fn rejects_missing_or_non_file_inputs() {
        let directory = tempfile::tempdir().unwrap();
        let speech = directory.path().join("speech.wav");
        let background = directory.path().join("background.wav");
        let output = directory.path().join("out.opus");
        let ffmpeg = directory.path().join("ffmpeg");
        std::fs::write(&speech, b"wav").unwrap();
        std::fs::write(&background, b"wav").unwrap();

        let missing = directory.path().join("missing.wav");
        let error =
            mix_background(&ffmpeg, &missing, &background, &output, "48k", 0.5).unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        let error = mix_background(&ffmpeg, &speech, &missing, &output, "48k", 0.5).unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));

        let dir_input = directory.path().join("folder");
        std::fs::create_dir(&dir_input).unwrap();
        let error =
            mix_background(&ffmpeg, &dir_input, &background, &output, "48k", 0.5).unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        let error = mix_background(&ffmpeg, &speech, &dir_input, &output, "48k", 0.5).unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
    }

    #[cfg(unix)]
    #[test]
    fn runs_ffmpeg_with_loop_filter_and_opus_output() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let speech = directory.path().join("speech.wav");
        let background = directory.path().join("background.wav");
        let output = directory.path().join("nested/dir/chapter.opus");
        std::fs::write(&speech, b"wav").unwrap();
        std::fs::write(&background, b"wav").unwrap();

        let ffmpeg = directory.path().join("ffmpeg.sh");
        let script = r#"#!/bin/sh
log="$(dirname "$0")/argv.log"
: > "$log"
last=""
for arg in "$@"; do
  printf '%s\n' "$arg" >> "$log"
  last="$arg"
done
: > "$last"
"#;
        std::fs::write(&ffmpeg, script).unwrap();
        let mut permissions = std::fs::metadata(&ffmpeg).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&ffmpeg, permissions).unwrap();

        mix_background(&ffmpeg, &speech, &background, &output, "64k", 0.3).unwrap();

        let log = std::fs::read_to_string(directory.path().join("argv.log")).unwrap();
        let args: Vec<&str> = log.lines().collect();
        let speech_arg = speech.to_string_lossy();
        let background_arg = background.to_string_lossy();
        let output_arg = output.to_string_lossy();

        assert!(
            args.windows(2)
                .any(|pair| pair == ["-i", speech_arg.as_ref()]),
            "speech input missing: {args:?}"
        );
        assert!(
            args.windows(4)
                .any(|window| { window == ["-stream_loop", "-1", "-i", background_arg.as_ref()] }),
            "looped background input missing: {args:?}"
        );
        let filter_index = args
            .iter()
            .position(|arg| *arg == "-filter_complex")
            .expect("filter_complex missing");
        assert_eq!(
            args.get(filter_index + 1).copied(),
            Some(background_filter(0.3).as_str())
        );
        assert!(
            args.windows(2).any(|pair| pair == ["-map", "[out]"]),
            "map [out] missing: {args:?}"
        );
        assert!(
            args.windows(2).any(|pair| pair == ["-c:a", "libopus"]),
            "libopus missing: {args:?}"
        );
        assert!(
            args.windows(2).any(|pair| pair == ["-b:a", "64k"]),
            "bitrate missing: {args:?}"
        );
        assert!(
            args.windows(2).any(|pair| pair == ["-ac", "1"]),
            "mono missing: {args:?}"
        );
        assert!(
            args.windows(2).any(|pair| pair == ["-f", "opus"]),
            "opus format missing: {args:?}"
        );
        assert_eq!(args.last().copied(), Some(output_arg.as_ref()));
        assert!(output.is_file(), "output should be created by ffmpeg");
    }

    #[cfg(unix)]
    #[test]
    fn reports_ffmpeg_stderr_on_failure() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let speech = directory.path().join("speech.wav");
        let background = directory.path().join("background.wav");
        let output = directory.path().join("out.opus");
        std::fs::write(&speech, b"wav").unwrap();
        std::fs::write(&background, b"wav").unwrap();

        let ffmpeg = directory.path().join("ffmpeg.sh");
        let script = "#!/bin/sh\necho 'boom: bad stream' >&2\nexit 1\n";
        std::fs::write(&ffmpeg, script).unwrap();
        let mut permissions = std::fs::metadata(&ffmpeg).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&ffmpeg, permissions).unwrap();

        let error = mix_background(&ffmpeg, &speech, &background, &output, "48k", 0.5).unwrap_err();
        match error {
            CoreError::Audio(message) => {
                assert!(
                    message.contains("boom: bad stream"),
                    "unexpected: {message}"
                );
            }
            other => panic!("expected Audio error, got: {other}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn real_ffmpeg_smoke_when_enabled() {
        if std::env::var("AUREA_AUDIO_TESTS").ok().as_deref() != Some("1") {
            return;
        }
        let Ok(ffmpeg) = crate::find_binary("ffmpeg") else {
            return;
        };
        let directory = tempfile::tempdir().unwrap();
        let speech = directory.path().join("speech.wav");
        let background = directory.path().join("background.wav");
        let output = directory.path().join("mixed/out.opus");
        write_sine_wav(&speech, 440.0);
        write_sine_wav(&background, 220.0);
        mix_background(&ffmpeg, &speech, &background, &output, "48k", 0.2).unwrap();
        assert!(std::fs::metadata(&output).unwrap().len() > 0);
    }

    fn write_sine_wav(path: &Path, frequency: f32) {
        let rate: u32 = 22_050;
        let millis: u32 = 400;
        let samples = rate * millis / 1000;
        let data_bytes = samples * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for index in 0..samples {
            let t = index as f32 / rate as f32;
            let sample = (t * frequency * std::f32::consts::TAU).sin() * 0.2;
            bytes.extend_from_slice(&((sample * i16::MAX as f32) as i16).to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }
}
