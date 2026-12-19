use std::path::Path;

use aurea_core::CoreError;
use aurea_tts::{remove_voice, PiperVoice};

fn write_voice(dir: &Path, config: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("voice.onnx"), b"onnx").unwrap();
    std::fs::write(dir.join("voice.onnx.json"), config).unwrap();
}

#[test]
fn opens_a_compatible_config_as_is() {
    let directory = tempfile::tempdir().unwrap();
    let voice_dir = directory.path().join("es_ES-carlfm-x_low");
    write_voice(
        &voice_dir,
        r#"{"audio":{"sample_rate":22050},"phoneme_id_map":{"a":[14],"ɪ":[74]}}"#,
    );
    let voice = PiperVoice::open(&voice_dir).unwrap();
    assert_eq!(voice.config, voice_dir.join("voice.onnx.json"));
    assert!(!voice_dir.join("voice.onnx.compat.json").exists());
}

#[test]
fn writes_a_bundled_piper_compatible_config_for_vowel_cluster_voices() {
    let directory = tempfile::tempdir().unwrap();
    let voice_dir = directory.path().join("es_ES-sharvard-medium");
    let original = r#"{
        "audio": {"sample_rate": 22050},
        "vowel_clusters": [["a", "ɪ"]],
        "phoneme_id_map": {"_": [0], "a": [14], "ɪ": [74], "aɪ": [161]},
        "phoneme_map": {"a": ["a"], "aɪ": ["a", "ɪ"]},
        "inference": {"phoneme_silence": {"a": [0.1], "aɪ": [0.2]}}
    }"#;
    write_voice(&voice_dir, original);

    let voice = PiperVoice::open(&voice_dir).unwrap();
    assert_ne!(voice.config, voice_dir.join("voice.onnx.json"));
    assert!(voice.config.is_file());
    assert_eq!(voice.sample_rate().unwrap(), 22_050);

    let sanitized: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&voice.config).unwrap()).unwrap();
    let ids = sanitized["phoneme_id_map"].as_object().unwrap();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains_key("a"));
    assert!(ids.contains_key("ɪ"));
    assert!(!ids.contains_key("aɪ"));
    let phoneme_map = sanitized["phoneme_map"].as_object().unwrap();
    assert_eq!(phoneme_map.len(), 1);
    assert!(phoneme_map.contains_key("a"));
    let silence = sanitized["inference"]["phoneme_silence"]
        .as_object()
        .unwrap();
    assert_eq!(silence.len(), 1);
    assert!(silence.contains_key("a"));

    let untouched: serde_json::Value = serde_json::from_str(original).unwrap();
    let original_on_disk: serde_json::Value =
        serde_json::from_slice(&std::fs::read(voice_dir.join("voice.onnx.json")).unwrap()).unwrap();
    assert_eq!(untouched, original_on_disk);
}

#[test]
fn removes_an_installed_voice_and_rejects_path_traversal() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("voices");
    write_voice(
        &root.join("es_ES-sharvard-medium"),
        r#"{"audio":{"sample_rate":22050}}"#,
    );
    std::fs::write(root.join("outside.txt"), b"keep").unwrap();

    assert!(remove_voice(&root, "es_ES-sharvard-medium").unwrap());
    assert!(!root.join("es_ES-sharvard-medium").exists());
    assert!(!remove_voice(&root, "es_ES-sharvard-medium").unwrap());
    assert!(root.join("outside.txt").is_file());

    for invalid in ["", ".", "..", "../outside.txt", "a/b", "a\\b"] {
        assert!(
            matches!(
                remove_voice(&root, invalid),
                Err(CoreError::InvalidInput(_))
            ),
            "expected invalid voice id {invalid:?}"
        );
    }
    assert!(root.join("outside.txt").is_file());
}
