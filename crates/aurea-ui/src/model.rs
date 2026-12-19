//! Library state for the desktop shell, independent of the GUI toolkit so it
//! can be unit-tested.

use std::path::Path;

use aurea_core::{Book, CoreError, Id, Job};
use aurea_pipeline::{
    import_book, import_folder, install_voice, list_voices, remove_job, remove_voice,
    FolderImportSummary, ImportSummary, Workspace,
};
use aurea_tts::VoiceInfo;

/// Everything the library screen renders.
#[derive(Debug)]
pub struct UiModel {
    pub workspace: Workspace,
    pub books: Vec<Book>,
    pub voices: Vec<VoiceInfo>,
    pub jobs: Vec<Job>,
    pub status: String,
}

impl UiModel {
    pub fn new(workspace: Workspace) -> Self {
        Self {
            workspace,
            books: Vec::new(),
            voices: Vec::new(),
            jobs: Vec::new(),
            status: String::new(),
        }
    }

    /// Reloads books, voices and jobs from disk.
    pub fn refresh(&mut self) -> Result<(), CoreError> {
        let store = self.workspace.open_store_read_only()?;
        self.books = store.list_books()?;
        self.jobs = store.list_jobs()?;
        self.voices = list_voices(&self.workspace)?;
        Ok(())
    }

    pub fn import(&mut self, path: &Path) -> Result<ImportSummary, CoreError> {
        let summary = import_book(&self.workspace, path)?;
        self.refresh()?;
        Ok(summary)
    }

    /// Imports every EPUB and PDF found under a folder and reloads the library.
    pub fn import_folder(&mut self, path: &Path) -> Result<FolderImportSummary, CoreError> {
        let summary = import_folder(&self.workspace, path)?;
        self.refresh()?;
        Ok(summary)
    }

    pub fn install_voice(&mut self, path: &Path) -> Result<VoiceInfo, CoreError> {
        let info = install_voice(&self.workspace, path)?;
        self.refresh()?;
        Ok(info)
    }

    pub fn remove_voice(&mut self, id: &str) -> Result<(), CoreError> {
        remove_voice(&self.workspace, id)?;
        self.refresh()?;
        Ok(())
    }

    pub fn remove_job(&mut self, id: &str) -> Result<(), CoreError> {
        remove_job(&self.workspace, id)?;
        self.refresh()?;
        Ok(())
    }

    /// Books sorted for display; the store already returns newest first.
    pub fn book(&self, index: usize) -> Option<&Book> {
        self.books.get(index)
    }

    pub fn voice_label(&self) -> String {
        match self.voices.first() {
            Some(voice) => voice.id.clone(),
            None => "no voice installed".to_owned(),
        }
    }

    pub fn find_job(&self, id: &Id) -> Option<&Job> {
        self.jobs.iter().find(|job| job.id == *id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_core::{Book, ImportedChapter};
    use aurea_store::Store;

    fn workspace() -> (tempfile::TempDir, Workspace) {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        std::fs::create_dir_all(workspace.voices_dir()).unwrap();
        let voice = workspace.voices_dir().join("es_ES-sharvard-medium");
        std::fs::create_dir_all(&voice).unwrap();
        std::fs::write(voice.join("voice.onnx"), b"onnx").unwrap();
        std::fs::write(
            voice.join("voice.onnx.json"),
            r#"{"audio":{"sample_rate":22050}}"#,
        )
        .unwrap();
        (directory, workspace)
    }

    #[test]
    fn loads_books_and_voices() {
        let (_directory, workspace) = workspace();
        let mut store = Store::open(&workspace.db_path()).unwrap();
        store
            .insert_book(
                &Book {
                    id: Id::from("book-1"),
                    title: "El libro".to_owned(),
                    author: Some("Ana".to_owned()),
                    language: Some("es".to_owned()),
                    cover_path: None,
                    source_path: "source.epub".into(),
                    source_hash: "hash".to_owned(),
                    created_at: "2026-12-11T10:00:00.000Z".to_owned(),
                    updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
                },
                &[ImportedChapter {
                    title: "Uno".to_owned(),
                    paragraphs: vec!["Primera frase.".to_owned()],
                }],
                "es",
            )
            .unwrap();
        let mut model = UiModel::new(workspace);
        model.refresh().unwrap();
        assert_eq!(model.books.len(), 1);
        assert_eq!(model.book(0).unwrap().title, "El libro");
        assert_eq!(model.book(1), None);
        assert_eq!(model.voices.len(), 1);
        assert_eq!(model.voice_label(), "es_ES-sharvard-medium");
        assert!(model.find_job(&Id::from("nope")).is_none());
    }

    #[test]
    fn removes_an_installed_voice_and_refreshes() {
        let (_directory, workspace) = workspace();
        let mut model = UiModel::new(workspace);
        model.refresh().unwrap();
        assert_eq!(model.voices.len(), 1);

        model.remove_voice("es_ES-sharvard-medium").unwrap();
        assert!(model.voices.is_empty());
        assert!(model.remove_voice("es_ES-sharvard-medium").is_err());
    }

    #[test]
    fn removes_a_finished_job_and_refreshes() {
        use aurea_core::{Job, JobStatus};
        let (_directory, workspace) = workspace();
        let mut store = Store::open(&workspace.db_path()).unwrap();
        store
            .insert_book(
                &Book {
                    id: Id::from("book-1"),
                    title: "El libro".to_owned(),
                    author: None,
                    language: Some("es".to_owned()),
                    cover_path: None,
                    source_path: "source.epub".into(),
                    source_hash: "hash".to_owned(),
                    created_at: "2026-12-11T10:00:00.000Z".to_owned(),
                    updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
                },
                &[ImportedChapter {
                    title: "Uno".to_owned(),
                    paragraphs: vec!["Primera frase.".to_owned()],
                }],
                "es",
            )
            .unwrap();
        store
            .insert_job(&Job {
                id: Id::from("job-1"),
                book_id: Id::from("book-1"),
                voice_id: "es_ES-sharvard-medium".to_owned(),
                speed: 1.0,
                status: JobStatus::Paused,
                progress: 0.3,
                output_dir: workspace.output_dir().join("book-1"),
                error: None,
                created_at: "2026-12-11T10:00:00.000Z".to_owned(),
                updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
            })
            .unwrap();
        drop(store);

        let mut model = UiModel::new(workspace);
        model.refresh().unwrap();
        assert_eq!(model.jobs.len(), 1);
        model.remove_job("job-1").unwrap();
        assert!(model.jobs.is_empty());
        assert_eq!(model.books.len(), 1);
        assert!(model.remove_job("job-1").is_err());
    }

    #[test]
    fn empty_workspace_is_an_empty_library() {
        let (_directory, workspace) = workspace();
        let mut model = UiModel::new(workspace);
        model.refresh().unwrap();
        assert!(model.books.is_empty());
        assert!(model.jobs.is_empty());
        assert_eq!(model.voices.len(), 1);
    }
}
