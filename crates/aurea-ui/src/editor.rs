//! Chapter and sentence text editor.
//!
//! The editor keeps the imported source untouched: sentence and title
//! overrides are persisted by `aurea-store`, and the conversion pipeline
//! invalidates only chapters whose effective text changed.

use aurea_core::{Book, CoreError, Id};
use aurea_pipeline::Workspace;
use eframe::egui;

use crate::theme;

struct ChapterRow {
    id: Id,
    index: u32,
    title: String,
    edited: bool,
}

struct SentenceDraft {
    id: Id,
    text: String,
    edited: bool,
}

/// Result of an editor interaction that the shell must handle.
pub enum EditorEvent {
    Saved,
    Reconvert,
}

/// Persistent editor state for one book.
#[derive(Default)]
pub struct ChapterEditor {
    pub open: bool,
    book_id: Option<Id>,
    chapters: Vec<ChapterRow>,
    selected: usize,
    title: String,
    drafts: Vec<SentenceDraft>,
    status: String,
}

impl ChapterEditor {
    /// Book currently loaded in the editor.
    pub fn book_id(&self) -> Option<&Id> {
        self.book_id.as_ref()
    }

    /// Loads the book and opens the editor on its first chapter.
    pub fn open(&mut self, workspace: &Workspace, book: &Book) {
        self.open = true;
        self.book_id = Some(book.id.clone());
        self.selected = 0;
        self.status.clear();
        if let Err(error) = self.reload(workspace, book) {
            self.status = error.to_string();
        }
    }

    fn reload(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        let store = workspace.open_store_read_only()?;
        let chapters = store.chapters(&book.id)?;
        self.chapters = chapters
            .iter()
            .map(|chapter| ChapterRow {
                id: chapter.id.clone(),
                index: chapter.index,
                title: chapter.title.clone(),
                edited: store.chapter_is_edited(&chapter.id).unwrap_or(false),
            })
            .collect();
        if self.chapters.is_empty() {
            self.title.clear();
            self.drafts.clear();
            return Ok(());
        }
        self.selected = self.selected.min(self.chapters.len() - 1);
        let chapter = &self.chapters[self.selected];
        let sentences = store.sentences(&chapter.id)?;
        self.title = chapter.title.clone();
        self.drafts = sentences
            .into_iter()
            .map(|sentence| SentenceDraft {
                edited: store.sentence_is_edited(&sentence.id).unwrap_or(false),
                id: sentence.id,
                text: sentence.text,
            })
            .collect();
        Ok(())
    }

    fn save(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        if self.chapters.is_empty() {
            return Ok(());
        }
        if self.title.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "a chapter title cannot be empty".to_owned(),
            ));
        }
        if self.drafts.iter().any(|draft| draft.text.trim().is_empty()) {
            return Err(CoreError::InvalidInput(
                "a sentence cannot be empty".to_owned(),
            ));
        }
        let chapter_id = self.chapters[self.selected].id.clone();
        let mut store = workspace.open_store_writable()?;
        store.update_chapter_title(&chapter_id, &self.title)?;
        for draft in &self.drafts {
            store.update_sentence_text(&draft.id, &draft.text)?;
        }
        drop(store);
        self.reload(workspace, book)?;
        self.status = "Saved. Re-render to update the audio.".to_owned();
        Ok(())
    }

    fn restore(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        if self.chapters.is_empty() {
            return Ok(());
        }
        let chapter_id = self.chapters[self.selected].id.clone();
        let mut store = workspace.open_store_writable()?;
        store.restore_chapter_text(&chapter_id)?;
        drop(store);
        self.reload(workspace, book)?;
        self.status = "Restored from the imported source.".to_owned();
        Ok(())
    }

    /// Renders the editor content; the caller owns the window.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        workspace: &Workspace,
        book: &Book,
    ) -> Option<EditorEvent> {
        if self.book_id.as_ref() != Some(&book.id) {
            self.open(workspace, book);
        }
        if self.chapters.is_empty() {
            ui.label(theme::body(self.status.clone()));
            return None;
        }

        let p = theme::current(ui);
        let chapters = self
            .chapters
            .iter()
            .map(|row| (row.index, row.title.clone(), row.edited))
            .collect::<Vec<_>>();
        let mut selected = self.selected;
        let mut save = false;
        let mut restore = false;
        let mut reconvert = false;

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(220.0, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.label(theme::stamp("CHAPTERS"));
                    egui::ScrollArea::vertical()
                        .id_salt("chapter-editor-list")
                        .max_height(ui.available_height() - 8.0)
                        .show(ui, |ui| {
                            for (index, (number, title, edited)) in chapters.iter().enumerate() {
                                let label = format!(
                                    "{:02}  {}{}",
                                    number + 1,
                                    title,
                                    if *edited { "  *" } else { "" }
                                );
                                if ui
                                    .selectable_label(selected == index, theme::body(label))
                                    .clicked()
                                {
                                    selected = index;
                                }
                            }
                        });
                },
            );
            ui.separator();
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::stamp(format!(
                        "CHAPTER {:02}",
                        chapters[selected].0 + 1
                    )));
                    if ui.add(theme::primary_button(p, "Save")).clicked() {
                        save = true;
                    }
                    if ui
                        .add(theme::accent_button(p, "Save & re-render"))
                        .clicked()
                    {
                        save = true;
                        reconvert = true;
                    }
                    if ui.add(theme::ghost_button(p, "Restore chapter")).clicked() {
                        restore = true;
                    }
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.title)
                        .hint_text("Chapter title")
                        .desired_width(f32::INFINITY),
                );
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("chapter-editor-sentences")
                    .max_height(ui.available_height() - 8.0)
                    .show(ui, |ui| {
                        for (position, draft) in self.drafts.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(theme::mono(format!("{:04}", position + 1)));
                                if draft.edited {
                                    ui.label(theme::stamp("EDITED").color(p.terracotta));
                                }
                            });
                            ui.add(
                                egui::TextEdit::multiline(&mut draft.text)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            );
                            ui.add_space(6.0);
                        }
                    });
            });
        });

        if selected != self.selected {
            self.selected = selected;
            self.drafts.clear();
            if let Err(error) = self.reload(workspace, book) {
                self.status = error.to_string();
            }
        }
        if restore {
            if let Err(error) = self.restore(workspace, book) {
                self.status = error.to_string();
            }
        }
        if save {
            if let Err(error) = self.save(workspace, book) {
                self.status = error.to_string();
                return None;
            }
            if reconvert {
                return Some(EditorEvent::Reconvert);
            }
            return Some(EditorEvent::Saved);
        }
        if !self.status.is_empty() {
            ui.separator();
            ui.label(egui::RichText::new(&self.status).small().color(p.muted));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_core::{Book, ImportedChapter};
    use std::path::PathBuf;

    fn sample_book() -> Book {
        Book {
            id: Id::from("book-editor"),
            title: "Libro".to_owned(),
            author: Some("Autora".to_owned()),
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("/library/source.epub"),
            source_hash: "hash-editor".to_owned(),
            created_at: "2026-12-12T00:00:00Z".to_owned(),
            updated_at: "2026-12-12T00:00:00Z".to_owned(),
        }
    }

    #[test]
    fn saves_and_restores_chapter_overrides() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let book = sample_book();
        {
            let mut store = workspace.open_store().unwrap();
            store
                .insert_book(
                    &book,
                    &[ImportedChapter {
                        title: "Uno".to_owned(),
                        paragraphs: vec!["El sol salió. Luego se fue.".to_owned()],
                    }],
                    "es",
                )
                .unwrap();
        }

        let mut editor = ChapterEditor::default();
        editor.open(&workspace, &book);
        assert_eq!(editor.chapters.len(), 1);
        assert_eq!(editor.drafts.len(), 2);

        editor.title = "Capítulo editado".to_owned();
        editor.drafts[0].text = "El sol se ocultó.".to_owned();
        editor.save(&workspace, &book).unwrap();

        {
            let store = workspace.open_store_read_only().unwrap();
            let chapter = store.chapters(&book.id).unwrap().remove(0);
            assert_eq!(chapter.title, "Capítulo editado");
            assert_eq!(
                store.sentences(&chapter.id).unwrap()[0].text,
                "El sol se ocultó."
            );
            assert!(store.chapter_is_edited(&chapter.id).unwrap());
            assert!(store.sentence_is_edited(&editor.drafts[0].id).unwrap());
        }

        editor.restore(&workspace, &book).unwrap();
        {
            let store = workspace.open_store_read_only().unwrap();
            let chapter = store.chapters(&book.id).unwrap().remove(0);
            assert_eq!(chapter.title, "Uno");
            assert_eq!(
                store.sentences(&chapter.id).unwrap()[0].text,
                "El sol salió."
            );
            assert!(!store.chapter_is_edited(&chapter.id).unwrap());
        }
    }
}
