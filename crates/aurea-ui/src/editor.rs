//! Chapter and sentence text editor.
//!
//! The editor keeps the imported source untouched: sentence and title
//! overrides are persisted by `aurea-store`, and the conversion pipeline
//! invalidates only chapters whose effective text changed. It also hosts
//! multi-voice casting, chapter restructuring, the diff view and the
//! pronunciation dictionary.

use std::collections::HashMap;

use aurea_core::{Book, CoreError, Id, Pronunciation};
use aurea_pipeline::{Language, Workspace};
use eframe::egui;

use crate::i18n::{t, tf};
use crate::theme;

struct ChapterRow {
    id: Id,
    index: u32,
    title: String,
    edited: bool,
    voice: Option<String>,
}

struct SentenceDraft {
    id: Id,
    text: String,
    edited: bool,
    original: Option<String>,
    voice: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorPane {
    Text,
    Diff,
    Pronounce,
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
    title_original: Option<String>,
    drafts: Vec<SentenceDraft>,
    voices: Vec<String>,
    dialogue_voice: Option<String>,
    pronunciations: Vec<Pronunciation>,
    pronounce_pattern: String,
    pronounce_replacement: String,
    pane: Option<EditorPane>,
    status: String,
    lang: Language,
}

impl ChapterEditor {
    pub fn set_language(&mut self, lang: Language) {
        self.lang = lang;
    }

    /// Book currently loaded in the editor.
    pub fn book_id(&self) -> Option<&Id> {
        self.book_id.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn set_pane_for_test(&mut self, pane: u8) {
        self.pane = Some(match pane {
            1 => EditorPane::Diff,
            2 => EditorPane::Pronounce,
            _ => EditorPane::Text,
        });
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
        self.voices = aurea_tts::list_voices(&workspace.voices_dir())?
            .into_iter()
            .map(|voice| voice.id)
            .collect();
        self.dialogue_voice = store.dialogue_voice(&book.id)?;
        self.pronunciations = store.pronunciations(&book.id)?;
        let chapters = store.chapters(&book.id)?;
        self.chapters = chapters
            .iter()
            .map(|chapter| ChapterRow {
                id: chapter.id.clone(),
                index: chapter.index,
                title: chapter.title.clone(),
                edited: store.chapter_is_edited(&chapter.id).unwrap_or(false),
                voice: store.chapter_voice(&chapter.id).unwrap_or(None),
            })
            .collect();
        if self.chapters.is_empty() {
            self.title.clear();
            self.title_original = None;
            self.drafts.clear();
            return Ok(());
        }
        self.selected = self.selected.min(self.chapters.len() - 1);
        let chapter = &self.chapters[self.selected];
        let changes = store.chapter_changes(&chapter.id)?;
        let original_map: HashMap<Id, String> = changes
            .sentences
            .into_iter()
            .map(|change| (change.sentence_id, change.original))
            .collect();
        let overrides: HashMap<Id, String> = store
            .sentence_voice_overrides(&chapter.id)?
            .into_iter()
            .collect();
        let sentences = store.sentences(&chapter.id)?;
        self.title = chapter.title.clone();
        self.title_original = changes.title_original;
        self.drafts = sentences
            .into_iter()
            .map(|sentence| SentenceDraft {
                edited: original_map.contains_key(&sentence.id),
                original: original_map.get(&sentence.id).cloned(),
                voice: overrides.get(&sentence.id).cloned(),
                id: sentence.id,
                text: sentence.text,
            })
            .collect();
        Ok(())
    }

    fn save(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        let lang = self.lang;
        if self.chapters.is_empty() {
            return Ok(());
        }
        if self.title.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                t!(lang, "a chapter title cannot be empty").to_owned(),
            ));
        }
        if self.drafts.iter().any(|draft| draft.text.trim().is_empty()) {
            return Err(CoreError::InvalidInput(
                t!(lang, "a sentence cannot be empty").to_owned(),
            ));
        }
        let chapter_id = self.chapters[self.selected].id.clone();
        let chapter_voice = self.chapters[self.selected].voice.clone();
        let mut store = workspace.open_store_writable()?;
        store.update_chapter_title(&chapter_id, &self.title)?;
        for draft in &self.drafts {
            store.update_sentence_text(&draft.id, &draft.text)?;
            store.set_sentence_voice(&draft.id, draft.voice.as_deref())?;
        }
        store.set_chapter_voice(&chapter_id, chapter_voice.as_deref())?;
        store.set_dialogue_voice(&book.id, self.dialogue_voice.as_deref())?;
        drop(store);
        self.reload(workspace, book)?;
        self.status = t!(lang, "Saved. Re-render to update the audio.").to_owned();
        Ok(())
    }

    fn restore(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        let lang = self.lang;
        if self.chapters.is_empty() {
            return Ok(());
        }
        let chapter_id = self.chapters[self.selected].id.clone();
        let mut store = workspace.open_store_writable()?;
        store.restore_chapter_text(&chapter_id)?;
        drop(store);
        self.reload(workspace, book)?;
        self.status = t!(lang, "Restored from the imported source.").to_owned();
        Ok(())
    }

    fn move_chapter(
        &mut self,
        workspace: &Workspace,
        book: &Book,
        direction: i32,
    ) -> Result<(), CoreError> {
        self.save(workspace, book)?;
        if self.chapters.is_empty() {
            return Ok(());
        }
        let lang = self.lang;
        let target = self.selected as i32 + direction;
        if target < 0 || target >= self.chapters.len() as i32 {
            return Err(CoreError::InvalidInput(
                t!(lang, "the chapter cannot move further in that direction").to_owned(),
            ));
        }
        let target = target as usize;
        let mut store = workspace.open_store_writable()?;
        let mut order: Vec<Id> = store
            .chapters(&book.id)?
            .into_iter()
            .map(|c| c.id)
            .collect();
        order.swap(self.selected, target);
        store.reorder_chapters(&book.id, &order)?;
        drop(store);
        self.selected = target;
        self.reload(workspace, book)?;
        self.status = t!(lang, "Chapter moved.").to_owned();
        Ok(())
    }

    fn merge_next(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        let lang = self.lang;
        self.save(workspace, book)?;
        if self.chapters.is_empty() {
            return Ok(());
        }
        let chapter_id = self.chapters[self.selected].id.clone();
        let mut store = workspace.open_store_writable()?;
        store.merge_with_next(&chapter_id)?;
        drop(store);
        self.reload(workspace, book)?;
        self.selected = self.selected.min(self.chapters.len().saturating_sub(1));
        self.status = t!(lang, "Merged with the next chapter.").to_owned();
        Ok(())
    }

    fn split_at(
        &mut self,
        workspace: &Workspace,
        book: &Book,
        sentence_position: usize,
    ) -> Result<(), CoreError> {
        let lang = self.lang;
        self.save(workspace, book)?;
        if self.chapters.is_empty() {
            return Ok(());
        }
        let chapter_id = self.chapters[self.selected].id.clone();
        let title = tf!(lang, "{} (cont.)", self.title.trim());
        let mut store = workspace.open_store_writable()?;
        store.split_chapter(&chapter_id, sentence_position as u32, &title)?;
        drop(store);
        self.reload(workspace, book)?;
        self.status = t!(lang, "Chapter split.").to_owned();
        Ok(())
    }

    fn add_pronunciation(&mut self, workspace: &Workspace, book: &Book) -> Result<(), CoreError> {
        let lang = self.lang;
        let mut store = workspace.open_store_writable()?;
        let entry = store.set_pronunciation(
            &book.id,
            &self.pronounce_pattern,
            &self.pronounce_replacement,
        )?;
        drop(store);
        self.pronounce_pattern.clear();
        self.pronounce_replacement.clear();
        self.reload(workspace, book)?;
        self.status = tf!(
            lang,
            "Saved pronunciation: {} -> {}",
            entry.pattern,
            entry.replacement
        );
        Ok(())
    }

    fn remove_pronunciation(
        &mut self,
        workspace: &Workspace,
        book: &Book,
        pattern: &str,
    ) -> Result<(), CoreError> {
        let lang = self.lang;
        let mut store = workspace.open_store_writable()?;
        store.remove_pronunciation(&book.id, pattern)?;
        drop(store);
        self.reload(workspace, book)?;
        self.status = tf!(lang, "Removed pronunciation: {}", pattern);
        Ok(())
    }

    /// Renders the editor content; the caller owns the window.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        workspace: &Workspace,
        book: &Book,
        lang: Language,
    ) -> Option<EditorEvent> {
        self.lang = lang;
        if self.book_id.as_ref() != Some(&book.id) {
            self.open(workspace, book);
        }
        if self.chapters.is_empty() {
            ui.label(theme::body(self.status.clone()));
            return None;
        }

        let p = theme::current(ui);
        let pane = self.pane.unwrap_or(EditorPane::Text);
        let chapters = self
            .chapters
            .iter()
            .map(|row| (row.index, row.title.clone(), row.edited))
            .collect::<Vec<_>>();
        let voices = self.voices.clone();
        let mut selected = self.selected;
        let mut save = false;
        let mut restore = false;
        let mut reconvert = false;
        let mut event: Option<EditorEvent> = None;
        let body_height = ui.available_height().max(220.0);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(196.0, body_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    egui::Frame::new()
                        .fill(p.surface_low)
                        .stroke(egui::Stroke::new(1.0, p.outline))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(174.0);
                            ui.set_min_height((body_height - 22.0).max(140.0));
                            ui.horizontal(|ui| {
                                ui.label(theme::display(t!(lang, "Folios"), 18.0).color(p.ink));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            theme::mono(format!("{:02}", chapters.len()))
                                                .color(p.muted)
                                                .size(12.0),
                                        );
                                    },
                                );
                            });
                            theme::hairline(ui);
                            egui::ScrollArea::vertical()
                                .id_salt("chapter-editor-list")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (index, (number, title, edited)) in
                                        chapters.iter().enumerate()
                                    {
                                        let is_selected = selected == index;
                                        let marker = if *edited { " •" } else { "" };
                                        let label = format!(
                                            "{:02}  {}{}",
                                            number + 1,
                                            title,
                                            marker
                                        );
                                        let response = ui
                                            .selectable_label(
                                                is_selected,
                                                theme::body(label).size(13.0).color(
                                                    if is_selected {
                                                        p.on_primary
                                                    } else {
                                                        p.ink
                                                    },
                                                ),
                                            )
                                            .on_hover_text(title);
                                        if response.clicked() {
                                            selected = index;
                                        }
                                        ui.add_space(3.0);
                                    }
                                });
                        });
                },
            );
            ui.add_space(12.0);
            ui.vertical(|ui| {
                let mut move_up = false;
                let mut move_down = false;
                let mut merge = false;
                let mut split_at: Option<usize> = None;
                let mut add_pronunciation = false;
                let mut remove_pronunciation: Option<String> = None;
                let mut switch_pane: Option<EditorPane> = None;

                ui.horizontal(|ui| {
                    ui.label(
                        theme::display(
                            tf!(
                                lang,
                                "Chapter {}",
                                format!("{:02}", chapters[selected].0 + 1)
                            ),
                            26.0,
                        )
                            .color(p.ink),
                    );
                    if chapters[selected].2 {
                        ui.label(theme::mono(t!(lang, "Edited")).color(p.accent_ink).size(12.0));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(theme::primary_button(p, t!(lang, "Save & re-render")))
                            .on_hover_text(t!(lang, "Save and synthesize the changed chapters again"))
                            .clicked()
                        {
                            save = true;
                            reconvert = true;
                        }
                        if ui.add(theme::ghost_button(p, t!(lang, "Save"))).clicked() {
                            save = true;
                        }
                        if ui
                            .add_enabled(
                                chapters[selected].2,
                                theme::ghost_button(p, t!(lang, "Restore chapter")),
                            )
                            .on_hover_text(t!(lang, "Restore this chapter from the imported source"))
                            .clicked()
                        {
                            restore = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add_enabled(selected > 0, theme::quiet_button(p, t!(lang, "Up")))
                        .clicked()
                    {
                        move_up = true;
                    }
                    if ui
                        .add_enabled(
                            selected + 1 < chapters.len(),
                            theme::quiet_button(p, t!(lang, "Down")),
                        )
                        .clicked()
                    {
                        move_down = true;
                    }
                    if ui
                        .add_enabled(
                            selected + 1 < chapters.len(),
                            theme::quiet_button(p, t!(lang, "Merge next")),
                        )
                        .clicked()
                    {
                        merge = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(theme::section_tab(
                                p,
                                pane == EditorPane::Pronounce,
                                tf!(lang, "Pronunciation ({})", self.pronunciations.len()),
                            ))
                            .clicked()
                        {
                            switch_pane = Some(EditorPane::Pronounce);
                        }
                        if ui
                            .add(theme::section_tab(
                                p,
                                pane == EditorPane::Diff,
                                t!(lang, "Changes"),
                            ))
                            .clicked()
                        {
                            switch_pane = Some(EditorPane::Diff);
                        }
                        if ui
                            .add(theme::section_tab(p, pane == EditorPane::Text, t!(lang, "Text")))
                            .clicked()
                        {
                            switch_pane = Some(EditorPane::Text);
                        }
                    });
                });
                theme::rule(ui);

                match pane {
                    EditorPane::Text => {
                        egui::Frame::new()
                            .fill(p.paper)
                            .stroke(egui::Stroke::new(1.0, p.outline))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                let title_label =
                                    ui.label(theme::mono(t!(lang, "Chapter title")).color(p.muted).size(12.0));
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.title)
                                        .hint_text(t!(lang, "Chapter title"))
                                        .desired_width(f32::INFINITY),
                                )
                                .labelled_by(title_label.id);
                                ui.add_space(4.0);
                                theme::inset_frame(ui).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(284.0, 32.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                let chapter_label = ui.label(
                                                    theme::mono(t!(lang, "Chapter voice"))
                                                        .color(p.muted)
                                                        .size(12.0),
                                                );
                                                let chapter_combo = voice_combo(
                                                    ui,
                                                    lang,
                                                    "chapter-voice",
                                                    &mut self.chapters[selected].voice,
                                                    &voices,
                                                );
                                                chapter_combo.labelled_by(chapter_label.id);
                                            },
                                        );
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(284.0, 32.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                let dialogue_label = ui.label(
                                                    theme::mono(t!(lang, "Dialogue voice"))
                                                        .color(p.muted)
                                                        .size(12.0),
                                                );
                                                let dialogue_combo = voice_combo(
                                                    ui,
                                                    lang,
                                                    "dialogue-voice",
                                                    &mut self.dialogue_voice,
                                                    &voices,
                                                );
                                                dialogue_combo.labelled_by(dialogue_label.id);
                                            },
                                        );
                                    });
                                });
                                ui.add_space(6.0);
                                theme::hairline(ui);
                                egui::ScrollArea::vertical()
                                    .id_salt("chapter-editor-sentences")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for (position, draft) in
                                            self.drafts.iter_mut().enumerate()
                                        {
                                            let mut number_id = None;
                                            ui.horizontal(|ui| {
                                                let number_label = ui.label(
                                                    theme::mono(format!("{:02}", position + 1))
                                                        .color(p.primary)
                                                        .size(12.0),
                                                );
                                                number_id = Some(number_label.id);
                                                let _ = number_label.id;
                                                let (marker_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(8.0, 8.0),
                                                    egui::Sense::hover(),
                                                );
                                                if draft.edited {
                                                    ui.painter().rect_filled(
                                                        egui::Rect::from_center_size(
                                                            marker_rect.center(),
                                                            egui::vec2(7.0, 7.0),
                                                        ),
                                                        0.0,
                                                        p.accent,
                                                    );
                                                    ui.label(
                                                        theme::mono(t!(lang, "Edited"))
                                                            .color(p.accent_ink)
                                                            .size(12.0),
                                                    );
                                                } else {
                                                    ui.add_space(38.0);
                                                }
                                                let mut sentence_combo = voice_combo(
                                                    ui,
                                                    lang,
                                                    ("sentence-voice", position),
                                                    &mut draft.voice,
                                                    &voices,
                                                );
                                                if let Some(id) = number_id {
                                                    sentence_combo = sentence_combo.labelled_by(id);
                                                }
                                                let _ = sentence_combo.on_hover_text(tf!(
                                                    lang,
                                                    "Voice for sentence {}",
                                                    position + 1
                                                ));
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if position > 0
                                                            && ui
                                                                .add(theme::quiet_button(
                                                                    p,
                                                                    t!(lang, "Split here"),
                                                                ))
                                                                .on_hover_text(
                                                                    t!(lang, "Start a new chapter at this sentence"),
                                                                )
                                                                .clicked()
                                                        {
                                                            split_at = Some(position);
                                                        }
                                                    },
                                                );
                                            });
                                            if let Some(original) = &draft.original {
                                                if original != &draft.text {
                                                    ui.add_space(1.0);
                                                    ui.label(
                                                        theme::mono(tf!(lang, "Was: {}", original))
                                                            .color(p.muted)
                                                            .size(12.0)
                                                            .strikethrough(),
                                                    );
                                                    ui.add_space(1.0);
                                                }
                                            }
                                            let mut edit = ui.add(
                                                egui::TextEdit::multiline(&mut draft.text)
                                                    .desired_rows(2)
                                                    .desired_width(f32::INFINITY),
                                            );
                                            if let Some(id) = number_id {
                                                edit = edit.labelled_by(id);
                                            }
                                            let _ = edit;
                                            ui.add_space(5.0);
                                            theme::hairline(ui);
                                        }
                                    });
                            });
                    }
                    EditorPane::Diff => {
                        egui::Frame::new()
                            .fill(p.paper)
                            .stroke(egui::Stroke::new(1.0, p.outline))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                egui::ScrollArea::vertical()
                                    .id_salt("chapter-editor-diff")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let mut any = false;
                                        if let Some(original) = &self.title_original {
                                            if original != &self.title {
                                                any = true;
                                                ui.label(
                                                    theme::mono(t!(lang, "Title"))
                                                        .color(p.muted)
                                                        .size(12.0),
                                                );
                                                ui.label(
                                                    theme::body(original.clone())
                                                        .color(p.accent_ink)
                                                        .size(13.0)
                                                        .strikethrough(),
                                                );
                                                ui.label(
                                                    theme::body(self.title.clone())
                                                        .color(p.ink),
                                                );
                                                theme::hairline(ui);
                                                ui.add_space(6.0);
                                            }
                                        }
                                        for (position, draft) in self.drafts.iter().enumerate() {
                                            if let Some(original) = &draft.original {
                                                if original == &draft.text {
                                                    continue;
                                                }
                                                any = true;
                                                ui.label(
                                                    theme::mono(tf!(
                                                        lang,
                                                        "Sentence {}",
                                                        format!("{:02}", position + 1)
                                                    ))
                                                    .color(p.muted)
                                                    .size(12.0),
                                                );
                                                ui.label(
                                                    theme::body(original.clone())
                                                        .color(p.accent_ink)
                                                        .size(13.0)
                                                        .strikethrough(),
                                                );
                                                ui.label(
                                                    theme::body(draft.text.clone()).color(p.ink),
                                                );
                                                theme::hairline(ui);
                                                ui.add_space(6.0);
                                            }
                                        }
                                        if !any {
                                            ui.label(
                                                theme::body(
                                                    t!(lang, "No saved changes from the imported source."),
                                                )
                                                .color(p.muted),
                                            );
                                        }
                                    });
                            });
                    }
                    EditorPane::Pronounce => {
                        egui::Frame::new()
                            .fill(p.paper)
                            .stroke(egui::Stroke::new(1.0, p.outline))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    theme::body(
                                        t!(lang, "Rewrite words only for synthesis. Visible text and marks stay unchanged."),
                                    )
                                    .color(p.muted)
                                    .size(13.0),
                                );
                                ui.add_space(6.0);
                                theme::inset_frame(ui).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let pattern_label = ui.label(
                                            theme::mono(t!(lang, "Written"))
                                                .color(p.muted)
                                                .size(12.0),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut self.pronounce_pattern,
                                            )
                                            .hint_text("Worcester")
                                            .desired_width(190.0),
                                        )
                                        .labelled_by(pattern_label.id);
                                        let spoken_label = ui.label(
                                            theme::mono(t!(lang, "Spoken"))
                                                .color(p.muted)
                                                .size(12.0),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                &mut self.pronounce_replacement,
                                            )
                                            .hint_text("Wúster")
                                            .desired_width(190.0),
                                        )
                                        .labelled_by(spoken_label.id);
                                        if ui
                                            .add_enabled(
                                                !self.pronounce_pattern.trim().is_empty()
                                                    && !self
                                                        .pronounce_replacement
                                                        .trim()
                                                        .is_empty(),
                                                theme::primary_button(p, t!(lang, "Add")),
                                            )
                                            .clicked()
                                        {
                                            add_pronunciation = true;
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                                theme::hairline(ui);
                                egui::ScrollArea::vertical()
                                    .id_salt("chapter-editor-pronunciations")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if self.pronunciations.is_empty() {
                                            ui.label(
                                                theme::body(
                                                    t!(lang, "No pronunciation entries for this book."),
                                                )
                                                .color(p.muted),
                                            );
                                        }
                                        for entry in &self.pronunciations {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    theme::display(
                                                        entry.pattern.clone(),
                                                        16.0,
                                                    )
                                                    .color(p.ink),
                                                );
                                                ui.label(
                                                    theme::mono("→").color(p.accent_ink),
                                                );
                                                ui.label(
                                                    theme::body(
                                                        entry.replacement.clone(),
                                                    )
                                                    .color(p.ink),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if ui
                                                            .add(theme::quiet_button(
                                                                p, t!(lang, "Remove"),
                                                            ))
                                                            .clicked()
                                                        {
                                                            remove_pronunciation =
                                                                Some(entry.pattern.clone());
                                                        }
                                                    },
                                                );
                                            });
                                            theme::hairline(ui);
                                        }
                                    });
                            });
                    }
                }

                if selected != self.selected {
                    self.selected = selected;
                    self.drafts.clear();
                    if let Err(error) = self.reload(workspace, book) {
                        self.status = error.to_string();
                    }
                }
                if let Some(next) = switch_pane {
                    self.pane = Some(next);
                }
                if restore {
                    if let Err(error) = self.restore(workspace, book) {
                        self.status = error.to_string();
                    }
                }
                if add_pronunciation {
                    if let Err(error) = self.add_pronunciation(workspace, book) {
                        self.status = error.to_string();
                    }
                }
                if let Some(pattern) = remove_pronunciation {
                    if let Err(error) = self.remove_pronunciation(workspace, book, &pattern) {
                        self.status = error.to_string();
                    }
                }
                if move_up {
                    if let Err(error) = self.move_chapter(workspace, book, -1) {
                        self.status = error.to_string();
                    }
                }
                if move_down {
                    if let Err(error) = self.move_chapter(workspace, book, 1) {
                        self.status = error.to_string();
                    }
                }
                if merge {
                    if let Err(error) = self.merge_next(workspace, book) {
                        self.status = error.to_string();
                    }
                }
                if let Some(position) = split_at {
                    if let Err(error) = self.split_at(workspace, book, position) {
                        self.status = error.to_string();
                    }
                }
                if save {
                    match self.save(workspace, book) {
                        Ok(()) => {
                            event = Some(if reconvert {
                                EditorEvent::Reconvert
                            } else {
                                EditorEvent::Saved
                            });
                        }
                        Err(error) => self.status = error.to_string(),
                    }
                }
                if event.is_none() && !self.status.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        theme::mono(self.status.clone())
                            .color(p.muted)
                            .size(12.0),
                    );
                }
            });
        });
        event
    }
}

fn voice_combo(
    ui: &mut egui::Ui,
    lang: Language,
    id: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut Option<String>,
    voices: &[String],
) -> egui::Response {
    let label = selected
        .as_deref()
        .unwrap_or(t!(lang, "Default voice"))
        .to_owned();
    let combo = egui::ComboBox::from_id_salt(id)
        .width(178.0)
        .selected_text(theme::mono(label).color(theme::current(ui).ink))
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, None, t!(lang, "Default voice"));
            for voice in voices {
                ui.selectable_value(selected, Some(voice.clone()), voice);
            }
        });
    combo.response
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

    fn seed(workspace: &Workspace, book: &Book, chapters: &[ImportedChapter]) {
        let mut store = workspace.open_store().unwrap();
        store.insert_book(book, chapters, "es").unwrap();
    }

    #[test]
    fn saves_and_restores_chapter_overrides() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let book = sample_book();
        seed(
            &workspace,
            &book,
            &[ImportedChapter {
                title: "Uno".to_owned(),
                paragraphs: vec!["El sol salió. Luego se fue.".to_owned()],
            }],
        );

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
        assert_eq!(editor.title_original.as_deref(), Some("Uno"));
        assert_eq!(editor.drafts[0].original.as_deref(), Some("El sol salió."));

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

    #[test]
    fn saves_casting_overrides() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let book = sample_book();
        seed(
            &workspace,
            &book,
            &[ImportedChapter {
                title: "Uno".to_owned(),
                paragraphs: vec!["El sol salió. Luego se fue.".to_owned()],
            }],
        );
        let mut editor = ChapterEditor::default();
        editor.open(&workspace, &book);
        editor.chapters[0].voice = Some("es_ES-sharvard-medium".to_owned());
        editor.dialogue_voice = Some("es_MX-carlfm-x_low".to_owned());
        editor.drafts[1].voice = Some("en_US-amy-low".to_owned());
        editor.save(&workspace, &book).unwrap();

        let store = workspace.open_store_read_only().unwrap();
        let chapter = store.chapters(&book.id).unwrap().remove(0);
        assert_eq!(
            store.chapter_voice(&chapter.id).unwrap().as_deref(),
            Some("es_ES-sharvard-medium")
        );
        assert_eq!(
            store
                .sentence_voice(&editor.drafts[1].id)
                .unwrap()
                .as_deref(),
            Some("en_US-amy-low")
        );
        assert_eq!(
            store.dialogue_voice(&book.id).unwrap().as_deref(),
            Some("es_MX-carlfm-x_low")
        );
    }

    #[test]
    fn reorders_merges_and_splits_chapters_from_the_editor() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let book = sample_book();
        seed(
            &workspace,
            &book,
            &[
                ImportedChapter {
                    title: "Uno".to_owned(),
                    paragraphs: vec!["El sol salió. Luego se fue.".to_owned()],
                },
                ImportedChapter {
                    title: "Dos".to_owned(),
                    paragraphs: vec!["Tercera frase.".to_owned()],
                },
            ],
        );
        let mut editor = ChapterEditor::default();
        editor.open(&workspace, &book);
        editor.move_chapter(&workspace, &book, 1).unwrap();
        assert_eq!(editor.chapters[0].title, "Dos");
        assert_eq!(editor.selected, 1);
        editor.move_chapter(&workspace, &book, -1).unwrap();
        assert_eq!(editor.chapters[0].title, "Uno");

        editor.merge_next(&workspace, &book).unwrap();
        assert_eq!(editor.chapters.len(), 1);
        assert_eq!(editor.drafts.len(), 3);

        editor.split_at(&workspace, &book, 2).unwrap();
        assert_eq!(editor.chapters.len(), 2);
        assert_eq!(editor.drafts.len(), 2);
        let store = workspace.open_store_read_only().unwrap();
        let chapters = store.chapters(&book.id).unwrap();
        assert_eq!(chapters[1].title, "Uno (cont.)");
        assert_eq!(store.sentences(&chapters[1].id).unwrap().len(), 1);
    }

    #[test]
    fn edits_and_removes_pronunciations() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let book = sample_book();
        seed(
            &workspace,
            &book,
            &[ImportedChapter {
                title: "Uno".to_owned(),
                paragraphs: vec!["El sol salió.".to_owned()],
            }],
        );
        let mut editor = ChapterEditor::default();
        editor.open(&workspace, &book);
        editor.pronounce_pattern = "sol".to_owned();
        editor.pronounce_replacement = "sól".to_owned();
        editor.add_pronunciation(&workspace, &book).unwrap();
        assert_eq!(editor.pronunciations.len(), 1);
        assert!(editor.pronounce_pattern.is_empty());
        editor
            .remove_pronunciation(&workspace, &book, "sol")
            .unwrap();
        assert!(editor.pronunciations.is_empty());
    }
}
