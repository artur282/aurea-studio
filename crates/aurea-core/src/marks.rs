use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Version of the marks schema written to `book.marks.json`.
pub const MARKS_VERSION: u32 = 1;

/// Book-level sentence marks, consumed by the Aurea Android player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookMarks {
    pub version: u32,
    pub book_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub language: String,
    pub voice: String,
    pub duration_ms: i64,
    pub chapters: Vec<ChapterMarks>,
}

/// Marks for one chapter, with absolute times in the book audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterMarks {
    pub index: u32,
    pub title: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub sentences: Vec<SentenceMark>,
}

/// One sentence and its audio span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SentenceMark {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

impl BookMarks {
    /// Checks the invariants the player relies on: ordered, non-negative and
    /// gapless spans inside the declared duration.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.version != MARKS_VERSION {
            return Err(CoreError::InvalidInput(format!(
                "unsupported marks version {}",
                self.version
            )));
        }
        let mut previous_end = 0_i64;
        for chapter in &self.chapters {
            if chapter.start_ms < previous_end || chapter.end_ms < chapter.start_ms {
                return Err(CoreError::InvalidInput(format!(
                    "chapter {} has an invalid time span",
                    chapter.index
                )));
            }
            previous_end = chapter.end_ms;
            let mut sentence_end = chapter.start_ms;
            for sentence in &chapter.sentences {
                if sentence.start_ms < sentence_end || sentence.end_ms < sentence.start_ms {
                    return Err(CoreError::InvalidInput(format!(
                        "chapter {} has an invalid sentence span",
                        chapter.index
                    )));
                }
                sentence_end = sentence.end_ms;
            }
            if sentence_end > chapter.end_ms {
                return Err(CoreError::InvalidInput(format!(
                    "chapter {} sentences exceed the chapter duration",
                    chapter.index
                )));
            }
        }
        if previous_end > self.duration_ms {
            return Err(CoreError::InvalidInput(
                "chapters exceed the book duration".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, CoreError> {
        serde_json::to_string_pretty(self).map_err(|error| {
            CoreError::InvalidInput(format!("marks serialization failed: {error}"))
        })
    }
}
