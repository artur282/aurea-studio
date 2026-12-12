//! Android (Áurea) sidecar export.
//!
//! Áurea reads a per-chapter camelCase sidecar with absolute-to-chapter times
//! and UTF-16 offsets into the chapter text. The desktop marks file stores
//! absolute book times and has no paragraph offsets, so this module re-imports
//! the source book, recomputes the sentence ranges with the core splitter and
//! maps them onto the existing marks.

use std::path::{Path, PathBuf};
use std::process::Command;

use aurea_core::text::split_sentences_with_offsets;
use aurea_core::{BookMarks, CoreError, Id};
use aurea_store::Store;
use serde_json::{json, Value};

use crate::export::bundle_dir;

/// Directory inside the bundle that holds the Android sidecars and audio.
pub const SIDECAR_DIR: &str = "android";
const AUDIO_DIR: &str = "audio";
const PARAGRAPH_SEPARATOR_LEN: usize = 2;

struct SentenceRange {
    text: String,
    paragraph: u32,
    start: usize,
    end: usize,
}

/// Writes `android/chapter_XXXXX.json` beside `book.marks.json`.
pub fn export_android_sidecars(
    store: &Store,
    output_root: &Path,
    book_id: &Id,
) -> Result<Vec<PathBuf>, CoreError> {
    let (book, bundle) = bundle_dir(store, output_root, book_id)?;
    let marks_text = std::fs::read_to_string(bundle.join("book.marks.json"))
        .map_err(|error| CoreError::Io(format!("cannot read book.marks.json: {error}")))?;
    let marks: BookMarks = serde_json::from_str(&marks_text)
        .map_err(|error| CoreError::Storage(format!("invalid book.marks.json: {error}")))?;
    marks.validate()?;

    let imported = aurea_import::import(&book.source_path)?;
    let chapters = store.chapters(book_id)?;
    let language = book.language.as_deref().unwrap_or("und");
    let directory = bundle.join(SIDECAR_DIR);
    let audio_directory = directory.join(AUDIO_DIR);
    std::fs::create_dir_all(&audio_directory)?;
    let ffmpeg = aurea_tts::find_binary("ffmpeg")?;
    let source_audio = bundle.join("book.opus");

    let mut written = Vec::new();
    for chapter in chapters {
        let Some(mark_chapter) = marks
            .chapters
            .iter()
            .find(|candidate| candidate.index == chapter.index)
        else {
            continue;
        };
        let Some(imported_chapter) = imported.chapters.get(chapter.index as usize) else {
            return Err(CoreError::Import(format!(
                "chapter {} is missing from the source book",
                chapter.index
            )));
        };
        let ranges = ranges(&imported_chapter.paragraphs, language);
        if ranges.len() != mark_chapter.sentences.len() {
            return Err(CoreError::Import(format!(
                "chapter {} has {} sentences in the bundle and {} in the source; re-import the book",
                chapter.index,
                mark_chapter.sentences.len(),
                ranges.len()
            )));
        }

        let utterances: Vec<Value> = ranges
            .iter()
            .zip(mark_chapter.sentences.iter())
            .enumerate()
            .map(|(index, (range, sentence))| {
                if range.text != sentence.text {
                    return Err(CoreError::Import(format!(
                        "chapter {} sentence {index} does not match the source; re-import the book",
                        chapter.index
                    )));
                }
                Ok(json!({
                    "i": index,
                    "para": range.paragraph,
                    "startMs": sentence.start_ms - mark_chapter.start_ms,
                    "endMs": sentence.end_ms - mark_chapter.start_ms,
                    "text": sentence.text,
                    "charStart": range.start,
                    "charEnd": range.end,
                }))
            })
            .collect::<Result<_, CoreError>>()?;

        let value = json!({
            "chapter": chapter.index,
            "durationMs": mark_chapter.end_ms - mark_chapter.start_ms,
            "voice": marks.voice,
            "utterances": utterances,
        });
        let path = directory.join(format!("chapter_{:05}.json", chapter.index));
        let temporary = PathBuf::from(format!("{}.tmp", path.display()));
        let json = format!(
            "{}\n",
            serde_json::to_string_pretty(&value).map_err(|error| CoreError::Storage(format!(
                "cannot serialize sidecar: {error}"
            )))?
        );
        std::fs::write(&temporary, json)?;
        std::fs::rename(&temporary, &path).map_err(|error| {
            CoreError::Io(format!("cannot publish {}: {error}", path.display()))
        })?;
        split_audio(
            &ffmpeg,
            &source_audio,
            &audio_directory.join(format!("chapter_{:05}.opus", chapter.index)),
            mark_chapter.start_ms,
            mark_chapter.end_ms - mark_chapter.start_ms,
        )?;
        written.push(path);
    }
    if written.is_empty() {
        return Err(CoreError::NotFound(
            "the bundle has no chapters to export".to_owned(),
        ));
    }
    Ok(written)
}

/// Cuts one chapter out of the final Opus without re-encoding. `-f opus` is
/// explicit because FFmpeg cannot infer the muxer from a `.tmp` file name.
fn split_audio(
    ffmpeg: &Path,
    source: &Path,
    destination: &Path,
    start_ms: i64,
    duration_ms: i64,
) -> Result<(), CoreError> {
    if duration_ms <= 0 {
        return Err(CoreError::Import(format!(
            "chapter at {} ms has no duration",
            start_ms
        )));
    }
    let start = start_ms as f64 / 1000.0;
    let duration = duration_ms as f64 / 1000.0;
    let temporary = PathBuf::from(format!("{}.tmp", destination.display()));
    let output = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-y",
            "-ss",
            &format!("{start:.3}"),
            "-i",
            source.to_str().unwrap_or_default(),
            "-t",
            &format!("{duration:.3}"),
            "-c",
            "copy",
            "-f",
            "opus",
            temporary.to_str().unwrap_or_default(),
        ])
        .output()
        .map_err(|error| CoreError::Io(format!("cannot run ffmpeg: {error}")))?;
    if !output.status.success() {
        return Err(CoreError::Audio(format!(
            "ffmpeg could not split chapter audio: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    std::fs::rename(&temporary, destination).map_err(|error| {
        CoreError::Io(format!("cannot publish {}: {error}", destination.display()))
    })?;
    Ok(())
}

fn ranges(paragraphs: &[String], language: &str) -> Vec<SentenceRange> {
    let mut ranges = Vec::new();
    let mut chapter_offset = 0_usize;
    for (paragraph_index, paragraph) in paragraphs.iter().enumerate() {
        if paragraph.chars().any(char::is_alphanumeric) {
            for (text, start, end) in split_sentences_with_offsets(paragraph, language) {
                ranges.push(SentenceRange {
                    text,
                    paragraph: paragraph_index as u32,
                    start: chapter_offset + utf16_len(&paragraph[..start]),
                    end: chapter_offset + utf16_len(&paragraph[..end]),
                });
            }
        }
        chapter_offset += utf16_len(paragraph) + PARAGRAPH_SEPARATOR_LEN;
    }
    ranges
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_paragraphs_and_utf16_offsets() {
        let paragraphs = vec!["Hola mundo. Otra frase.".to_owned(), "😀 Final.".to_owned()];
        let ranges = ranges(&paragraphs, "es");
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0].paragraph, 0);
        assert_eq!((ranges[0].start, ranges[0].end), (0, 11));
        assert_eq!(ranges[1].paragraph, 0);
        let second = &paragraphs[0][ranges[1].start..ranges[1].end];
        assert_eq!(second, "Otra frase.");
        assert_eq!(ranges[2].paragraph, 1);
        assert_eq!(ranges[2].start, utf16_len(&paragraphs[0]) + 2);
        assert_eq!(ranges[2].text, "😀 Final.");
        assert_eq!(ranges[2].end, ranges[2].start + 9);
    }
}
