use std::path::{Path, PathBuf};

use aurea_core::CoreError;
use aurea_store::Store;

/// The on-disk Aurea Studio layout: books, voices, output and temp files under
/// one configurable root (default `~/AureaStudio`).
#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// Resolves the data root from an explicit path, `AUREA_STUDIO_HOME` or `$HOME`.
    pub fn new(root: Option<PathBuf>) -> Result<Self, CoreError> {
        let root = match root {
            Some(root) => root,
            None => {
                if let Some(root) = std::env::var_os("AUREA_STUDIO_HOME") {
                    PathBuf::from(root)
                } else {
                    let home = std::env::var_os("HOME").ok_or_else(|| {
                        CoreError::InvalidInput(
                            "cannot determine the home directory; pass --data-dir".to_owned(),
                        )
                    })?;
                    PathBuf::from(home).join("AureaStudio")
                }
            }
        };
        Ok(Self { root })
    }

    pub fn from_root(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn library_dir(&self) -> PathBuf {
        self.root.join("library")
    }

    pub fn voices_dir(&self) -> PathBuf {
        self.root.join("voices")
    }

    pub fn output_dir(&self) -> PathBuf {
        self.root.join("output")
    }

    pub fn temp_dir(&self) -> PathBuf {
        self.root.join("temp")
    }

    /// Directory for app-managed runtimes such as Piper.
    pub fn bin_dir(&self) -> PathBuf {
        self.root.join("bin")
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join("library.db")
    }

    /// Opens the library database and recovers jobs interrupted by a crash
    /// (running jobs become paused so they can be resumed).
    pub fn open_store(&self) -> Result<Store, CoreError> {
        std::fs::create_dir_all(&self.root)?;
        let mut store = Store::open(&self.db_path())?;
        store.recover_interrupted_jobs()?;
        Ok(store)
    }

    /// Opens the library database without recovering jobs. The database can
    /// still be initialized or migrated if needed.
    pub fn open_store_read_only(&self) -> Result<Store, CoreError> {
        std::fs::create_dir_all(&self.root)?;
        Store::open(&self.db_path())
    }

    /// Opens the library for a write that is not a conversion. It never
    /// recovers running jobs, so importing or registering a voice cannot
    /// pause a conversion owned by another process.
    pub fn open_store_writable(&self) -> Result<Store, CoreError> {
        std::fs::create_dir_all(&self.root)?;
        Store::open(&self.db_path())
    }

    pub fn ensure_library(&self) -> Result<(), CoreError> {
        std::fs::create_dir_all(self.library_dir())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_core::{now_rfc3339, Book, Id, Job, JobStatus};

    fn sample_book() -> Book {
        let now = now_rfc3339();
        Book {
            id: Id::new(),
            title: "Book".to_owned(),
            author: None,
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("/tmp/book.epub"),
            source_hash: "hash".to_owned(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    #[test]
    fn read_only_open_does_not_pause_a_running_job() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let book = sample_book();
        let mut store = workspace.open_store().unwrap();
        store.insert_book(&book, &[], "es").unwrap();
        let now = now_rfc3339();
        let mut job = Job {
            id: Id::new(),
            book_id: book.id.clone(),
            voice_id: "voice".to_owned(),
            speed: 1.0,
            status: JobStatus::Queued,
            progress: 0.0,
            output_dir: directory.path().join("out"),
            error: None,
            created_at: now.clone(),
            updated_at: now,
        };
        store.insert_job(&job).unwrap();
        job.status = JobStatus::Running;
        store.update_job(&job).unwrap();
        drop(store);

        let read_only = workspace.open_store_read_only().unwrap();
        assert_eq!(
            read_only.get_job(&job.id).unwrap().unwrap().status,
            JobStatus::Running
        );
        drop(read_only);

        let recovering = workspace.open_store().unwrap();
        assert_eq!(
            recovering.get_job(&job.id).unwrap().unwrap().status,
            JobStatus::Paused
        );
    }
}
