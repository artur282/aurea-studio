use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use aurea_core::{Book, CoreError, Id};
use aurea_tts::{
    assemble_marks, convert_chapter, install_voice, list_voices, parse_voice_name, wav_duration_ms,
    write_marks, ChapterAudio, ConvertOptions, Encoder, FfmpegEncoder, PiperSynthesizer,
    PiperVoice, SentenceAudio, Synthesizer,
};

const RATE: u32 = 22_050;

fn write_wav(path: &Path, millis: u64) {
    write_wav_with(path, RATE, 1, 16, millis);
}

fn write_wav_with(path: &Path, rate: u32, channels: u16, bits: u16, millis: u64) {
    let block_align = channels * bits / 8;
    let data_bytes = (rate as u64 * millis / 1000) * block_align as u64;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&((36 + data_bytes) as u32).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * block_align as u32).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data_bytes as u32).to_le_bytes());
    bytes.resize(bytes.len() + data_bytes as usize, 0);
    std::fs::write(path, bytes).unwrap();
}

struct FakeSynthesizer {
    millis: u64,
    fail_on: Option<usize>,
}

impl Synthesizer for FakeSynthesizer {
    fn synthesize(&self, _text: &str, output_wav: &Path, _speed: f32) -> Result<(), CoreError> {
        if self.fail_on == Some(1) && output_wav.to_string_lossy().contains("00001") {
            return Err(CoreError::Audio("synthetic failure".to_owned()));
        }
        write_wav(output_wav, self.millis);
        Ok(())
    }
}

struct FakeEncoder;

impl Encoder for FakeEncoder {
    fn encode_file(&self, _input: &Path, output: &Path) -> Result<(), CoreError> {
        std::fs::write(output, b"fake-opus").unwrap();
        Ok(())
    }

    fn encode_concat(&self, _inputs: &[PathBuf], output: &Path) -> Result<(), CoreError> {
        std::fs::write(output, b"fake-opus").unwrap();
        Ok(())
    }
}

fn sentences() -> Vec<String> {
    vec!["Primera frase.".to_owned(), "Segunda frase.".to_owned()]
}

#[test]
fn converts_a_chapter_with_real_sentence_spans() {
    let directory = tempfile::tempdir().unwrap();
    let work = directory.path().join("work");
    let output = directory.path().join("out/chapter.opus");
    let chapter = convert_chapter(
        &FakeSynthesizer {
            millis: 100,
            fail_on: None,
        },
        &FakeEncoder,
        0,
        "Uno",
        &sentences(),
        &work,
        &output,
        &ConvertOptions::default(),
    )
    .unwrap();
    assert_eq!(chapter.index, 0);
    assert_eq!(chapter.title, "Uno");
    assert_eq!(chapter.duration_ms, 200);
    assert_eq!(chapter.sentences[0].start_ms, 0);
    assert_eq!(chapter.sentences[0].end_ms, 100);
    assert_eq!(chapter.sentences[1].start_ms, 100);
    assert_eq!(chapter.sentences[1].end_ms, 200);
    assert_eq!(std::fs::read(&output).unwrap(), b"fake-opus");
    assert!(!work.exists(), "temp work dir must be cleaned");
    assert!(!output.with_extension("opus.tmp").exists());
}

#[test]
fn keeps_temp_files_when_requested() {
    let directory = tempfile::tempdir().unwrap();
    let work = directory.path().join("work");
    let output = directory.path().join("chapter.opus");
    let options = ConvertOptions {
        keep_temp: true,
        ..ConvertOptions::default()
    };
    convert_chapter(
        &FakeSynthesizer {
            millis: 50,
            fail_on: None,
        },
        &FakeEncoder,
        0,
        "Uno",
        &sentences(),
        &work,
        &output,
        &options,
    )
    .unwrap();
    assert!(work.join("sentence_00000.wav").is_file());
    assert!(work.join("sentence_00001.wav").is_file());
}

#[test]
fn honours_cancellation_and_cleans_up() {
    let directory = tempfile::tempdir().unwrap();
    let work = directory.path().join("work");
    let output = directory.path().join("chapter.opus");
    let cancel = Arc::new(AtomicBool::new(true));
    let options = ConvertOptions {
        cancel: Some(cancel),
        ..ConvertOptions::default()
    };
    let error = convert_chapter(
        &FakeSynthesizer {
            millis: 50,
            fail_on: None,
        },
        &FakeEncoder,
        0,
        "Uno",
        &sentences(),
        &work,
        &output,
        &options,
    )
    .unwrap_err();
    assert!(matches!(error, CoreError::Cancelled));
    assert!(!output.exists());
    assert!(!work.exists());
}

#[test]
fn rejects_empty_chapters_and_invalid_speeds() {
    let directory = tempfile::tempdir().unwrap();
    let work = directory.path().join("work");
    let output = directory.path().join("chapter.opus");
    let error = convert_chapter(
        &FakeSynthesizer {
            millis: 50,
            fail_on: None,
        },
        &FakeEncoder,
        0,
        "Uno",
        &[],
        &work,
        &output,
        &ConvertOptions::default(),
    )
    .unwrap_err();
    assert!(matches!(error, CoreError::InvalidInput(_)));
    let options = ConvertOptions {
        speed: 0.0,
        ..ConvertOptions::default()
    };
    let error = convert_chapter(
        &FakeSynthesizer {
            millis: 50,
            fail_on: None,
        },
        &FakeEncoder,
        0,
        "Uno",
        &sentences(),
        &work,
        &output,
        &options,
    )
    .unwrap_err();
    assert!(matches!(error, CoreError::InvalidInput(_)));
}

#[test]
fn cleans_up_after_a_synthesis_failure() {
    let directory = tempfile::tempdir().unwrap();
    let work = directory.path().join("work");
    let output = directory.path().join("chapter.opus");
    let error = convert_chapter(
        &FakeSynthesizer {
            millis: 50,
            fail_on: Some(1),
        },
        &FakeEncoder,
        0,
        "Uno",
        &sentences(),
        &work,
        &output,
        &ConvertOptions::default(),
    )
    .unwrap_err();
    assert!(matches!(error, CoreError::Audio(_)));
    assert!(!work.exists());
}

fn sample_book() -> Book {
    Book {
        id: Id::from("book-1"),
        title: "El libro".to_owned(),
        author: Some("Ana Pérez".to_owned()),
        language: Some("es".to_owned()),
        cover_path: None,
        source_path: PathBuf::from("/library/source.epub"),
        source_hash: "hash".to_owned(),
        created_at: "2026-12-11T10:00:00.000Z".to_owned(),
        updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
    }
}

#[test]
fn assembles_cumulative_book_marks() {
    let chapters = vec![
        ChapterAudio {
            index: 0,
            title: "Uno".to_owned(),
            opus_path: PathBuf::from("one.opus"),
            duration_ms: 200,
            sentences: vec![
                SentenceAudio {
                    text: "Primera.".to_owned(),
                    start_ms: 0,
                    end_ms: 100,
                },
                SentenceAudio {
                    text: "Segunda.".to_owned(),
                    start_ms: 100,
                    end_ms: 200,
                },
            ],
        },
        ChapterAudio {
            index: 1,
            title: "Dos".to_owned(),
            opus_path: PathBuf::from("two.opus"),
            duration_ms: 150,
            sentences: vec![SentenceAudio {
                text: "Tercera.".to_owned(),
                start_ms: 0,
                end_ms: 150,
            }],
        },
    ];
    let marks = assemble_marks(&sample_book(), "es_ES-sharvard-medium", "es", &chapters).unwrap();
    assert_eq!(marks.version, 1);
    assert_eq!(marks.duration_ms, 350);
    assert_eq!(marks.chapters[1].start_ms, 200);
    assert_eq!(marks.chapters[1].end_ms, 350);
    assert_eq!(marks.chapters[1].sentences[0].start_ms, 200);
    assert_eq!(marks.chapters[1].sentences[0].end_ms, 350);
    marks.validate().unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("book.marks.json");
    write_marks(&marks, &path).unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["duration_ms"], 350);
    assert_eq!(json["chapters"][0]["sentences"][0]["start_ms"], 0);
    assert!(!path.with_extension("json.tmp").exists());
}

#[test]
fn parses_voice_names_with_fallbacks() {
    assert_eq!(
        parse_voice_name("es_ES-sharvard-medium"),
        (
            "es_ES".to_owned(),
            "sharvard".to_owned(),
            "medium".to_owned()
        )
    );
    assert_eq!(
        parse_voice_name("en_US-amy"),
        ("en_US".to_owned(), "amy".to_owned(), "unknown".to_owned())
    );
    assert_eq!(
        parse_voice_name("amy"),
        ("und".to_owned(), "amy".to_owned(), "unknown".to_owned())
    );
}

fn make_voice(root: &Path, name: &str, sample_rate: u32) -> PathBuf {
    let directory = root.join(name);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("voice.onnx"), b"onnx").unwrap();
    std::fs::write(
        directory.join("voice.onnx.json"),
        format!(r#"{{"audio":{{"sample_rate":{sample_rate}}}}}"#),
    )
    .unwrap();
    directory
}

#[test]
fn inspects_lists_and_installs_voices() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("voices");
    make_voice(&root, "es_ES-sharvard-medium", 22_050);
    make_voice(&root, "en_US-amy-low", 16_000);
    let voices = list_voices(&root).unwrap();
    assert_eq!(voices.len(), 2);
    assert_eq!(voices[0].language, "en_US");
    assert_eq!(voices[1].id, "es_ES-sharvard-medium");
    assert_eq!(voices[1].sample_rate, 22_050);
    assert_eq!(voices[1].quality, "medium");
    assert!(list_voices(&directory.path().join("missing"))
        .unwrap()
        .is_empty());

    let source_root = directory.path().join("source");
    let source = make_voice(&source_root, "es_MX-carlfm-x_low", 16_000);
    let installed = install_voice(&source, &root).unwrap();
    assert_eq!(installed.id, "es_MX-carlfm-x_low");
    assert!(root.join("es_MX-carlfm-x_low/voice.onnx").is_file());
    assert!(matches!(
        install_voice(&source, &root).unwrap_err(),
        CoreError::Duplicate(_)
    ));
}

#[test]
fn reports_missing_tools_with_the_dependency_exit_code() {
    let error = aurea_tts::find_binary("aurea-definitely-missing-binary").unwrap_err();
    assert!(matches!(error, CoreError::MissingDependency(_)));
    assert_eq!(error.exit_code(), 5);
}

#[test]
fn piper_rejects_invalid_input_before_spawning() {
    let voice = PiperVoice {
        name: "test".to_owned(),
        model: PathBuf::from("/missing/model.onnx"),
        config: PathBuf::from("/missing/model.onnx.json"),
    };
    let synthesizer = PiperSynthesizer::new(voice, PathBuf::from("/missing/piper"));
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("sentence.wav");
    assert!(matches!(
        synthesizer.synthesize("hola", &output, 0.0).unwrap_err(),
        CoreError::InvalidInput(_)
    ));
    assert!(matches!(
        synthesizer.synthesize("   ", &output, 1.0).unwrap_err(),
        CoreError::InvalidInput(_)
    ));
}

#[test]
fn reads_wav_duration_from_disk() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("a.wav");
    write_wav_with(&path, 44_100, 2, 24, 750);
    assert_eq!(wav_duration_ms(&path).unwrap(), 750);
}

#[test]
fn real_ffmpeg_smoke_when_enabled() {
    if std::env::var("AUREA_AUDIO_TESTS").ok().as_deref() != Some("1") {
        return;
    }
    let Ok(encoder) = FfmpegEncoder::discover() else {
        return;
    };
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("sentence.wav");
    write_wav(&input, 300);
    let output = directory.path().join("sentence.opus.tmp");
    encoder.encode_file(&input, &output).unwrap();
    assert!(std::fs::metadata(&output).unwrap().len() > 0);
}
