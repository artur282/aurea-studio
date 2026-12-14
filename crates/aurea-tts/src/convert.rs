use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use aurea_core::{Book, BookMarks, ChapterMarks, CoreError, SentenceMark, MARKS_VERSION};

use crate::encode::Encoder;
use crate::synthesize::Synthesizer;
use crate::wav::wav_duration_ms;
use crate::DEFAULT_OPUS_BITRATE;

/// One synthesized sentence inside a chapter.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SentenceAudio {
    pub text: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// The encoded audio and measured marks of one chapter.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChapterAudio {
    pub index: u32,
    pub title: String,
    pub opus_path: PathBuf,
    pub duration_ms: i64,
    pub sentences: Vec<SentenceAudio>,
}

/// One sentence to synthesize: visible text, spoken text after pronunciation
/// rewrites, and an optional voice override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceInput {
    pub text: String,
    pub spoken: String,
    pub voice: Option<String>,
}

impl SentenceInput {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let spoken = text.clone();
        Self {
            text,
            spoken,
            voice: None,
        }
    }
}

/// Options for one chapter conversion.
#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub speed: f32,
    pub keep_temp: bool,
    pub bitrate: String,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            speed: 1.0,
            keep_temp: false,
            bitrate: DEFAULT_OPUS_BITRATE.to_owned(),
            cancel: None,
        }
    }
}

/// Synthesizes and encodes one chapter.
///
/// Every sentence becomes a WAV in `work_dir`; the chapter is encoded to
/// `<output_opus>.tmp` and renamed atomically. Sentence marks come from real
/// WAV frame counts, never from estimates.
#[allow(clippy::too_many_arguments)]
pub fn convert_chapter(
    synthesizer: &dyn Synthesizer,
    encoder: &dyn Encoder,
    chapter_index: u32,
    title: &str,
    sentences: &[String],
    work_dir: &Path,
    output_opus: &Path,
    options: &ConvertOptions,
) -> Result<ChapterAudio, CoreError> {
    let inputs: Vec<SentenceInput> = sentences
        .iter()
        .map(|sentence| SentenceInput::new(sentence.clone()))
        .collect();
    convert_chapter_with(
        synthesizer,
        encoder,
        chapter_index,
        title,
        &inputs,
        work_dir,
        output_opus,
        options,
    )
}

/// Synthesizes and encodes one chapter with per-sentence spoken text and
/// optional per-sentence voice overrides. Marks keep the visible text.
#[allow(clippy::too_many_arguments)]
pub fn convert_chapter_with(
    synthesizer: &dyn Synthesizer,
    encoder: &dyn Encoder,
    chapter_index: u32,
    title: &str,
    inputs: &[SentenceInput],
    work_dir: &Path,
    output_opus: &Path,
    options: &ConvertOptions,
) -> Result<ChapterAudio, CoreError> {
    if inputs.is_empty() {
        return Err(CoreError::InvalidInput(
            "no sentences to convert".to_owned(),
        ));
    }
    if !options.speed.is_finite() || options.speed <= 0.0 {
        return Err(CoreError::InvalidInput(
            "speed must be a positive number".to_owned(),
        ));
    }
    let created_work_dir = !work_dir.exists();
    std::fs::create_dir_all(work_dir)?;
    let finish = |result: Result<ChapterAudio, CoreError>| {
        cleanup_work_dir(work_dir, options.keep_temp, created_work_dir);
        result
    };

    let mut wavs = Vec::with_capacity(inputs.len());
    let mut marks = Vec::with_capacity(inputs.len());
    let mut cursor = 0_i64;
    for (index, input) in inputs.iter().enumerate() {
        if is_cancelled(options.cancel.as_ref()) {
            return finish(Err(CoreError::Cancelled));
        }
        let wav = work_dir.join(format!("sentence_{index:05}.wav"));
        if let Err(error) =
            synthesizer.synthesize_for(input.voice.as_deref(), &input.spoken, &wav, options.speed)
        {
            return finish(Err(error));
        }
        let duration = match wav_duration_ms(&wav) {
            Ok(duration) => duration,
            Err(error) => return finish(Err(error)),
        };
        marks.push(SentenceAudio {
            text: input.text.clone(),
            start_ms: cursor,
            end_ms: cursor + duration,
        });
        cursor += duration;
        wavs.push(wav);
    }
    if is_cancelled(options.cancel.as_ref()) {
        return finish(Err(CoreError::Cancelled));
    }
    if let Some(parent) = output_opus.parent() {
        if let Err(error) = std::fs::create_dir_all(parent) {
            return finish(Err(error.into()));
        }
    }
    let temporary = temporary_path(output_opus);
    if let Err(error) = encoder.encode_concat(&wavs, &temporary) {
        let _ = std::fs::remove_file(&temporary);
        return finish(Err(error));
    }
    if let Err(error) = std::fs::rename(&temporary, output_opus) {
        let _ = std::fs::remove_file(&temporary);
        return finish(Err(CoreError::Io(format!(
            "cannot publish {}: {error}",
            output_opus.display()
        ))));
    }
    finish(Ok(ChapterAudio {
        index: chapter_index,
        title: title.to_owned(),
        opus_path: output_opus.to_path_buf(),
        duration_ms: cursor,
        sentences: marks,
    }))
}

/// Builds book-level marks with absolute, cumulative times.
pub fn assemble_marks(
    book: &Book,
    voice: &str,
    language: &str,
    chapters: &[ChapterAudio],
) -> Result<BookMarks, CoreError> {
    if chapters.is_empty() {
        return Err(CoreError::InvalidInput(
            "a book needs at least one converted chapter".to_owned(),
        ));
    }
    let mut chapters_marks = Vec::with_capacity(chapters.len());
    let mut cursor = 0_i64;
    for chapter in chapters {
        let start = cursor;
        let mut sentences = Vec::with_capacity(chapter.sentences.len());
        let mut sentence_cursor = start;
        for sentence in &chapter.sentences {
            let duration = (sentence.end_ms - sentence.start_ms).max(0);
            let sentence_start = sentence_cursor;
            let sentence_end = sentence_start + duration;
            sentences.push(SentenceMark {
                start_ms: sentence_start,
                end_ms: sentence_end,
                text: sentence.text.clone(),
            });
            sentence_cursor = sentence_end;
        }
        let end = start + chapter.duration_ms;
        if sentence_cursor > end {
            return Err(CoreError::InvalidInput(format!(
                "chapter {} sentences exceed its duration",
                chapter.index
            )));
        }
        chapters_marks.push(ChapterMarks {
            index: chapter.index,
            title: chapter.title.clone(),
            start_ms: start,
            end_ms: end,
            sentences,
        });
        cursor = end;
    }
    let marks = BookMarks {
        version: MARKS_VERSION,
        book_id: book.id.to_string(),
        title: book.title.clone(),
        author: book.author.clone(),
        language: language.to_owned(),
        voice: voice.to_owned(),
        duration_ms: cursor,
        chapters: chapters_marks,
    };
    marks.validate()?;
    Ok(marks)
}

/// Writes marks atomically: `<path>.tmp` then rename.
pub fn write_marks(marks: &BookMarks, path: &Path) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = format!("{}\n", marks.to_json()?);
    let temporary = temporary_path(path);
    std::fs::write(&temporary, json)
        .map_err(|error| CoreError::Io(format!("cannot write {}: {error}", temporary.display())))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        CoreError::Io(format!("cannot publish {}: {error}", path.display()))
    })
}

fn temporary_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.tmp", path.display()))
}

fn is_cancelled(flag: Option<&Arc<AtomicBool>>) -> bool {
    flag.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

fn cleanup_work_dir(work_dir: &Path, keep_temp: bool, created: bool) {
    if created && !keep_temp {
        let _ = std::fs::remove_dir_all(work_dir);
    }
}
