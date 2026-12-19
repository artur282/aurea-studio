//! SQLite persistence for the Aurea Studio library.
//!
//! The schema mirrors `docs/plans/03-aurea-studio.md` §4.5. Every operation
//! maps database failures to [`CoreError`] with context; no query is unwrapped.

use std::fmt::Display;
use std::path::{Path, PathBuf};

use aurea_core::text::split_chapter;
use aurea_core::{
    now_rfc3339, Book, Chapter, CoreError, Id, ImportedChapter, Job, JobChapter, JobStatus,
    Pronunciation, Sentence, Voice,
};
use rusqlite::{params, Connection, OptionalExtension, Row};

const SCHEMA_VERSION: i64 = 4;

/// One edited sentence in a chapter diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceChange {
    pub sentence_id: Id,
    pub index: u32,
    pub current: String,
    pub original: String,
}

/// The current chapter content compared with the imported source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterChanges {
    pub title_current: String,
    pub title_original: Option<String>,
    pub sentences: Vec<SentenceChange>,
}

/// A SQLite-backed library store.
pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens (or creates) a database file, creating parent directories.
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let connection = Connection::open(path)
            .map_err(|error| storage("opening the library database", error))?;
        Self::from_connection(connection, true)
    }

    /// Opens a fresh in-memory database, useful for tests and previews.
    pub fn open_in_memory() -> Result<Self, CoreError> {
        let connection = Connection::open_in_memory()
            .map_err(|error| storage("opening an in-memory database", error))?;
        Self::from_connection(connection, false)
    }

    fn from_connection(connection: Connection, file_backed: bool) -> Result<Self, CoreError> {
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|error| storage("enabling foreign keys", error))?;
        if file_backed {
            let _ = connection.execute_batch("PRAGMA journal_mode = WAL;");
        }
        let mut store = Self { connection };
        store.migrate()?;
        Ok(store)
    }

    /// Applies pending migrations. It is idempotent.
    pub fn migrate(&mut self) -> Result<(), CoreError> {
        let version: i64 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|error| storage("reading the schema version", error))?;
        if version >= SCHEMA_VERSION {
            return Ok(());
        }
        let has_original_text = column_exists(&self.connection, "sentences", "original_text")?;
        let has_original_title = column_exists(&self.connection, "chapters", "original_title")?;
        let has_text_hash = column_exists(&self.connection, "job_chapters", "text_hash")?;
        let has_chapter_voice = column_exists(&self.connection, "chapters", "voice_id")?;
        let has_sentence_voice = column_exists(&self.connection, "sentences", "voice_id")?;
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting the migration", error))?;
        transaction
            .execute_batch(
                r#"
CREATE TABLE IF NOT EXISTS books (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT, language TEXT,
  cover_path TEXT, source_path TEXT NOT NULL, source_hash TEXT NOT NULL,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_books_source_hash ON books(source_hash);
CREATE TABLE IF NOT EXISTS chapters (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  "index" INTEGER NOT NULL, title TEXT NOT NULL,
  start_sentence INTEGER, end_sentence INTEGER,
  UNIQUE(book_id, "index")
);
CREATE TABLE IF NOT EXISTS sentences (
  id TEXT PRIMARY KEY,
  chapter_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,
  "index" INTEGER NOT NULL, text TEXT NOT NULL, char_count INTEGER NOT NULL,
  UNIQUE(chapter_id, "index")
);
CREATE INDEX IF NOT EXISTS idx_sentences_chapter ON sentences(chapter_id, "index");
CREATE TABLE IF NOT EXISTS voices (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, language TEXT NOT NULL,
  quality TEXT NOT NULL, path TEXT NOT NULL, sample_rate INTEGER NOT NULL,
  installed_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS jobs (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  voice_id TEXT NOT NULL, speed REAL NOT NULL, status TEXT NOT NULL,
  progress REAL NOT NULL, output_dir TEXT NOT NULL, error TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_jobs_status ON jobs(status);
CREATE TABLE IF NOT EXISTS job_chapters (
  job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  chapter_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,
  status TEXT NOT NULL, audio_path TEXT, duration_ms INTEGER,
  PRIMARY KEY(job_id, chapter_id)
);
CREATE TABLE IF NOT EXISTS devices (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, last_export_at TEXT
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS book_casting (
  book_id TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
  dialogue_voice TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS pronunciations (
  id TEXT PRIMARY KEY,
  book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
  pattern TEXT NOT NULL,
  replacement TEXT NOT NULL,
  UNIQUE(book_id, pattern)
);
"#,
            )
            .map_err(|error| storage("creating the schema", error))?;
        if !has_original_text {
            transaction
                .execute_batch("ALTER TABLE sentences ADD COLUMN original_text TEXT;")
                .map_err(|error| storage("adding the sentence override column", error))?;
        }
        if !has_original_title {
            transaction
                .execute_batch("ALTER TABLE chapters ADD COLUMN original_title TEXT;")
                .map_err(|error| storage("adding the chapter title override column", error))?;
        }
        if !has_text_hash {
            transaction
                .execute_batch("ALTER TABLE job_chapters ADD COLUMN text_hash TEXT;")
                .map_err(|error| storage("adding the chapter text hash", error))?;
        }
        if !has_chapter_voice {
            transaction
                .execute_batch("ALTER TABLE chapters ADD COLUMN voice_id TEXT;")
                .map_err(|error| storage("adding the chapter voice column", error))?;
        }
        if !has_sentence_voice {
            transaction
                .execute_batch("ALTER TABLE sentences ADD COLUMN voice_id TEXT;")
                .map_err(|error| storage("adding the sentence voice column", error))?;
        }
        transaction
            .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
            .map_err(|error| storage("recording the schema version", error))?;
        transaction
            .commit()
            .map_err(|error| storage("committing the migration", error))?;
        Ok(())
    }

    // --- books -----------------------------------------------------------

    /// Inserts a book with its chapters and split sentences in one transaction.
    pub fn insert_book(
        &mut self,
        book: &Book,
        chapters: &[ImportedChapter],
        language: &str,
    ) -> Result<(), CoreError> {
        if self.find_book_by_hash(&book.source_hash)?.is_some() {
            return Err(CoreError::Duplicate(
                "this book is already in the library".to_owned(),
            ));
        }
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting the book transaction", error))?;
        transaction
            .execute(
                "INSERT INTO books (id, title, author, language, cover_path, source_path, source_hash, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    book.id.as_str(),
                    book.title,
                    book.author,
                    book.language,
                    book.cover_path.as_ref().map(|path| path_to_string(path)),
                    path_to_string(&book.source_path),
                    book.source_hash,
                    book.created_at,
                    book.updated_at,
                ],
            )
            .map_err(|error| duplicate_or(error, "inserting the book"))?;

        let mut global_sentence: u32 = 0;
        for (position, chapter) in chapters.iter().enumerate() {
            let chapter_id = Id::new();
            let sentences = split_chapter(&chapter.paragraphs, language);
            let first = sentences.first().map(|_| global_sentence);
            let last = sentences
                .last()
                .map(|_| global_sentence + sentences.len() as u32 - 1);
            transaction
                .execute(
                    r#"INSERT INTO chapters (id, book_id, "index", title, start_sentence, end_sentence)
                       VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
                    params![
                        chapter_id.as_str(),
                        book.id.as_str(),
                        position as i64,
                        chapter.title,
                        first,
                        last,
                    ],
                )
                .map_err(|error| storage("inserting a chapter", error))?;
            for (index, sentence) in sentences.iter().enumerate() {
                transaction
                    .execute(
                        r#"INSERT INTO sentences (id, chapter_id, "index", text, char_count)
                           VALUES (?1, ?2, ?3, ?4, ?5)"#,
                        params![
                            Id::new().as_str(),
                            chapter_id.as_str(),
                            index as i64,
                            sentence,
                            sentence.chars().count() as i64,
                        ],
                    )
                    .map_err(|error| storage("inserting a sentence", error))?;
            }
            global_sentence += sentences.len() as u32;
        }
        transaction
            .commit()
            .map_err(|error| storage("committing the book", error))?;
        Ok(())
    }

    pub fn find_book_by_hash(&self, hash: &str) -> Result<Option<Book>, CoreError> {
        self.connection
            .query_row(
                "SELECT id, title, author, language, cover_path, source_path, source_hash, created_at, updated_at
                 FROM books WHERE source_hash = ?1",
                params![hash],
                book_from_row,
            )
            .optional()
            .map_err(|error| storage("looking up a book by hash", error))
    }

    pub fn get_book(&self, id: &Id) -> Result<Option<Book>, CoreError> {
        self.connection
            .query_row(
                "SELECT id, title, author, language, cover_path, source_path, source_hash, created_at, updated_at
                 FROM books WHERE id = ?1",
                params![id.as_str()],
                book_from_row,
            )
            .optional()
            .map_err(|error| storage("loading a book", error))
    }

    pub fn list_books(&self) -> Result<Vec<Book>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, title, author, language, cover_path, source_path, source_hash, created_at, updated_at
                 FROM books ORDER BY created_at DESC, id DESC",
            )
            .map_err(|error| storage("preparing the book list", error))?;
        let rows = statement
            .query_map([], book_from_row)
            .map_err(|error| storage("listing books", error))?;
        collect(rows)
    }

    pub fn chapters(&self, book_id: &Id) -> Result<Vec<Chapter>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                r#"SELECT id, book_id, "index", title, start_sentence, end_sentence
                   FROM chapters WHERE book_id = ?1 ORDER BY "index""#,
            )
            .map_err(|error| storage("preparing the chapter list", error))?;
        let rows = statement
            .query_map(params![book_id.as_str()], chapter_from_row)
            .map_err(|error| storage("listing chapters", error))?;
        collect(rows)
    }

    pub fn sentences(&self, chapter_id: &Id) -> Result<Vec<Sentence>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                r#"SELECT id, chapter_id, "index", text, char_count
                   FROM sentences WHERE chapter_id = ?1 ORDER BY "index""#,
            )
            .map_err(|error| storage("preparing the sentence list", error))?;
        let rows = statement
            .query_map(params![chapter_id.as_str()], sentence_from_row)
            .map_err(|error| storage("listing sentences", error))?;
        collect(rows)
    }

    pub fn book_sentences(&self, book_id: &Id) -> Result<Vec<(Chapter, Vec<Sentence>)>, CoreError> {
        let mut result = Vec::new();
        for chapter in self.chapters(book_id)? {
            let sentences = self.sentences(&chapter.id)?;
            result.push((chapter, sentences));
        }
        Ok(result)
    }

    /// Replaces one sentence and keeps its original text for a later restore.
    /// Passing the original text clears the override.
    pub fn update_sentence_text(&mut self, sentence_id: &Id, text: &str) -> Result<(), CoreError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(CoreError::InvalidInput(
                "a sentence cannot be empty".to_owned(),
            ));
        }
        let (current, original): (String, Option<String>) = self
            .connection
            .query_row(
                "SELECT text, original_text FROM sentences WHERE id = ?1",
                params![sentence_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| storage("reading a sentence", error))?
            .ok_or_else(|| CoreError::NotFound(format!("sentence {sentence_id}")))?;
        let original = original.unwrap_or(current);
        let char_count = text.chars().count() as i64;
        if text == original {
            self.connection
                .execute(
                    "UPDATE sentences SET text = ?1, original_text = NULL, char_count = ?2 WHERE id = ?3",
                    params![original, char_count, sentence_id.as_str()],
                )
                .map_err(|error| storage("restoring a sentence", error))?;
        } else {
            self.connection
                .execute(
                    "UPDATE sentences SET text = ?1, original_text = ?2, char_count = ?3 WHERE id = ?4",
                    params![text, original, char_count, sentence_id.as_str()],
                )
                .map_err(|error| storage("updating a sentence", error))?;
        }
        Ok(())
    }

    /// Restores one sentence to its imported text.
    pub fn restore_sentence_text(&mut self, sentence_id: &Id) -> Result<bool, CoreError> {
        let updated = self
            .connection
            .execute(
                "UPDATE sentences SET text = original_text, original_text = NULL, \
                 char_count = length(original_text) WHERE id = ?1 AND original_text IS NOT NULL",
                params![sentence_id.as_str()],
            )
            .map_err(|error| storage("restoring a sentence", error))?;
        Ok(updated > 0)
    }

    /// Renames a chapter while preserving its imported title.
    pub fn update_chapter_title(&mut self, chapter_id: &Id, title: &str) -> Result<(), CoreError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(CoreError::InvalidInput(
                "a chapter title cannot be empty".to_owned(),
            ));
        }
        let (current, original): (String, Option<String>) = self
            .connection
            .query_row(
                "SELECT title, original_title FROM chapters WHERE id = ?1",
                params![chapter_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| storage("reading a chapter", error))?
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))?;
        let original = original.unwrap_or(current);
        if title == original {
            self.connection
                .execute(
                    "UPDATE chapters SET title = ?1, original_title = NULL WHERE id = ?2",
                    params![original, chapter_id.as_str()],
                )
                .map_err(|error| storage("restoring a chapter title", error))?;
        } else {
            self.connection
                .execute(
                    "UPDATE chapters SET title = ?1, original_title = ?2 WHERE id = ?3",
                    params![title, original, chapter_id.as_str()],
                )
                .map_err(|error| storage("updating a chapter title", error))?;
        }
        Ok(())
    }

    /// Reports whether one sentence has a text override.
    pub fn sentence_is_edited(&self, sentence_id: &Id) -> Result<bool, CoreError> {
        let edited: i64 = self
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sentences WHERE id = ?1 AND original_text IS NOT NULL)",
                params![sentence_id.as_str()],
                |row| row.get(0),
            )
            .map_err(|error| storage("reading the sentence edit state", error))?;
        Ok(edited != 0)
    }

    /// Restores a chapter title and every edited sentence in one transaction.
    pub fn restore_chapter_text(&mut self, chapter_id: &Id) -> Result<(), CoreError> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting a chapter restore", error))?;
        transaction
            .execute(
                "UPDATE sentences SET text = original_text, original_text = NULL, \
                 char_count = length(original_text) WHERE chapter_id = ?1 AND original_text IS NOT NULL",
                params![chapter_id.as_str()],
            )
            .map_err(|error| storage("restoring chapter sentences", error))?;
        transaction
            .execute(
                "UPDATE chapters SET title = original_title, original_title = NULL \
                 WHERE id = ?1 AND original_title IS NOT NULL",
                params![chapter_id.as_str()],
            )
            .map_err(|error| storage("restoring a chapter title", error))?;
        transaction
            .commit()
            .map_err(|error| storage("committing a chapter restore", error))?;
        Ok(())
    }

    /// Whether the chapter title or any sentence currently has an override.
    pub fn chapter_is_edited(&self, chapter_id: &Id) -> Result<bool, CoreError> {
        let edited: i64 = self
            .connection
            .query_row(
                "SELECT (EXISTS(SELECT 1 FROM chapters WHERE id = ?1 AND original_title IS NOT NULL)) \
                 OR (EXISTS(SELECT 1 FROM sentences WHERE chapter_id = ?1 AND original_text IS NOT NULL))",
                params![chapter_id.as_str()],
                |row| row.get(0),
            )
            .map_err(|error| storage("reading the chapter edit state", error))?;
        Ok(edited != 0)
    }

    pub fn delete_book(&mut self, id: &Id) -> Result<bool, CoreError> {
        let deleted = self
            .connection
            .execute("DELETE FROM books WHERE id = ?1", params![id.as_str()])
            .map_err(|error| storage("deleting a book", error))?;
        Ok(deleted > 0)
    }

    pub fn set_book_cover(
        &mut self,
        id: &Id,
        cover_path: Option<&Path>,
        updated_at: &str,
    ) -> Result<(), CoreError> {
        let updated = self
            .connection
            .execute(
                "UPDATE books SET cover_path = ?1, updated_at = ?2 WHERE id = ?3",
                params![cover_path.map(path_to_string), updated_at, id.as_str()],
            )
            .map_err(|error| storage("updating the cover path", error))?;
        if updated == 0 {
            return Err(CoreError::NotFound(format!("book {id}")));
        }
        Ok(())
    }

    // --- voices ----------------------------------------------------------

    pub fn upsert_voice(&mut self, voice: &Voice) -> Result<(), CoreError> {
        self.connection
            .execute(
                "INSERT INTO voices (id, name, language, quality, path, sample_rate, installed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name, language = excluded.language, quality = excluded.quality,
                   path = excluded.path, sample_rate = excluded.sample_rate, installed_at = excluded.installed_at",
                params![
                    voice.id,
                    voice.name,
                    voice.language,
                    voice.quality,
                    path_to_string(&voice.path),
                    voice.sample_rate,
                    voice.installed_at,
                ],
            )
            .map_err(|error| storage("saving a voice", error))?;
        Ok(())
    }

    pub fn list_voices(&self) -> Result<Vec<Voice>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, name, language, quality, path, sample_rate, installed_at
                 FROM voices ORDER BY language, name",
            )
            .map_err(|error| storage("preparing the voice list", error))?;
        let rows = statement
            .query_map([], voice_from_row)
            .map_err(|error| storage("listing voices", error))?;
        collect(rows)
    }

    pub fn get_voice(&self, id: &str) -> Result<Option<Voice>, CoreError> {
        self.connection
            .query_row(
                "SELECT id, name, language, quality, path, sample_rate, installed_at
                 FROM voices WHERE id = ?1",
                params![id],
                voice_from_row,
            )
            .optional()
            .map_err(|error| storage("loading a voice", error))
    }

    pub fn remove_voice(&mut self, id: &str) -> Result<bool, CoreError> {
        let deleted = self
            .connection
            .execute("DELETE FROM voices WHERE id = ?1", params![id])
            .map_err(|error| storage("removing a voice", error))?;
        Ok(deleted > 0)
    }

    // --- pronunciations --------------------------------------------------

    /// Inserts or updates one pronunciation entry for a book.
    pub fn set_pronunciation(
        &mut self,
        book_id: &Id,
        pattern: &str,
        replacement: &str,
    ) -> Result<Pronunciation, CoreError> {
        let pattern = pattern.trim();
        let replacement = replacement.trim();
        if pattern.is_empty() {
            return Err(CoreError::InvalidInput(
                "a pronunciation pattern cannot be empty".to_owned(),
            ));
        }
        if replacement.is_empty() {
            return Err(CoreError::InvalidInput(
                "a pronunciation replacement cannot be empty".to_owned(),
            ));
        }
        if self.get_book(book_id)?.is_none() {
            return Err(CoreError::NotFound(format!("book {book_id}")));
        }
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting a pronunciation write", error))?;
        transaction
            .execute(
                "INSERT INTO pronunciations (id, book_id, pattern, replacement)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(book_id, pattern) DO UPDATE SET replacement = excluded.replacement",
                params![Id::new().as_str(), book_id.as_str(), pattern, replacement],
            )
            .map_err(|error| storage("saving a pronunciation", error))?;
        let (id, stored_pattern, stored_replacement): (String, String, String) = transaction
            .query_row(
                "SELECT id, pattern, replacement FROM pronunciations
                 WHERE book_id = ?1 AND pattern = ?2",
                params![book_id.as_str(), pattern],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|error| storage("reading the saved pronunciation", error))?;
        transaction
            .commit()
            .map_err(|error| storage("committing a pronunciation write", error))?;
        Ok(Pronunciation {
            id: Id::from(id),
            book_id: book_id.clone(),
            pattern: stored_pattern,
            replacement: stored_replacement,
        })
    }

    /// Lists a book's pronunciation entries by pattern.
    pub fn pronunciations(&self, book_id: &Id) -> Result<Vec<Pronunciation>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, book_id, pattern, replacement FROM pronunciations
                 WHERE book_id = ?1 ORDER BY pattern COLLATE NOCASE, id",
            )
            .map_err(|error| storage("preparing the pronunciation list", error))?;
        let rows = statement
            .query_map(params![book_id.as_str()], |row| {
                Ok(Pronunciation {
                    id: Id::from(row.get::<_, String>(0)?),
                    book_id: Id::from(row.get::<_, String>(1)?),
                    pattern: row.get(2)?,
                    replacement: row.get(3)?,
                })
            })
            .map_err(|error| storage("listing pronunciations", error))?;
        collect(rows)
    }

    /// Removes one pattern from a book's pronunciation dictionary.
    pub fn remove_pronunciation(&mut self, book_id: &Id, pattern: &str) -> Result<bool, CoreError> {
        let deleted = self
            .connection
            .execute(
                "DELETE FROM pronunciations WHERE book_id = ?1 AND pattern = ?2",
                params![book_id.as_str(), pattern.trim()],
            )
            .map_err(|error| storage("removing a pronunciation", error))?;
        Ok(deleted > 0)
    }

    // --- chapter restructuring -------------------------------------------

    /// Returns the current and imported text of every changed part of a chapter.
    pub fn chapter_changes(&self, chapter_id: &Id) -> Result<ChapterChanges, CoreError> {
        let (title_current, title_original): (String, Option<String>) = self
            .connection
            .query_row(
                "SELECT title, original_title FROM chapters WHERE id = ?1",
                params![chapter_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| storage("reading a chapter for the diff", error))?
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))?;
        let mut statement = self
            .connection
            .prepare(
                r#"SELECT id, "index", text, original_text FROM sentences
                   WHERE chapter_id = ?1 AND original_text IS NOT NULL ORDER BY "index""#,
            )
            .map_err(|error| storage("preparing a chapter diff", error))?;
        let rows = statement
            .query_map(params![chapter_id.as_str()], |row| {
                Ok(SentenceChange {
                    sentence_id: Id::from(row.get::<_, String>(0)?),
                    index: row.get(1)?,
                    current: row.get(2)?,
                    original: row.get(3)?,
                })
            })
            .map_err(|error| storage("reading a chapter diff", error))?;
        let sentences = collect(rows)?;
        Ok(ChapterChanges {
            title_current,
            title_original,
            sentences,
        })
    }

    /// Reorders every chapter of a book; `ordered` must list each chapter id
    /// exactly once.
    pub fn reorder_chapters(&mut self, book_id: &Id, ordered: &[Id]) -> Result<(), CoreError> {
        let chapters = self.chapters(book_id)?;
        if ordered.len() != chapters.len()
            || ordered
                .iter()
                .any(|id| !chapters.iter().any(|chapter| &chapter.id == id))
        {
            return Err(CoreError::InvalidInput(
                "the chapter order must list every chapter exactly once".to_owned(),
            ));
        }
        let mut seen = std::collections::HashSet::new();
        if ordered.iter().any(|id| !seen.insert(id)) {
            return Err(CoreError::InvalidInput(
                "the chapter order must list every chapter exactly once".to_owned(),
            ));
        }
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting a chapter reorder", error))?;
        renumber_chapters(&transaction, book_id, ordered)?;
        transaction
            .commit()
            .map_err(|error| storage("committing a chapter reorder", error))?;
        Ok(())
    }

    /// Merges the chapter at `chapter_id` with the next chapter of its book.
    /// The first chapter survives and keeps its title; the second is removed.
    pub fn merge_with_next(&mut self, chapter_id: &Id) -> Result<Id, CoreError> {
        let (book_id, _): (String, i64) = self
            .connection
            .query_row(
                r#"SELECT book_id, "index" FROM chapters WHERE id = ?1"#,
                params![chapter_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| storage("reading a chapter to merge", error))?
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))?;
        let book_id = Id::from(book_id);
        let chapters = self.chapters(&book_id)?;
        let position = chapters
            .iter()
            .position(|chapter| &chapter.id == chapter_id)
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))?;
        let Some(next) = chapters.get(position + 1) else {
            return Err(CoreError::InvalidInput(
                "the last chapter has no next chapter to merge with".to_owned(),
            ));
        };
        let next_id = next.id.clone();
        let next_sentences = self.sentences(&next_id)?;
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting a chapter merge", error))?;
        let first_count: i64 = transaction
            .query_row(
                r#"SELECT COUNT(*) FROM sentences WHERE chapter_id = ?1"#,
                params![chapter_id.as_str()],
                |row| row.get(0),
            )
            .map_err(|error| storage("counting merged sentences", error))?;
        for (offset, sentence) in next_sentences.iter().enumerate() {
            transaction
                .execute(
                    r#"UPDATE sentences SET chapter_id = ?1, "index" = ?2 WHERE id = ?3"#,
                    params![
                        chapter_id.as_str(),
                        first_count + offset as i64,
                        sentence.id.as_str()
                    ],
                )
                .map_err(|error| storage("moving a merged sentence", error))?;
        }
        transaction
            .execute(
                "DELETE FROM chapters WHERE id = ?1",
                params![next_id.as_str()],
            )
            .map_err(|error| storage("removing the merged chapter", error))?;
        let ordered: Vec<Id> = chapters
            .iter()
            .filter(|chapter| chapter.id != next_id)
            .map(|chapter| chapter.id.clone())
            .collect();
        renumber_chapters(&transaction, &book_id, &ordered)?;
        transaction
            .commit()
            .map_err(|error| storage("committing a chapter merge", error))?;
        Ok(chapter_id.clone())
    }

    /// Splits a chapter before `sentence_index` (1-based relative to its
    /// sentences), moving the tail into a new chapter titled `title`.
    pub fn split_chapter(
        &mut self,
        chapter_id: &Id,
        sentence_index: u32,
        title: &str,
    ) -> Result<Id, CoreError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(CoreError::InvalidInput(
                "a chapter title cannot be empty".to_owned(),
            ));
        }
        let (book_id, _): (String, i64) = self
            .connection
            .query_row(
                r#"SELECT book_id, "index" FROM chapters WHERE id = ?1"#,
                params![chapter_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| storage("reading a chapter to split", error))?
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))?;
        let book_id = Id::from(book_id);
        let sentences = self.sentences(chapter_id)?;
        let split = sentence_index as usize;
        if split == 0 || split >= sentences.len() {
            return Err(CoreError::InvalidInput(format!(
                "the split point must be between 1 and {}",
                sentences.len().saturating_sub(1)
            )));
        }
        let chapters = self.chapters(&book_id)?;
        let position = chapters
            .iter()
            .position(|chapter| &chapter.id == chapter_id)
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))?;
        let new_id = Id::new();
        let temporary_index = chapters
            .iter()
            .map(|chapter| chapter.index as i64)
            .max()
            .unwrap_or(-1)
            + 1;
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting a chapter split", error))?;
        transaction
            .execute(
                r#"INSERT INTO chapters (id, book_id, "index", title, start_sentence, end_sentence)
                   VALUES (?1, ?2, ?3, ?4, NULL, NULL)"#,
                params![new_id.as_str(), book_id.as_str(), temporary_index, title],
            )
            .map_err(|error| storage("creating the split chapter", error))?;
        for (offset, sentence) in sentences.iter().skip(split).enumerate() {
            transaction
                .execute(
                    r#"UPDATE sentences SET chapter_id = ?1, "index" = ?2 WHERE id = ?3"#,
                    params![new_id.as_str(), offset as i64, sentence.id.as_str()],
                )
                .map_err(|error| storage("moving a split sentence", error))?;
        }
        let mut ordered: Vec<Id> = chapters.iter().map(|chapter| chapter.id.clone()).collect();
        ordered.insert(position + 1, new_id.clone());
        renumber_chapters(&transaction, &book_id, &ordered)?;
        transaction
            .commit()
            .map_err(|error| storage("committing a chapter split", error))?;
        Ok(new_id)
    }

    // --- casting ---------------------------------------------------------

    /// Assigns a voice override to a chapter, or clears it with None.
    pub fn set_chapter_voice(
        &mut self,
        chapter_id: &Id,
        voice: Option<&str>,
    ) -> Result<(), CoreError> {
        let voice = normalize_voice(voice);
        let updated = self
            .connection
            .execute(
                "UPDATE chapters SET voice_id = ?1 WHERE id = ?2",
                params![voice, chapter_id.as_str()],
            )
            .map_err(|error| storage("saving a chapter voice", error))?;
        if updated == 0 {
            return Err(CoreError::NotFound(format!("chapter {chapter_id}")));
        }
        Ok(())
    }

    /// Returns the chapter voice override, if any.
    pub fn chapter_voice(&self, chapter_id: &Id) -> Result<Option<String>, CoreError> {
        self.connection
            .query_row(
                "SELECT voice_id FROM chapters WHERE id = ?1",
                params![chapter_id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| storage("reading a chapter voice", error))?
            .ok_or_else(|| CoreError::NotFound(format!("chapter {chapter_id}")))
    }

    /// Assigns a voice override to a sentence, or clears it with None.
    pub fn set_sentence_voice(
        &mut self,
        sentence_id: &Id,
        voice: Option<&str>,
    ) -> Result<(), CoreError> {
        let voice = normalize_voice(voice);
        let updated = self
            .connection
            .execute(
                "UPDATE sentences SET voice_id = ?1 WHERE id = ?2",
                params![voice, sentence_id.as_str()],
            )
            .map_err(|error| storage("saving a sentence voice", error))?;
        if updated == 0 {
            return Err(CoreError::NotFound(format!("sentence {sentence_id}")));
        }
        Ok(())
    }

    /// Sentence voice overrides in a chapter, in reading order.
    pub fn sentence_voice_overrides(
        &self,
        chapter_id: &Id,
    ) -> Result<Vec<(Id, String)>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                r#"SELECT id, voice_id FROM sentences
                   WHERE chapter_id = ?1 AND voice_id IS NOT NULL ORDER BY "index""#,
            )
            .map_err(|error| storage("preparing the sentence voice list", error))?;
        let rows = statement
            .query_map(params![chapter_id.as_str()], |row| {
                Ok((Id::from(row.get::<_, String>(0)?), row.get::<_, String>(1)?))
            })
            .map_err(|error| storage("listing sentence voices", error))?;
        collect(rows)
    }

    /// Returns one sentence's voice override, if any.
    pub fn sentence_voice(&self, sentence_id: &Id) -> Result<Option<String>, CoreError> {
        self.connection
            .query_row(
                "SELECT voice_id FROM sentences WHERE id = ?1",
                params![sentence_id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| storage("reading a sentence voice", error))?
            .ok_or_else(|| CoreError::NotFound(format!("sentence {sentence_id}")))
    }

    /// Sets the automatic dialogue voice for a book, or clears it with None.
    pub fn set_dialogue_voice(
        &mut self,
        book_id: &Id,
        voice: Option<&str>,
    ) -> Result<(), CoreError> {
        if self.get_book(book_id)?.is_none() {
            return Err(CoreError::NotFound(format!("book {book_id}")));
        }
        match normalize_voice(voice) {
            Some(voice) => {
                self.connection
                    .execute(
                        "INSERT INTO book_casting (book_id, dialogue_voice) VALUES (?1, ?2)
                         ON CONFLICT(book_id) DO UPDATE SET dialogue_voice = excluded.dialogue_voice",
                        params![book_id.as_str(), voice],
                    )
                    .map_err(|error| storage("saving the dialogue voice", error))?;
            }
            None => {
                self.connection
                    .execute(
                        "DELETE FROM book_casting WHERE book_id = ?1",
                        params![book_id.as_str()],
                    )
                    .map_err(|error| storage("clearing the dialogue voice", error))?;
            }
        }
        Ok(())
    }

    /// Returns the dialogue voice configured for a book.
    pub fn dialogue_voice(&self, book_id: &Id) -> Result<Option<String>, CoreError> {
        self.connection
            .query_row(
                "SELECT dialogue_voice FROM book_casting WHERE book_id = ?1",
                params![book_id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| storage("reading the dialogue voice", error))
    }

    // --- jobs ------------------------------------------------------------

    pub fn insert_job(&mut self, job: &Job) -> Result<(), CoreError> {
        self.connection
            .execute(
                "INSERT INTO jobs (id, book_id, voice_id, speed, status, progress, output_dir, error, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    job.id.as_str(),
                    job.book_id.as_str(),
                    job.voice_id,
                    job.speed,
                    job.status.as_str(),
                    job.progress,
                    path_to_string(&job.output_dir),
                    job.error,
                    job.created_at,
                    job.updated_at,
                ],
            )
            .map_err(|error| storage("inserting a job", error))?;
        Ok(())
    }

    pub fn update_job(&mut self, job: &Job) -> Result<(), CoreError> {
        let stored = self
            .get_job(&job.id)?
            .ok_or_else(|| CoreError::NotFound(format!("job {}", job.id)))?;
        if stored.status != job.status {
            stored
                .status
                .can_transition_to(job.status)
                .then_some(())
                .ok_or_else(|| {
                    CoreError::InvalidInput(format!(
                        "cannot move a job from '{}' to '{}'",
                        stored.status, job.status
                    ))
                })?;
        }
        let updated = self
            .connection
            .execute(
                "UPDATE jobs SET book_id = ?1, voice_id = ?2, speed = ?3, status = ?4,
                 progress = ?5, output_dir = ?6, error = ?7, created_at = ?8, updated_at = ?9
                 WHERE id = ?10",
                params![
                    job.book_id.as_str(),
                    job.voice_id,
                    job.speed,
                    job.status.as_str(),
                    job.progress,
                    path_to_string(&job.output_dir),
                    job.error,
                    job.created_at,
                    job.updated_at,
                    job.id.as_str(),
                ],
            )
            .map_err(|error| storage("updating a job", error))?;
        if updated == 0 {
            return Err(CoreError::NotFound(format!("job {}", job.id)));
        }
        Ok(())
    }

    pub fn set_job_progress(&mut self, id: &Id, progress: f32) -> Result<(), CoreError> {
        if progress.is_nan() {
            return Err(CoreError::InvalidInput(
                "job progress cannot be NaN".to_owned(),
            ));
        }
        let progress = progress.clamp(0.0, 1.0);
        let updated = self
            .connection
            .execute(
                "UPDATE jobs SET progress = ?1, updated_at = ?2 WHERE id = ?3",
                params![progress, now_rfc3339(), id.as_str()],
            )
            .map_err(|error| storage("updating job progress", error))?;
        if updated == 0 {
            return Err(CoreError::NotFound(format!("job {id}")));
        }
        Ok(())
    }

    pub fn get_job(&self, id: &Id) -> Result<Option<Job>, CoreError> {
        self.connection
            .query_row(
                "SELECT id, book_id, voice_id, speed, status, progress, output_dir, error, created_at, updated_at
                 FROM jobs WHERE id = ?1",
                params![id.as_str()],
                job_from_row,
            )
            .optional()
            .map_err(|error| storage("loading a job", error))
    }

    pub fn list_jobs(&self) -> Result<Vec<Job>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, book_id, voice_id, speed, status, progress, output_dir, error, created_at, updated_at
                 FROM jobs ORDER BY created_at DESC, id DESC",
            )
            .map_err(|error| storage("preparing the job list", error))?;
        let rows = statement
            .query_map([], job_from_row)
            .map_err(|error| storage("listing jobs", error))?;
        collect(rows)
    }

    pub fn list_jobs_for_book(&self, book_id: &Id) -> Result<Vec<Job>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT id, book_id, voice_id, speed, status, progress, output_dir, error, created_at, updated_at
                 FROM jobs WHERE book_id = ?1 ORDER BY created_at DESC, id DESC",
            )
            .map_err(|error| storage("preparing the book job list", error))?;
        let rows = statement
            .query_map(params![book_id.as_str()], job_from_row)
            .map_err(|error| storage("listing book jobs", error))?;
        collect(rows)
    }

    pub fn upsert_job_chapter(&mut self, chapter: &JobChapter) -> Result<(), CoreError> {
        self.connection
            .execute(
                "INSERT INTO job_chapters (job_id, chapter_id, status, audio_path, duration_ms, text_hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(job_id, chapter_id) DO UPDATE SET
                   status = excluded.status, audio_path = excluded.audio_path, duration_ms = excluded.duration_ms,
                   text_hash = excluded.text_hash",
                params![
                    chapter.job_id.as_str(),
                    chapter.chapter_id.as_str(),
                    chapter.status.as_str(),
                    chapter.audio_path.as_ref().map(|path| path_to_string(path)),
                    chapter.duration_ms,
                    chapter.text_hash,
                ],
            )
            .map_err(|error| storage("saving a job chapter", error))?;
        Ok(())
    }

    pub fn job_chapters(&self, job_id: &Id) -> Result<Vec<JobChapter>, CoreError> {
        let mut statement = self
            .connection
            .prepare(
                r#"SELECT jc.job_id, jc.chapter_id, jc.status, jc.audio_path, jc.duration_ms, jc.text_hash
                   FROM job_chapters jc
                   JOIN chapters c ON c.id = jc.chapter_id
                   WHERE jc.job_id = ?1 ORDER BY c."index""#,
            )
            .map_err(|error| storage("preparing the job chapter list", error))?;
        let rows = statement
            .query_map(params![job_id.as_str()], job_chapter_from_row)
            .map_err(|error| storage("listing job chapters", error))?;
        collect(rows)
    }

    pub fn delete_job(&mut self, id: &Id) -> Result<bool, CoreError> {
        let deleted = self
            .connection
            .execute("DELETE FROM jobs WHERE id = ?1", params![id.as_str()])
            .map_err(|error| storage("deleting a job", error))?;
        Ok(deleted > 0)
    }

    pub fn recover_interrupted_jobs(&mut self) -> Result<usize, CoreError> {
        let now = now_rfc3339();
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| storage("starting job recovery", error))?;
        transaction
            .execute(
                "UPDATE job_chapters SET status = 'paused' WHERE status = 'running'",
                [],
            )
            .map_err(|error| storage("pausing running job chapters", error))?;
        let moved = transaction
            .execute(
                "UPDATE jobs SET status = 'paused', updated_at = ?1 WHERE status = 'running'",
                params![now],
            )
            .map_err(|error| storage("pausing running jobs", error))?;
        transaction
            .commit()
            .map_err(|error| storage("committing job recovery", error))?;
        Ok(moved)
    }

    // --- settings --------------------------------------------------------

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, CoreError> {
        self.connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| storage("reading a setting", error))
    }

    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<(), CoreError> {
        self.connection
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|error| storage("writing a setting", error))?;
        Ok(())
    }
}

fn renumber_chapters(
    transaction: &rusqlite::Transaction<'_>,
    book_id: &Id,
    ordered: &[Id],
) -> Result<(), CoreError> {
    for (position, id) in ordered.iter().enumerate() {
        transaction
            .execute(
                r#"UPDATE chapters SET "index" = ?1 WHERE book_id = ?2 AND id = ?3"#,
                params![-(position as i64) - 1, book_id.as_str(), id.as_str()],
            )
            .map_err(|error| storage("staging a chapter index", error))?;
    }
    for (position, id) in ordered.iter().enumerate() {
        transaction
            .execute(
                r#"UPDATE chapters SET "index" = ?1 WHERE id = ?2"#,
                params![position as i64, id.as_str()],
            )
            .map_err(|error| storage("updating a chapter index", error))?;
    }
    Ok(())
}

fn normalize_voice(voice: Option<&str>) -> Option<String> {
    voice
        .map(str::trim)
        .filter(|voice| !voice.is_empty())
        .map(str::to_owned)
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> Result<bool, CoreError> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| storage("reading the table columns", error))?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| storage("listing the table columns", error))?;
    for name in columns {
        if name.map_err(|error| storage("reading a column name", error))? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn storage(context: &str, error: impl Display) -> CoreError {
    CoreError::Storage(format!("{context}: {error}"))
}

fn duplicate_or(error: rusqlite::Error, context: &str) -> CoreError {
    let text = error.to_string();
    if text.contains("UNIQUE") || text.contains("unique") {
        CoreError::Duplicate("this book is already in the library".to_owned())
    } else {
        storage(context, error)
    }
}

fn path_to_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn optional_path(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<PathBuf>> {
    let value: Option<String> = row.get(index)?;
    Ok(value.map(PathBuf::from))
}

fn status_from_row(row: &Row<'_>, index: usize) -> rusqlite::Result<JobStatus> {
    let value: String = row.get(index)?;
    JobStatus::parse(&value).ok_or_else(|| {
        rusqlite::Error::InvalidColumnType(
            index,
            format!("unknown job status '{value}'"),
            rusqlite::types::Type::Text,
        )
    })
}

fn book_from_row(row: &Row<'_>) -> rusqlite::Result<Book> {
    Ok(Book {
        id: Id::from(row.get::<_, String>(0)?),
        title: row.get(1)?,
        author: row.get(2)?,
        language: row.get(3)?,
        cover_path: optional_path(row, 4)?,
        source_path: PathBuf::from(row.get::<_, String>(5)?),
        source_hash: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn chapter_from_row(row: &Row<'_>) -> rusqlite::Result<Chapter> {
    Ok(Chapter {
        id: Id::from(row.get::<_, String>(0)?),
        book_id: Id::from(row.get::<_, String>(1)?),
        index: row.get::<_, i64>(2)? as u32,
        title: row.get(3)?,
        start_sentence: row.get::<_, Option<i64>>(4)?.map(|value| value as u32),
        end_sentence: row.get::<_, Option<i64>>(5)?.map(|value| value as u32),
    })
}

fn sentence_from_row(row: &Row<'_>) -> rusqlite::Result<Sentence> {
    Ok(Sentence {
        id: Id::from(row.get::<_, String>(0)?),
        chapter_id: Id::from(row.get::<_, String>(1)?),
        index: row.get::<_, i64>(2)? as u32,
        text: row.get(3)?,
        char_count: row.get::<_, i64>(4)? as u32,
    })
}

fn voice_from_row(row: &Row<'_>) -> rusqlite::Result<Voice> {
    Ok(Voice {
        id: row.get(0)?,
        name: row.get(1)?,
        language: row.get(2)?,
        quality: row.get(3)?,
        path: PathBuf::from(row.get::<_, String>(4)?),
        sample_rate: row.get::<_, i64>(5)? as u32,
        installed_at: row.get(6)?,
    })
}

fn job_from_row(row: &Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        id: Id::from(row.get::<_, String>(0)?),
        book_id: Id::from(row.get::<_, String>(1)?),
        voice_id: row.get(2)?,
        speed: row.get::<_, f64>(3)? as f32,
        status: status_from_row(row, 4)?,
        progress: row.get::<_, f64>(5)? as f32,
        output_dir: PathBuf::from(row.get::<_, String>(6)?),
        error: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn job_chapter_from_row(row: &Row<'_>) -> rusqlite::Result<JobChapter> {
    Ok(JobChapter {
        job_id: Id::from(row.get::<_, String>(0)?),
        chapter_id: Id::from(row.get::<_, String>(1)?),
        status: status_from_row(row, 2)?,
        audio_path: optional_path(row, 3)?,
        duration_ms: row.get(4)?,
        text_hash: row.get(5)?,
    })
}

fn collect<T>(
    rows: rusqlite::MappedRows<'_, impl FnMut(&Row<'_>) -> rusqlite::Result<T>>,
) -> Result<Vec<T>, CoreError> {
    let mut values = Vec::new();
    for row in rows {
        values.push(row.map_err(|error| storage("reading a row", error))?);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample_book(id: &str, hash: &str) -> Book {
        Book {
            id: Id::from(id),
            title: "Cien años de soledad".to_owned(),
            author: Some("Gabriel García Márquez".to_owned()),
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("/library/source.epub"),
            source_hash: hash.to_owned(),
            created_at: "2026-12-11T10:00:00.000Z".to_owned(),
            updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
        }
    }

    fn sample_chapters() -> Vec<ImportedChapter> {
        vec![
            ImportedChapter {
                title: "Uno".to_owned(),
                paragraphs: vec![
                    "El sol salió. Luego se fue.".to_owned(),
                    "¿Volverá mañana?".to_owned(),
                ],
            },
            ImportedChapter {
                title: "Dos".to_owned(),
                paragraphs: vec!["Una sola frase.".to_owned()],
            },
        ]
    }

    #[test]
    fn migrate_is_idempotent_and_records_the_version() {
        let mut store = Store::open_in_memory().unwrap();
        store.migrate().unwrap();
        let version: i64 = store
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 4);
    }

    #[test]
    fn edits_and_restores_chapter_text() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapter = store.chapters(&book.id).unwrap().remove(0);
        let sentence = store.sentences(&chapter.id).unwrap().remove(0);

        store
            .update_sentence_text(&sentence.id, "  Texto corregido.  ")
            .unwrap();
        let edited = store.sentences(&chapter.id).unwrap();
        assert_eq!(edited[0].text, "Texto corregido.");
        assert_eq!(
            edited[0].char_count,
            "Texto corregido.".chars().count() as u32
        );
        assert!(store.chapter_is_edited(&chapter.id).unwrap());
        assert!(store.sentence_is_edited(&sentence.id).unwrap());

        store
            .update_chapter_title(&chapter.id, "Capítulo corregido")
            .unwrap();
        assert_eq!(
            store.chapters(&book.id).unwrap()[0].title,
            "Capítulo corregido"
        );

        store.restore_chapter_text(&chapter.id).unwrap();
        assert_eq!(store.sentences(&chapter.id).unwrap()[0].text, sentence.text);
        assert_eq!(store.chapters(&book.id).unwrap()[0].title, chapter.title);
        assert!(!store.chapter_is_edited(&chapter.id).unwrap());
        assert!(!store.sentence_is_edited(&sentence.id).unwrap());
    }

    #[test]
    fn inserts_a_book_with_split_sentences_in_order() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let stored = store.get_book(&book.id).unwrap().unwrap();
        assert_eq!(stored.title, book.title);
        let chapters = store.chapters(&book.id).unwrap();
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].index, 0);
        assert_eq!(chapters[0].title, "Uno");
        assert_eq!(chapters[0].start_sentence, Some(0));
        assert_eq!(chapters[0].end_sentence, Some(2));
        assert_eq!(chapters[1].start_sentence, Some(3));
        let sentences = store.sentences(&chapters[0].id).unwrap();
        assert_eq!(sentences.len(), 3);
        assert_eq!(sentences[0].text, "El sol salió.");
        assert_eq!(sentences[1].text, "Luego se fue.");
        assert_eq!(sentences[2].text, "¿Volverá mañana?");
        assert_eq!(
            sentences[2].char_count,
            "¿Volverá mañana?".chars().count() as u32
        );
    }

    #[test]
    fn rejects_a_duplicate_source_hash() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "same-hash");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let second = sample_book("book-2", "same-hash");
        let error = store
            .insert_book(&second, &sample_chapters(), "es")
            .unwrap_err();
        assert!(matches!(error, CoreError::Duplicate(_)));
        assert_eq!(store.list_books().unwrap().len(), 1);
    }

    #[test]
    fn deletes_a_book_and_cascades() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapters = store.chapters(&book.id).unwrap();
        assert!(store.delete_book(&book.id).unwrap());
        assert!(!store.delete_book(&book.id).unwrap());
        assert!(store.chapters(&book.id).unwrap().is_empty());
        assert!(store.sentences(&chapters[0].id).unwrap().is_empty());
    }

    #[test]
    fn books_are_listed_newest_first() {
        let mut store = Store::open_in_memory().unwrap();
        let mut older = sample_book("book-1", "hash-1");
        older.created_at = "2026-12-10T10:00:00.000Z".to_owned();
        let newer = sample_book("book-2", "hash-2");
        store.insert_book(&older, &sample_chapters(), "es").unwrap();
        store.insert_book(&newer, &sample_chapters(), "es").unwrap();
        let books = store.list_books().unwrap();
        assert_eq!(books[0].id.as_str(), "book-2");
        assert_eq!(books[1].id.as_str(), "book-1");
    }

    fn sample_job() -> Job {
        Job {
            id: Id::from("job-1"),
            book_id: Id::from("book-1"),
            voice_id: "es_ES-sharvard-medium".to_owned(),
            speed: 1.0,
            status: JobStatus::Queued,
            progress: 0.0,
            output_dir: PathBuf::from("/output/book"),
            error: None,
            created_at: "2026-12-11T10:00:00.000Z".to_owned(),
            updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
        }
    }

    #[test]
    fn enforces_job_transitions_and_progress() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let mut job = sample_job();
        store.insert_job(&job).unwrap();
        job.status = JobStatus::Running;
        store.update_job(&job).unwrap();
        job.status = JobStatus::Completed;
        store.update_job(&job).unwrap();
        job.status = JobStatus::Running;
        let error = store.update_job(&job).unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        assert_eq!(
            store.get_job(&job.id).unwrap().unwrap().status,
            JobStatus::Completed
        );
        let error = store.set_job_progress(&job.id, f32::NAN).unwrap_err();
        assert!(matches!(error, CoreError::InvalidInput(_)));
        store.set_job_progress(&job.id, 1.7).unwrap();
        assert_eq!(store.get_job(&job.id).unwrap().unwrap().progress, 1.0);
        let missing = store.set_job_progress(&Id::from("nope"), 0.5).unwrap_err();
        assert!(matches!(missing, CoreError::NotFound(_)));
    }

    #[test]
    fn deletes_a_job_and_cascades_chapters() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapters = store.chapters(&book.id).unwrap();
        let job = sample_job();
        store.insert_job(&job).unwrap();
        store
            .upsert_job_chapter(&JobChapter {
                job_id: job.id.clone(),
                chapter_id: chapters[0].id.clone(),
                status: JobStatus::Completed,
                audio_path: None,
                duration_ms: Some(1200),
                text_hash: None,
            })
            .unwrap();
        assert!(store.delete_job(&job.id).unwrap());
        assert!(!store.delete_job(&job.id).unwrap());
        assert!(store.get_job(&job.id).unwrap().is_none());
        assert!(store.job_chapters(&job.id).unwrap().is_empty());
        assert_eq!(store.list_books().unwrap().len(), 1);
    }

    #[test]
    fn recovers_interrupted_jobs() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let mut job = sample_job();
        store.insert_job(&job).unwrap();
        job.status = JobStatus::Running;
        store.update_job(&job).unwrap();
        assert_eq!(store.recover_interrupted_jobs().unwrap(), 1);
        assert_eq!(
            store.get_job(&job.id).unwrap().unwrap().status,
            JobStatus::Paused
        );
        assert_eq!(store.recover_interrupted_jobs().unwrap(), 0);
    }

    #[test]
    fn stores_and_orders_job_chapters() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapters = store.chapters(&book.id).unwrap();
        let job = sample_job();
        store.insert_job(&job).unwrap();
        for chapter in chapters.iter().rev() {
            store
                .upsert_job_chapter(&JobChapter {
                    job_id: job.id.clone(),
                    chapter_id: chapter.id.clone(),
                    status: JobStatus::Completed,
                    audio_path: Some(PathBuf::from(format!("{}.opus", chapter.index))),
                    duration_ms: Some(1_000),
                    text_hash: Some("hash".to_owned()),
                })
                .unwrap();
        }
        let stored = store.job_chapters(&job.id).unwrap();
        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0].chapter_id, chapters[0].id);
        assert_eq!(stored[1].chapter_id, chapters[1].id);
    }

    #[test]
    fn upserts_lists_and_removes_voices() {
        let mut store = Store::open_in_memory().unwrap();
        let mut voice = Voice {
            id: "es_ES-sharvard-medium".to_owned(),
            name: "sharvard".to_owned(),
            language: "es_ES".to_owned(),
            quality: "medium".to_owned(),
            path: PathBuf::from("/voices/sharvard"),
            sample_rate: 22_050,
            installed_at: "2026-12-11T10:00:00.000Z".to_owned(),
        };
        store.upsert_voice(&voice).unwrap();
        voice.sample_rate = 16_000;
        store.upsert_voice(&voice).unwrap();
        let voices = store.list_voices().unwrap();
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].sample_rate, 16_000);
        assert!(store.get_voice(&voice.id).unwrap().is_some());
        assert!(store.remove_voice(&voice.id).unwrap());
        assert!(store.list_voices().unwrap().is_empty());
    }

    #[test]
    fn stores_settings() {
        let mut store = Store::open_in_memory().unwrap();
        assert!(store.get_setting("theme").unwrap().is_none());
        store.set_setting("theme", "dark").unwrap();
        store.set_setting("theme", "light").unwrap();
        assert_eq!(store.get_setting("theme").unwrap().unwrap(), "light");
    }

    #[test]
    fn a_file_database_survives_reopen() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("library.db");
        {
            let mut store = Store::open(&path).unwrap();
            let book = sample_book("book-1", "hash-1");
            store.insert_book(&book, &sample_chapters(), "es").unwrap();
            let journal: String = store
                .connection
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .unwrap();
            assert_eq!(journal.to_ascii_lowercase(), "wal");
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.list_books().unwrap().len(), 1);
        assert_eq!(store.list_books().unwrap()[0].title, "Cien años de soledad");
    }

    #[test]
    fn stores_chapter_sentence_and_dialogue_voice_overrides() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapters = store.chapters(&book.id).unwrap();
        let sentences = store.sentences(&chapters[0].id).unwrap();
        assert_eq!(store.chapter_voice(&chapters[0].id).unwrap(), None);
        assert_eq!(store.dialogue_voice(&book.id).unwrap(), None);

        store
            .set_chapter_voice(&chapters[0].id, Some("  es_ES-sharvard-medium "))
            .unwrap();
        store
            .set_sentence_voice(&sentences[1].id, Some("en_US-amy-low"))
            .unwrap();
        store
            .set_dialogue_voice(&book.id, Some("es_MX-carlfm-x_low"))
            .unwrap();
        assert_eq!(
            store.chapter_voice(&chapters[0].id).unwrap().as_deref(),
            Some("es_ES-sharvard-medium")
        );
        assert_eq!(
            store.sentence_voice(&sentences[1].id).unwrap().as_deref(),
            Some("en_US-amy-low")
        );
        assert_eq!(
            store.sentence_voice_overrides(&chapters[0].id).unwrap(),
            vec![(sentences[1].id.clone(), "en_US-amy-low".to_owned())]
        );
        assert_eq!(
            store.dialogue_voice(&book.id).unwrap().as_deref(),
            Some("es_MX-carlfm-x_low")
        );

        store.set_chapter_voice(&chapters[0].id, None).unwrap();
        store
            .set_sentence_voice(&sentences[1].id, Some(" "))
            .unwrap();
        store.set_dialogue_voice(&book.id, None).unwrap();
        assert_eq!(store.chapter_voice(&chapters[0].id).unwrap(), None);
        assert_eq!(store.sentence_voice(&sentences[1].id).unwrap(), None);
        assert_eq!(store.dialogue_voice(&book.id).unwrap(), None);
        assert!(matches!(
            store
                .set_chapter_voice(&Id::from("missing"), Some("voice"))
                .unwrap_err(),
            CoreError::NotFound(_)
        ));
        assert!(matches!(
            store
                .set_dialogue_voice(&Id::from("missing"), Some("voice"))
                .unwrap_err(),
            CoreError::NotFound(_)
        ));
    }

    #[test]
    fn stores_pronunciations_and_updates_duplicates() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let created = store
            .set_pronunciation(&book.id, " Worcester ", " Wúster ")
            .unwrap();
        assert_eq!(created.pattern, "Worcester");
        assert_eq!(created.replacement, "Wúster");
        let updated = store
            .set_pronunciation(&book.id, "Worcester", "Wóster")
            .unwrap();
        assert_eq!(updated.id, created.id);
        assert_eq!(updated.replacement, "Wóster");
        store
            .set_pronunciation(&book.id, "García", "Garsía")
            .unwrap();
        let entries = store.pronunciations(&book.id).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].pattern, "García");
        assert_eq!(entries[1].pattern, "Worcester");
        assert!(store.remove_pronunciation(&book.id, "Worcester").unwrap());
        assert!(!store.remove_pronunciation(&book.id, "Worcester").unwrap());
        assert_eq!(store.pronunciations(&book.id).unwrap().len(), 1);
        assert!(store.set_pronunciation(&book.id, " ", "x").is_err());
        assert!(store.set_pronunciation(&book.id, "x", " ").is_err());
        assert!(matches!(
            store
                .set_pronunciation(&Id::from("missing"), "x", "y")
                .unwrap_err(),
            CoreError::NotFound(_)
        ));
    }

    #[test]
    fn reorders_merges_and_splits_chapters() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapters = store.chapters(&book.id).unwrap();
        let order: Vec<Id> = chapters.iter().map(|c| c.id.clone()).rev().collect();
        store.reorder_chapters(&book.id, &order).unwrap();
        let reordered = store.chapters(&book.id).unwrap();
        assert_eq!(reordered[0].id, chapters[1].id);
        assert_eq!(reordered[0].index, 0);
        assert_eq!(reordered[1].id, chapters[0].id);
        assert_eq!(reordered[1].index, 1);
        assert!(store.reorder_chapters(&book.id, &order[..1]).is_err());
        store
            .reorder_chapters(&book.id, &[chapters[0].id.clone(), chapters[1].id.clone()])
            .unwrap();

        let merged = store.merge_with_next(&chapters[0].id).unwrap();
        assert_eq!(merged, chapters[0].id);
        let after_merge = store.chapters(&book.id).unwrap();
        assert_eq!(after_merge.len(), 1);
        assert_eq!(store.sentences(&merged).unwrap().len(), 4);
        assert_eq!(store.sentences(&merged).unwrap()[3].text, "Una sola frase.");
        let indexes: Vec<u32> = store
            .sentences(&merged)
            .unwrap()
            .iter()
            .map(|s| s.index)
            .collect();
        assert_eq!(indexes, vec![0, 1, 2, 3]);
        assert!(store.merge_with_next(&merged).is_err());

        let new_id = store.split_chapter(&merged, 2, "Parte dos").unwrap();
        let after_split = store.chapters(&book.id).unwrap();
        assert_eq!(after_split.len(), 2);
        assert_eq!(after_split[0].id, merged);
        assert_eq!(after_split[1].id, new_id);
        assert_eq!(after_split[1].title, "Parte dos");
        assert_eq!(after_split[1].index, 1);
        assert_eq!(store.sentences(&merged).unwrap().len(), 2);
        let tail = store.sentences(&new_id).unwrap();
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[1].text, "Una sola frase.");
        assert_eq!(tail[1].index, 1);
        assert!(store.split_chapter(&merged, 0, "x").is_err());
        assert!(store.split_chapter(&merged, 2, "x").is_err());
        assert!(store.split_chapter(&merged, 1, " ").is_err());
    }

    #[test]
    fn reports_chapter_changes_for_the_diff_view() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let chapter = store.chapters(&book.id).unwrap().remove(0);
        let sentences = store.sentences(&chapter.id).unwrap();
        store
            .update_chapter_title(&chapter.id, "Uno corregido")
            .unwrap();
        store
            .update_sentence_text(&sentences[1].id, "Luego volvió.")
            .unwrap();
        let changes = store.chapter_changes(&chapter.id).unwrap();
        assert_eq!(changes.title_current, "Uno corregido");
        assert_eq!(changes.title_original.as_deref(), Some("Uno"));
        assert_eq!(changes.sentences.len(), 1);
        assert_eq!(changes.sentences[0].index, 1);
        assert_eq!(changes.sentences[0].original, "Luego se fue.");
        assert_eq!(changes.sentences[0].current, "Luego volvió.");
    }

    #[test]
    fn book_sentences_groups_chapters() {
        let mut store = Store::open_in_memory().unwrap();
        let book = sample_book("book-1", "hash-1");
        store.insert_book(&book, &sample_chapters(), "es").unwrap();
        let grouped = store.book_sentences(&book.id).unwrap();
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].1.len(), 3);
        assert_eq!(grouped[1].1.len(), 1);
    }
}
