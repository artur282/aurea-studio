//! Domain model, deterministic text processing, marks schema and job state
//! machine shared by the Aurea Studio CLI, the desktop UI and the MCP server.

pub mod error;
pub mod id;
pub mod job;
pub mod marks;
pub mod model;
pub mod text;

pub use error::CoreError;
pub use id::Id;
pub use job::{transition, JobStatus};
pub use marks::{BookMarks, ChapterMarks, SentenceMark, MARKS_VERSION};
pub use model::{
    Book, Chapter, Cover, ImportedBook, ImportedChapter, Job, JobChapter, Pronunciation, Sentence,
    Voice,
};

use time::{format_description::well_known::Rfc3339, OffsetDateTime};

/// Current UTC time as ISO 8601 with milliseconds, the format stored in
/// SQLite and returned by the CLI.
pub fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00.000Z".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_unique_and_time_ordered() {
        let first = Id::new();
        let second = Id::new();
        assert_ne!(first, second);
        assert!(first < second);
        assert_eq!(first.as_str().len(), 36);
    }

    #[test]
    fn job_transitions_follow_the_state_machine() {
        assert_eq!(
            transition(JobStatus::Queued, JobStatus::Running).unwrap(),
            JobStatus::Running
        );
        assert!(transition(JobStatus::Completed, JobStatus::Running).is_err());
        assert!(transition(JobStatus::Cancelled, JobStatus::Queued).is_err());
        assert!(transition(JobStatus::Failed, JobStatus::Queued).is_ok());
        assert!(transition(JobStatus::Running, JobStatus::Paused).is_ok());
        assert!(JobStatus::parse("paused") == Some(JobStatus::Paused));
        assert!(JobStatus::parse("unknown").is_none());
    }

    #[test]
    fn marks_validate_ordering_and_duration() {
        let marks = BookMarks {
            version: MARKS_VERSION,
            book_id: "book".to_owned(),
            title: "Book".to_owned(),
            author: None,
            language: "es".to_owned(),
            voice: "voice".to_owned(),
            duration_ms: 3_000,
            chapters: vec![ChapterMarks {
                index: 0,
                title: "One".to_owned(),
                start_ms: 0,
                end_ms: 2_000,
                sentences: vec![
                    SentenceMark {
                        start_ms: 0,
                        end_ms: 1_000,
                        text: "Uno.".to_owned(),
                    },
                    SentenceMark {
                        start_ms: 1_000,
                        end_ms: 2_000,
                        text: "Dos.".to_owned(),
                    },
                ],
            }],
        };
        marks.validate().unwrap();
        let mut broken = marks.clone();
        broken.chapters[0].sentences[1].start_ms = 500;
        assert!(broken.validate().is_err());
        let mut overrun = marks.clone();
        overrun.duration_ms = 1_000;
        assert!(overrun.validate().is_err());
        let json = marks.to_json().unwrap();
        assert!(json.contains("\"start_ms\": 0"));
        assert!(json.contains("\"version\": 1"));
    }

    #[test]
    fn timestamps_are_rfc3339_utc() {
        let now = now_rfc3339();
        assert!(now.ends_with('Z'));
        assert!(now.len() >= 20);
        assert!(now.contains('T'));
    }
}
