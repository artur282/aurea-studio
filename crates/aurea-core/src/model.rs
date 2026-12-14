use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::id::Id;

/// A book in the library, as persisted in the `books` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub id: Id,
    pub title: String,
    pub author: Option<String>,
    pub language: Option<String>,
    pub cover_path: Option<PathBuf>,
    pub source_path: PathBuf,
    pub source_hash: String,
    pub created_at: String,
    pub updated_at: String,
}

/// One chapter of a book.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub id: Id,
    pub book_id: Id,
    pub index: u32,
    pub title: String,
    pub start_sentence: Option<u32>,
    pub end_sentence: Option<u32>,
}

/// One sentence of a chapter, in reading order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sentence {
    pub id: Id,
    pub chapter_id: Id,
    pub index: u32,
    pub text: String,
    pub char_count: u32,
}

/// A cover image extracted from the source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    /// Raw image bytes.
    pub data: Vec<u8>,
    /// File extension without the dot: `jpg`, `png`, `gif` or `webp`.
    pub extension: String,
}

/// The result of importing an EPUB or PDF.
///
/// The importer extracts metadata and paragraphs; sentence splitting is done
/// by [`crate::text`] and persistence by `aurea-store`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedBook {
    pub title: String,
    pub author: Option<String>,
    pub language: Option<String>,
    pub source_path: PathBuf,
    pub source_hash: String,
    pub cover: Option<Cover>,
    pub chapters: Vec<ImportedChapter>,
}

/// A chapter extracted from the source, as paragraphs of plain text.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedChapter {
    pub title: String,
    pub paragraphs: Vec<String>,
}

/// A local Piper voice package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub language: String,
    pub quality: String,
    pub path: PathBuf,
    pub sample_rate: u32,
    pub installed_at: String,
}

/// A conversion job, as persisted in the `jobs` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub id: Id,
    pub book_id: Id,
    pub voice_id: String,
    pub speed: f32,
    pub status: crate::job::JobStatus,
    pub progress: f32,
    pub output_dir: PathBuf,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// One pronunciation rewrite: `pattern` is matched case-insensitively on
/// whole words and replaced with `replacement` in the spoken text only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pronunciation {
    pub id: Id,
    pub book_id: Id,
    pub pattern: String,
    pub replacement: String,
}

/// Per-chapter state of a conversion job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobChapter {
    pub job_id: Id,
    pub chapter_id: Id,
    pub status: crate::job::JobStatus,
    pub audio_path: Option<PathBuf>,
    pub duration_ms: Option<i64>,
    /// Hash of the effective chapter title and sentence text used for the audio.
    pub text_hash: Option<String>,
}
