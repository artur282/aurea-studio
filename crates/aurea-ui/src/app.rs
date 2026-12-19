use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;
use eframe::egui::Stroke;

use aurea_core::{Book, CoreError};
use aurea_pipeline::update::{current_executable, UpdateInfo};
use aurea_pipeline::waveform::Waveform;
use aurea_pipeline::{ColorPalette, Language, Settings, Theme, UiStyle, Workspace};
use aurea_tts::VoiceInfo;

use aurea_voices::{CatalogEntry, VoiceCatalog};

use aurea_pipeline::audiobook::AudioFormat;

use crate::convert::{start, ConvertHandle};
use crate::cover;
use crate::dialogs;
use crate::downloads::{
    start_catalog, start_export, start_piper_install, start_update_check, start_update_install,
    start_voice_download, start_voice_preview, start_waveform, TaskHandle, TaskOutcome,
};
use crate::editor::{ChapterEditor, EditorEvent};
use crate::i18n::{t, tf};
use crate::model::UiModel;
use crate::theme;

const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon-256.rgba");

fn app_icon() -> egui::IconData {
    egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 256,
        height: 256,
    }
}

/// Opens the desktop window. Blocks until the window closes.
pub fn run(workspace: Workspace) -> Result<(), CoreError> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 660.0])
            .with_min_inner_size([780.0, 520.0])
            .with_title("Aurea Studio")
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Aurea Studio",
        options,
        Box::new(move |context| {
            theme::install_fonts(&context.egui_ctx, UiStyle::PressingRoom);
            Ok(Box::new(StudioApp::new(workspace)))
        }),
    )
    .map_err(|error| CoreError::Io(format!("cannot start the desktop UI: {error}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Library,
    Voices,
    Jobs,
    Settings,
}

enum Action {
    Refresh,
    EditText {
        book_id: String,
    },
    Import(PathBuf),
    ImportFolder(PathBuf),
    InstallVoice(PathBuf),
    AskRemoveVoice(String),
    CancelRemoveVoice,
    RemoveVoice(String),
    Convert {
        book_id: String,
        voice: Option<String>,
        speed: f32,
        output_dir: PathBuf,
        keep_temp: bool,
        force: bool,
    },
    Pause,
    CancelQueued(aurea_core::Id),
    ResumeJob(String),
    AskRemoveJob(String),
    CancelRemoveJob,
    RemoveJob(String),
    OpenOutput(PathBuf),
    LoadCatalog {
        refresh: bool,
    },
    DownloadVoice(CatalogEntry),
    PreviewVoice(CatalogEntry),
    CheckUpdate,
    InstallUpdate(UpdateInfo),
    InstallPiper,
    Export {
        book_id: String,
        destination: PathBuf,
        zip: bool,
        android: bool,
        format: Option<AudioFormat>,
    },
    Waveform {
        book_id: String,
        refresh: bool,
    },
    SaveSettings,
}

#[derive(Debug, Clone)]
struct QueuedConversion {
    book_id: aurea_core::Id,
    voice: Option<String>,
    speed: f32,
    output_dir: PathBuf,
    keep_temp: bool,
    force: bool,
    background: Option<PathBuf>,
    background_volume: f32,
}

struct StudioApp {
    model: UiModel,
    tab: Tab,
    selected: usize,
    voice_path: String,
    pending_voice_remove: Option<String>,
    voice_index: usize,
    speed: f32,
    convert: Option<ConvertHandle>,
    convert_book: Option<aurea_core::Id>,
    conversion_reported: bool,
    queued: VecDeque<QueuedConversion>,
    pending_job_remove: Option<String>,
    catalog: Option<VoiceCatalog>,
    catalog_task: Option<TaskHandle>,
    catalog_search: String,
    catalog_language: Option<String>,
    catalog_reported: bool,
    update_info: Option<UpdateInfo>,
    update_installed: Option<String>,
    export_path: String,
    export_android: bool,
    export_format: Option<AudioFormat>,
    background_path: String,
    output_path: String,
    waveform: Option<(String, Waveform)>,
    editor: ChapterEditor,
    settings: Settings,
    lang: Language,
    applied_theme: Theme,
    applied_dark: Option<bool>,
    applied_style: UiStyle,
    applied_palette: ColorPalette,
    icon_sent: bool,
}

fn open_path(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}

impl StudioApp {
    fn new(workspace: Workspace) -> Self {
        let mut model = UiModel::new(workspace);
        let settings = model
            .workspace
            .open_store_read_only()
            .ok()
            .and_then(|store| Settings::load(&store).ok())
            .unwrap_or_default();
        let lang = settings.language.resolved();
        if let Err(error) = model.refresh() {
            model.status = tf!(lang, "Cannot open the library: {}", error);
        }
        let export_path = settings
            .effective_export_dir(&model.workspace)
            .display()
            .to_string();
        let output_path = settings
            .effective_output_dir(&model.workspace)
            .display()
            .to_string();
        let speed = settings.default_speed;
        let voice_index = settings
            .default_voice
            .as_ref()
            .and_then(|id| model.voices.iter().position(|voice| &voice.id == id))
            .unwrap_or(0);
        Self {
            model,
            tab: Tab::Library,
            selected: 0,
            voice_path: String::new(),
            pending_voice_remove: None,
            voice_index,
            speed,
            convert: None,
            convert_book: None,
            conversion_reported: false,
            queued: VecDeque::new(),
            pending_job_remove: None,
            export_path,
            export_android: false,
            export_format: None,
            background_path: settings
                .background_audio
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
            output_path,
            waveform: None,
            editor: ChapterEditor::default(),
            settings,
            lang,
            applied_theme: Theme::System,
            applied_dark: None,
            applied_style: UiStyle::PressingRoom,
            applied_palette: ColorPalette::PressInk,
            icon_sent: false,
            catalog: None,
            catalog_task: None,
            catalog_search: String::new(),
            catalog_language: None,
            catalog_reported: false,
            update_info: None,
            update_installed: None,
        }
    }

    fn apply(&mut self, action: Action) {
        let lang = self.lang;
        match action {
            Action::EditText { book_id } => {
                let Some(book) = self
                    .model
                    .books
                    .iter()
                    .find(|book| book.id.as_str() == book_id)
                    .cloned()
                else {
                    self.model.status = t!(lang, "Select a book first").to_owned();
                    return;
                };
                self.editor.set_language(self.lang);
                self.editor.open(&self.model.workspace, &book);
            }
            Action::Refresh => match self.model.refresh() {
                Ok(()) => self.model.status = t!(lang, "Library refreshed").to_owned(),
                Err(error) => self.model.status = error.to_string(),
            },
            Action::Import(path) => {
                if path.as_os_str().is_empty() {
                    return;
                }
                match self.model.import(&path) {
                    Ok(summary) => {
                        self.model.status = tf!(
                            lang,
                            "Imported {}: {} chapters, {} sentences",
                            summary.book.title,
                            summary.chapters,
                            summary.sentences
                        );
                        self.selected = 0;
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
            }
            Action::ImportFolder(path) => match self.model.import_folder(&path) {
                Ok(summary) => {
                    let mut status = if summary.scanned == 0 {
                        tf!(lang, "No EPUB or PDF files found in {}", path.display())
                    } else {
                        tf!(
                            lang,
                            "Scanned {}: {} imported, {} duplicates, {} failed",
                            path.display(),
                            summary.imported.len(),
                            summary.duplicates,
                            summary.failed.len()
                        )
                    };
                    if let Some((file, error)) = summary.failed.first() {
                        let name = file
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("file");
                        status.push_str(&tf!(lang, "({}: {})", name, error));
                    }
                    self.model.status = status;
                    if !summary.imported.is_empty() {
                        self.selected = 0;
                    }
                }
                Err(error) => self.model.status = error.to_string(),
            },
            Action::InstallVoice(path) => {
                if path.as_os_str().is_empty() {
                    self.model.status =
                        t!(lang, "Type the path to a voice folder first").to_owned();
                    return;
                }
                match self.model.install_voice(&path) {
                    Ok(voice) => {
                        self.model.status = tf!(
                            lang,
                            "Installed {} ({} · {})",
                            voice.id,
                            voice.language,
                            voice.quality
                        );
                        self.voice_index = 0;
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
            }
            Action::AskRemoveVoice(id) => {
                self.pending_voice_remove = Some(id);
            }
            Action::CancelRemoveVoice => {
                self.pending_voice_remove = None;
            }
            Action::RemoveVoice(id) => {
                match self.model.remove_voice(&id) {
                    Ok(()) => {
                        self.model.status = tf!(lang, "Removed voice {}", id);
                        if self.settings.default_voice.as_deref() == Some(id.as_str()) {
                            self.settings.default_voice = None;
                            if let Ok(mut store) = self.model.workspace.open_store_writable() {
                                let _ = self.settings.save(&mut store);
                            }
                        }
                        if self.voice_index >= self.model.voices.len() {
                            self.voice_index = 0;
                        }
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
                self.pending_voice_remove = None;
            }
            Action::Convert {
                book_id,
                voice,
                speed,
                output_dir,
                keep_temp,
                force,
            } => {
                self.enqueue_conversion(QueuedConversion {
                    book_id: aurea_core::Id::from(book_id.as_str()),
                    voice,
                    speed,
                    output_dir,
                    keep_temp,
                    force,
                    background: self.settings.background_audio.clone(),
                    background_volume: self.settings.background_volume,
                });
            }
            Action::Pause => {
                if let Some(handle) = &self.convert {
                    handle.cancel();
                }
            }
            Action::CancelQueued(book_id) => {
                self.queued.retain(|job| job.book_id != book_id);
            }
            Action::ResumeJob(job_id) => {
                let Some(job) = self
                    .model
                    .jobs
                    .iter()
                    .find(|job| job.id.as_str() == job_id.as_str())
                    .cloned()
                else {
                    self.model.status = tf!(lang, "Job {}", job_id);
                    return;
                };
                self.enqueue_conversion(QueuedConversion {
                    book_id: job.book_id,
                    voice: Some(job.voice_id),
                    speed: job.speed,
                    output_dir: job.output_dir,
                    keep_temp: self.settings.keep_temp,
                    force: false,
                    background: self.settings.background_audio.clone(),
                    background_volume: self.settings.background_volume,
                });
            }
            Action::AskRemoveJob(id) => {
                self.pending_job_remove = Some(id);
            }
            Action::CancelRemoveJob => {
                self.pending_job_remove = None;
            }
            Action::RemoveJob(id) => {
                match self.model.remove_job(&id) {
                    Ok(()) => self.model.status = tf!(lang, "Removed run {}", id),
                    Err(error) => self.model.status = error.to_string(),
                }
                self.pending_job_remove = None;
            }
            Action::OpenOutput(path) => {
                if let Err(error) = open_path(&path) {
                    self.model.status = tf!(lang, "Cannot open {}: {}", path.display(), error);
                }
            }
            Action::LoadCatalog { refresh } => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task =
                        Some(start_catalog(self.model.workspace.clone(), refresh, lang));
                }
            }
            Action::DownloadVoice(entry) => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_voice_download(
                        self.model.workspace.clone(),
                        entry,
                        lang,
                    ));
                }
            }
            Action::PreviewVoice(entry) => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_voice_preview(
                        self.model.workspace.clone(),
                        entry,
                        lang,
                    ));
                }
            }
            Action::CheckUpdate => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.update_info = None;
                    self.catalog_task = Some(start_update_check(lang));
                }
            }
            Action::InstallUpdate(info) => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_update_install(info, lang));
                }
            }
            Action::InstallPiper => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_piper_install(
                        self.model.workspace.clone(),
                        false,
                        lang,
                    ));
                }
            }
            Action::Waveform { book_id, refresh } => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_waveform(
                        self.model.workspace.clone(),
                        aurea_core::Id::from(book_id),
                        refresh,
                        lang,
                    ));
                }
            }
            Action::Export {
                book_id,
                destination,
                zip,
                android,
                format,
            } => {
                if destination.as_os_str().is_empty() {
                    self.model.status = t!(lang, "Choose an export folder first").to_owned();
                    return;
                }
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_export(
                        self.model.workspace.clone(),
                        aurea_core::Id::from(book_id.as_str()),
                        destination,
                        zip,
                        true,
                        android,
                        format,
                        lang,
                    ));
                }
            }
            Action::SaveSettings => {
                self.settings.default_speed = self.speed;
                self.settings.default_voice = self
                    .model
                    .voices
                    .get(self.voice_index)
                    .map(|voice| voice.id.clone());
                self.settings.export_dir = Some(PathBuf::from(self.export_path.trim()));
                self.settings.background_audio = {
                    let trimmed = self.background_path.trim();
                    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
                };
                self.settings.output_dir = Some(PathBuf::from(self.output_path.trim()));
                let saved = self
                    .model
                    .workspace
                    .open_store_writable()
                    .and_then(|mut store| self.settings.save(&mut store));
                match saved {
                    Ok(()) => {
                        self.model.status = t!(lang, "Settings saved").to_owned();
                        self.speed = self.settings.default_speed;
                        self.lang = self.settings.language.resolved();
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
            }
        }
    }

    fn conversion_busy(&self) -> bool {
        self.convert
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running)
            || !self.queued.is_empty()
    }

    fn enqueue_conversion(&mut self, job: QueuedConversion) {
        let active_same_book = self
            .convert
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running)
            && self.convert_book.as_ref() == Some(&job.book_id);
        if active_same_book
            || self
                .queued
                .iter()
                .any(|queued| queued.book_id == job.book_id)
        {
            self.model.status = t!(self.lang, "Already in the press queue").to_owned();
            return;
        }
        self.queued.push_back(job);
        self.start_next_conversion();
    }

    fn start_next_conversion(&mut self) {
        if self
            .convert
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running)
        {
            return;
        }
        let Some(job) = self.queued.pop_front() else {
            return;
        };
        let handle = start(
            self.model.workspace.clone(),
            job.book_id.clone(),
            job.voice,
            job.speed,
            job.output_dir,
            job.keep_temp,
            job.force,
            job.background,
            job.background_volume,
            self.lang,
        );
        self.convert = Some(handle);
        self.convert_book = Some(job.book_id);
        self.conversion_reported = false;
    }

    fn poll_conversion(&mut self, context: &egui::Context) {
        let Some(handle) = &self.convert else {
            return;
        };
        let state = handle.snapshot();
        if state.running {
            context.request_repaint_after(Duration::from_millis(250));
            return;
        }
        if self.conversion_reported {
            return;
        }
        self.conversion_reported = true;
        self.model.status = if state.cancelled {
            t!(self.lang, "Paused").to_owned()
        } else {
            state.message.clone()
        };
        if let Err(error) = self.model.refresh() {
            self.model.status = error.to_string();
        }
        if !self.queued.is_empty() {
            self.start_next_conversion();
            context.request_repaint();
        }
    }

    fn poll_tasks(&mut self, context: &egui::Context) {
        let lang = self.lang;
        let Some(handle) = &self.catalog_task else {
            return;
        };
        let state = handle.snapshot();
        if state.running {
            context.request_repaint_after(Duration::from_millis(250));
            return;
        }
        if self.catalog_reported {
            return;
        }
        self.catalog_reported = true;
        match state.outcome {
            Some(Ok(TaskOutcome::Catalog(catalog))) => {
                self.model.status = tf!(lang, "Catalog loaded: {} voices", catalog.entries.len());
                if let Some(language) = &self.catalog_language {
                    if !catalog.languages().iter().any(|(key, _)| key == language) {
                        self.catalog_language = None;
                    }
                }
                self.catalog = Some(catalog);
            }
            Some(Ok(TaskOutcome::Voice(voice))) => {
                self.model.status = tf!(
                    lang,
                    "Downloaded {} ({} · {})",
                    voice.id,
                    voice.language,
                    voice.quality
                );
                self.voice_index = 0;
                if let Err(error) = self.model.refresh() {
                    self.model.status = error.to_string();
                }
            }
            Some(Ok(TaskOutcome::Piper(binary))) => {
                self.model.status = tf!(lang, "Piper installed at {}", binary.display());
            }
            Some(Ok(TaskOutcome::Export(summary))) => {
                self.model.status = tf!(
                    lang,
                    "Exported to {}{}",
                    summary.folder.display(),
                    summary
                        .zip
                        .as_ref()
                        .map(|zip| tf!(lang, " and {}", zip.display()))
                        .unwrap_or_default()
                );
            }
            Some(Ok(TaskOutcome::Audiobook(summary))) => {
                self.model.status = tf!(
                    lang,
                    "Exported {} to {}",
                    summary.format.label(),
                    summary.path.display()
                );
            }
            Some(Ok(TaskOutcome::Preview { voice_id })) => {
                self.model.status = tf!(lang, "Previewed {}", voice_id);
                if let Err(error) = self.model.refresh() {
                    self.model.status = error.to_string();
                }
            }
            Some(Ok(TaskOutcome::UpdateChecked(info))) => {
                self.update_info = Some(info);
            }
            Some(Ok(TaskOutcome::UpdateInstalled { version })) => {
                self.update_installed = Some(version);
                self.update_info = None;
            }
            Some(Ok(TaskOutcome::Waveform { book_id, waveform })) => {
                self.model.status = tf!(
                    lang,
                    "Waveform: {} bars, {} min",
                    waveform.buckets.len(),
                    format!("{:.1}", waveform.duration_ms as f64 / 60_000.0)
                );
                self.waveform = Some((book_id.to_string(), waveform));
            }
            Some(Err(error)) => self.model.status = error,
            None => {}
        }
        self.catalog_task = None;
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, tab: Tab, label: &str) {
        let p = theme::current(ui);
        if ui.add(theme::nav_tab(p, self.tab == tab, label)).clicked() {
            self.tab = tab;
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let p = theme::current(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(theme::display("áurea", 30.0).color(p.ink));
            ui.label(theme::display("studio", 20.0).color(p.primary));
            ui.add_space(22.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            self.nav_button(ui, Tab::Library, t!(lang, "Library"));
            self.nav_button(ui, Tab::Voices, t!(lang, "Voices"));
            self.nav_button(ui, Tab::Jobs, t!(lang, "Jobs"));
            self.nav_button(ui, Tab::Settings, t!(lang, "Settings"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(theme::ghost_button(p, t!(lang, "Refresh")))
                    .on_hover_text(t!(lang, "Reload the library, voices and jobs"))
                    .clicked()
                {
                    self.apply(Action::Refresh);
                }
                ui.add_space(4.0);
                let status = self.model.status.trim().to_owned();
                if status.is_empty() {
                    ui.label(theme::mono(t!(lang, "Local")).color(p.muted))
                        .on_hover_text(t!(
                            lang,
                            "Library, voices and renders stay on this machine"
                        ));
                } else {
                    let has_error = status.to_lowercase().contains("error")
                        || status.to_lowercase().contains("cannot");
                    ui.add(
                        egui::Label::new(
                            theme::mono(status.clone())
                                .color(if has_error { p.accent_ink } else { p.muted })
                                .size(12.0),
                        )
                        .truncate(),
                    )
                    .on_hover_text(status);
                }
            });
        });
    }

    fn library(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let p = theme::current(ui);
        let books = self.model.books.clone();
        let voices = self.model.voices.clone();
        if self.selected >= books.len() {
            self.selected = 0;
        }

        let count = match books.len() {
            0 => t!(lang, "No books yet").to_owned(),
            1 => t!(lang, "1 book on the shelf").to_owned(),
            count => tf!(lang, "{} books on the shelf", count),
        };
        screen_header(ui, t!(lang, "Library"), &count);
        ui.horizontal(|ui| {
            if ui
                .add(theme::primary_button(p, t!(lang, "Add book")))
                .on_hover_text(t!(lang, "Open the file explorer for an EPUB or PDF"))
                .clicked()
            {
                if let Some(path) =
                    dialogs::pick_book(t!(lang, "Add a book"), t!(lang, "Books (EPUB, PDF)"))
                {
                    self.apply(Action::Import(path));
                }
            }
            if ui
                .add(theme::ghost_button(p, t!(lang, "Scan folder")))
                .on_hover_text(t!(
                    lang,
                    "Import every EPUB and PDF in a folder and its subfolders"
                ))
                .clicked()
            {
                if let Some(folder) =
                    dialogs::pick_folder(t!(lang, "Scan a folder for EPUB and PDF books"))
                {
                    self.apply(Action::ImportFolder(folder));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    theme::mono(t!(lang, "or drop an EPUB or PDF anywhere"))
                        .color(p.muted)
                        .size(12.0),
                );
            });
        });
        ui.add_space(8.0);

        if books.is_empty() {
            let available = (ui.available_height() - 8.0).max(250.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                theme::panel_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_max_width(ui.available_width());
                    ui.set_min_height((available - 32.0).max(220.0));
                    let panel_width = ui.available_width();
                    let text_width = (panel_width - 262.0).max(220.0);
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(text_width, 184.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.add_space(8.0);
                                ui.label(theme::display(t!(lang, "Press your"), 34.0).color(p.ink));
                                ui.label(theme::display(t!(lang, "first audiobook"), 34.0).color(p.ink));
                                ui.add_space(8.0);
                                ui.label(
                                    theme::body(t!(lang, "Use Add book, scan a folder, or drop an EPUB or PDF anywhere in this window. The library stays local and the voices work offline."))
                                        .color(p.muted),
                                );
                            },
                        );
                        ui.add_space(8.0);
                        empty_press_art(ui, p, lang);
                    });
                    let panel_inner = (available - 32.0).max(260.0);
                    ui.add_space((panel_inner - 312.0).max(4.0));
                    theme::rule(ui);
                    ui.add_space(8.0);
                    let steps = [
                        ("01", t!(lang, "Add a book"), t!(lang, "EPUB, PDF, or OCR for scans")),
                        ("02", t!(lang, "Cast a voice"), t!(lang, "Piper models stay on this machine")),
                        ("03", t!(lang, "Press & master"), t!(lang, "Bundle, M4B, MP3 and waveform")),
                    ];
                    ui.columns(3, |columns| {
                        for (index, column) in columns.iter_mut().enumerate() {
                            let (number, title, detail) = steps[index];
                            column.label(
                                theme::mono(number).color(p.primary).size(12.0),
                            );
                            column.label(theme::display(title, 16.0).color(p.ink));
                            column.label(theme::body(detail).color(p.muted).size(13.0));
                        }
                    });
                });
            });
            return;
        }

        let pad = theme::PANEL_PAD;
        let content_height = ui.available_height().max(240.0);
        let shelf_width = (ui.available_width() * 0.30).clamp(236.0, 310.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(shelf_width, content_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    theme::panel_frame(ui).show(ui, |ui| {
                        ui.set_min_width(shelf_width - pad * 2.0);
                        ui.set_min_height((content_height - pad * 2.0).max(160.0));
                        ui.label(theme::display(t!(lang, "Shelf"), 20.0).color(p.ink));
                        theme::hairline(ui);
                        let grid_width = (shelf_width - pad * 2.0 - 4.0).max(160.0);
                        let cover_width = ((grid_width - 12.0) / 2.0).max(70.0);
                        let cover_height = cover_width * 1.36;
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .id_salt("book-shelf-scroll")
                            .max_height((content_height - pad * 2.0 - 44.0).max(100.0))
                            .show(ui, |ui| {
                                egui::Grid::new("book-shelf")
                                    .num_columns(2)
                                    .spacing([12.0, 12.0])
                                    .show(ui, |ui| {
                                        for (index, book) in books.iter().enumerate() {
                                            let response = cover::book_cover(
                                                ui,
                                                book,
                                                index,
                                                egui::vec2(cover_width, cover_height),
                                                self.selected == index,
                                                lang,
                                            );
                                            if response.clicked() {
                                                self.selected = index;
                                            }
                                            if (index + 1) % 2 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                        if books.len() % 2 == 1 {
                                            ui.end_row();
                                        }
                                    });
                            });
                    });
                },
            );
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .id_salt("book-detail-scroll")
                    .max_height(content_height)
                    .show(ui, |ui| {
                        if let Some((index, book)) = books
                            .iter()
                            .enumerate()
                            .find(|(index, _)| *index == self.selected)
                        {
                            self.book_detail(ui, book, index, &voices);
                        }
                    });
            });
        });
    }

    fn book_detail(&mut self, ui: &mut egui::Ui, book: &Book, index: usize, voices: &[VoiceInfo]) {
        let lang = self.lang;
        let p = theme::current(ui);
        let busy = self
            .catalog_task
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running);
        let convert_state = self
            .convert
            .as_ref()
            .map(|handle| handle.snapshot())
            .filter(|state| state.running || state.outcome.is_some())
            .filter(|_| self.convert_book.as_ref() == Some(&book.id));
        let active_running = self
            .convert
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running)
            && self.convert_book.as_ref() == Some(&book.id);
        let queued_position = self.queued.iter().position(|job| job.book_id == book.id);
        let latest_job = self
            .model
            .jobs
            .iter()
            .find(|job| job.book_id == book.id)
            .cloned();
        let latest_status = latest_job.as_ref().map(|job| job.status);
        let has_bundle = self.model.jobs.iter().any(|job| {
            job.book_id == book.id
                && job.status == aurea_core::JobStatus::Completed
                && job.output_dir.join("book.opus").is_file()
        });
        let source_name = book
            .source_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(t!(lang, "source file"));
        let language = book.language.as_deref().unwrap_or("und");
        let added = book
            .created_at
            .get(..10)
            .unwrap_or(book.created_at.as_str());
        let short_id = book.id.to_string();
        let short_id = short_id.get(..8).unwrap_or(&short_id).to_owned();

        theme::panel_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                cover::book_jacket(ui, book, index, egui::vec2(108.0, 144.0), lang);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let label_width = (ui.available_width() - 116.0).max(72.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(label_width, 32.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        theme::mono(format!("{language} · {source_name}"))
                                            .color(p.muted)
                                            .size(12.0),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(book.source_path.display().to_string());
                            },
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add(theme::ghost_button(p, t!(lang, "Edit proof")))
                                    .on_hover_text(
                                        t!(lang, "Edit chapter titles, sentences, voices and pronunciation without changing the source"),
                                    )
                                    .clicked()
                                {
                                    self.apply(Action::EditText {
                                        book_id: book.id.to_string(),
                                    });
                                }
                            },
                        );
                    });
                    ui.add_space(4.0);
                    ui.label(theme::display(book.title.clone(), 27.0).color(p.ink));
                    ui.label(
                        theme::body(
                            book.author
                                .clone()
                                .unwrap_or_else(|| t!(lang, "Unknown author").to_owned()),
                        )
                        .color(p.muted)
                        .size(15.0),
                    );
                    ui.add_space(10.0);
                    theme::hairline(ui);
                    ui.horizontal(|ui| {
                        ui.label(theme::mono(t!(lang, "Added")).color(p.muted).size(12.0));
                        ui.label(theme::mono(added).color(p.ink).size(12.0));
                        ui.label(theme::mono("·").color(p.accent_ink));
                        ui.label(theme::mono(t!(lang, "File")).color(p.muted).size(12.0));
                        ui.label(theme::mono(short_id).color(p.ink).size(12.0));
                    });
                });
            });
        });
        ui.add_space(8.0);

        theme::panel_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::display(t!(lang, "Press run"), 20.0).color(p.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        theme::mono(t!(lang, "Voice → speed → press"))
                            .color(p.muted)
                            .size(12.0),
                    );
                });
            });
            theme::hairline(ui);
            if voices.is_empty() {
                ui.label(
                    theme::body(t!(lang, "Install a Piper voice before pressing this book."))
                        .color(p.muted),
                );
                if ui
                    .add(theme::primary_button(p, t!(lang, "Open voices")))
                    .clicked()
                {
                    self.tab = Tab::Voices;
                }
            } else {
                if self.voice_index >= voices.len() {
                    self.voice_index = 0;
                }
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::display("01", 16.0).color(p.primary));
                            let label =
                                ui.label(theme::mono(t!(lang, "Voice")).color(p.muted).size(12.0));
                            let combo = egui::ComboBox::from_id_salt("book-voice")
                                .width(198.0)
                                .selected_text(
                                    theme::mono(voices[self.voice_index].id.clone()).color(p.ink),
                                )
                                .show_ui(ui, |ui| {
                                    for (index, voice) in voices.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.voice_index,
                                            index,
                                            &voice.id,
                                        );
                                    }
                                });
                            combo.response.labelled_by(label.id);
                        });
                        ui.label(
                            theme::mono(format!(
                                "{} · {} · {} Hz",
                                voices[self.voice_index].language,
                                voices[self.voice_index].quality,
                                voices[self.voice_index].sample_rate
                            ))
                            .color(p.muted)
                            .size(12.0),
                        );
                    });
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::display("02", 16.0).color(p.primary));
                            ui.add(
                                egui::Slider::new(&mut self.speed, 0.5..=2.0)
                                    .max_decimals(2)
                                    .trailing_fill(true)
                                    .text(t!(lang, "Speed")),
                            );
                        });
                    });
                });
                let bed = if self.background_path.trim().is_empty() {
                    t!(lang, "No background bed")
                } else {
                    t!(lang, "Background bed on")
                };
                ui.horizontal(|ui| {
                    if active_running {
                        theme::state_dot(ui, p.accent);
                        ui.label(theme::mono(t!(lang, "Conversion running")).color(p.accent_ink));
                    } else if let Some(position) = queued_position {
                        theme::state_dot(ui, p.primary);
                        ui.label(
                            theme::mono(format!("{} · #{}", t!(lang, "Queued"), position + 1))
                                .color(p.ink)
                                .size(12.0),
                        );
                    } else if latest_status == Some(aurea_core::JobStatus::Paused) {
                        theme::state_dot(ui, p.warning);
                        ui.label(theme::mono(t!(lang, "Paused")).color(p.warning).size(12.0));
                    } else if latest_status == Some(aurea_core::JobStatus::Failed) {
                        theme::state_dot(ui, p.error);
                        ui.label(theme::mono(t!(lang, "Failed")).color(p.error).size(12.0));
                    } else if has_bundle {
                        ui.label(
                            theme::mono(t!(lang, "Unchanged chapters are reused"))
                                .color(p.muted)
                                .size(12.0),
                        );
                    } else {
                        ui.label(
                            theme::mono(t!(lang, "Ready to press"))
                                .color(p.muted)
                                .size(12.0),
                        );
                    }
                    ui.label(theme::mono(format!("· {bed}")).color(p.muted).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if queued_position.is_some() {
                            if ui
                                .add(theme::ghost_button(p, t!(lang, "Remove from queue")))
                                .clicked()
                            {
                                self.apply(Action::CancelQueued(book.id.clone()));
                            }
                        } else {
                            let (action_label, help) = if active_running {
                                (t!(lang, "Conversion running"), t!(lang, "Conversion running"))
                            } else if latest_status == Some(aurea_core::JobStatus::Paused) {
                                (t!(lang, "Resume"), t!(lang, "Unchanged chapters are reused"))
                            } else if latest_status == Some(aurea_core::JobStatus::Failed) {
                                (
                                    t!(lang, "Retry"),
                                    t!(
                                        lang,
                                        "Synthesize the book with the selected voice and settings"
                                    ),
                                )
                            } else if has_bundle {
                                (
                                    t!(lang, "Re-render book"),
                                    t!(
                                        lang,
                                        "Reuse unchanged chapters and re-synthesize only the edited ones"
                                    ),
                                )
                            } else {
                                (
                                    t!(lang, "Press book"),
                                    t!(
                                        lang,
                                        "Synthesize the book with the selected voice and settings"
                                    ),
                                )
                            };
                            if ui
                                .add_enabled(
                                    !active_running,
                                    theme::primary_button(p, action_label),
                                )
                                .on_hover_text(help)
                                .clicked()
                            {
                                self.apply(Action::Convert {
                                    book_id: book.id.to_string(),
                                    voice: voices
                                        .get(self.voice_index)
                                        .map(|voice| voice.id.clone()),
                                    speed: self.speed,
                                    output_dir: self
                                        .settings
                                        .effective_output_dir(&self.model.workspace),
                                    keep_temp: self.settings.keep_temp,
                                    force: has_bundle,
                                });
                            }
                        }
                    });
                });
                if let Some(state) = &convert_state {
                    ui.add_space(6.0);
                    if state.running {
                        ui.horizontal(|ui| {
                            theme::state_dot(ui, p.accent);
                            ui.label(
                                theme::mono(format!("{:>3}%", (state.fraction * 100.0).round()))
                                    .color(p.ink)
                                    .size(12.0),
                            );
                            theme::segmented_meter(
                                ui,
                                state.fraction,
                                170.0,
                                18,
                                p.accent,
                                p.outline,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.add(theme::ghost_button(p, t!(lang, "Pause"))).clicked() {
                                        self.apply(Action::Pause);
                                    }
                                },
                            );
                        });
                        ui.add(
                            egui::Label::new(
                                theme::mono(state.message.clone()).color(p.muted).size(12.0),
                            )
                            .truncate(),
                        );
                    } else if state.cancelled {
                        ui.horizontal(|ui| {
                            theme::state_dot(ui, p.warning);
                            ui.label(theme::mono(t!(lang, "Paused")).color(p.warning).size(12.0));
                        });
                    } else if let Some(outcome) = &state.outcome {
                        match outcome {
                            Ok(outcome) => {
                                ui.horizontal(|ui| {
                                    theme::state_dot(ui, p.success);
                                    ui.label(
                                        theme::mono(tf!(
                                            lang,
                                            "Done · {} chapters · {} min",
                                            outcome.chapters,
                                            format!("{:.1}", outcome.duration_ms as f64 / 60_000.0)
                                        ))
                                        .color(p.ink)
                                        .size(12.0),
                                    );
                                    if ui
                                        .add(theme::ghost_button(p, t!(lang, "Open folder")))
                                        .clicked()
                                    {
                                        self.apply(Action::OpenOutput(outcome.output_dir.clone()));
                                    }
                                });
                            }
                            Err(message) => {
                                ui.horizontal(|ui| {
                                    theme::state_dot(ui, p.accent);
                                    ui.label(
                                        theme::mono(message.clone()).color(p.accent_ink).size(12.0),
                                    );
                                });
                            }
                        }
                    }
                }
                if convert_state.is_none()
                    && !active_running
                    && queued_position.is_none()
                    && latest_status == Some(aurea_core::JobStatus::Failed)
                {
                    if let Some(error) = latest_job.as_ref().and_then(|job| job.error.as_ref()) {
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                theme::mono(error.clone()).color(p.accent_ink).size(12.0),
                            )
                            .truncate(),
                        );
                    }
                }
            }
        });
        ui.add_space(8.0);

        if has_bundle {
            theme::panel_frame(ui).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::display(t!(lang, "Mastering"), 20.0).color(p.ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            theme::mono(t!(lang, "Bundle · M4B · MP3 · sidecars"))
                                .color(p.muted)
                                .size(12.0),
                        );
                    });
                });
                theme::hairline(ui);
                ui.horizontal(|ui| {
                    ui.label(theme::mono(t!(lang, "Format")).color(p.muted).size(12.0));
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ui
                        .add(theme::nav_tab(
                            p,
                            self.export_format.is_none(),
                            t!(lang, "Bundle"),
                        ))
                        .clicked()
                    {
                        self.export_format = None;
                    }
                    if ui
                        .add(theme::nav_tab(
                            p,
                            self.export_format == Some(AudioFormat::M4b),
                            "M4B",
                        ))
                        .clicked()
                    {
                        self.export_format = Some(AudioFormat::M4b);
                    }
                    if ui
                        .add(theme::nav_tab(
                            p,
                            self.export_format == Some(AudioFormat::Mp3),
                            "MP3",
                        ))
                        .clicked()
                    {
                        self.export_format = Some(AudioFormat::Mp3);
                    }
                });
                ui.horizontal(|ui| {
                    let label =
                        ui.label(theme::mono(t!(lang, "Export to")).color(p.muted).size(12.0));
                    let width = (ui.available_width() - 145.0).max(150.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.export_path)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("/media/usb or /path/to/export")
                            .desired_width(width),
                    )
                    .labelled_by(label.id);
                    ui.add_enabled_ui(self.export_format.is_none(), |ui| {
                        ui.checkbox(&mut self.export_android, t!(lang, "Áurea sidecars"))
                            .on_hover_text(t!(
                                lang,
                                "Include android/ audio and camelCase sidecars"
                            ));
                    });
                });
                ui.horizontal(|ui| {
                    if let Some(format) = self.export_format {
                        if ui
                            .add_enabled(
                                !busy,
                                theme::primary_button(p, tf!(lang, "Export {}", format.label())),
                            )
                            .on_hover_text(t!(
                                lang,
                                "Export one audiobook file with chapters and cover"
                            ))
                            .clicked()
                        {
                            self.apply(Action::Export {
                                book_id: book.id.to_string(),
                                destination: PathBuf::from(self.export_path.trim()),
                                zip: false,
                                android: false,
                                format: Some(format),
                            });
                        }
                    } else {
                        if ui
                            .add_enabled(!busy, theme::primary_button(p, t!(lang, "Export folder")))
                            .on_hover_text(t!(lang, "Copy the bundle into a folder"))
                            .clicked()
                        {
                            self.apply(Action::Export {
                                book_id: book.id.to_string(),
                                destination: PathBuf::from(self.export_path.trim()),
                                zip: false,
                                android: self.export_android,
                                format: None,
                            });
                        }
                        if ui
                            .add_enabled(!busy, theme::ghost_button(p, t!(lang, "Export zip")))
                            .on_hover_text(t!(lang, "Create a zip of the bundle"))
                            .clicked()
                        {
                            self.apply(Action::Export {
                                book_id: book.id.to_string(),
                                destination: PathBuf::from(self.export_path.trim()),
                                zip: true,
                                android: self.export_android,
                                format: None,
                            });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                !busy,
                                theme::quiet_button(p, t!(lang, "Refresh waveform")),
                            )
                            .on_hover_text(t!(lang, "Rebuild the cached waveform"))
                            .clicked()
                        {
                            self.apply(Action::Waveform {
                                book_id: book.id.to_string(),
                                refresh: true,
                            });
                        }
                        if ui
                            .add_enabled(!busy, theme::quiet_button(p, t!(lang, "Show waveform")))
                            .on_hover_text(t!(lang, "Analyze book.opus and draw its peak waveform"))
                            .clicked()
                        {
                            self.apply(Action::Waveform {
                                book_id: book.id.to_string(),
                                refresh: false,
                            });
                        }
                    });
                });
                if let Some((book_id, waveform)) = &self.waveform {
                    if book_id == &book.id.to_string() {
                        ui.add_space(2.0);
                        draw_waveform(ui, p, waveform, lang);
                    }
                }
            });
        } else {
            theme::inset_frame(ui).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::display(t!(lang, "Mastering"), 19.0).color(p.ink));
                    ui.label(
                        theme::mono(t!(
                            lang,
                            "M4B, MP3, bundle and waveform unlock after the first press"
                        ))
                        .color(p.muted)
                        .size(12.0),
                    );
                });
            });
        }
    }

    fn voices(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let p = theme::current(ui);
        let pad = theme::PANEL_PAD;
        let mut action: Option<Action> = None;
        let installed = self.model.voices.clone();
        let piper = aurea_voices::resolve_piper(&self.model.workspace.bin_dir());
        let task = self.catalog_task.as_ref().map(|handle| handle.snapshot());
        let idle = task.as_ref().is_none_or(|task| !task.running);
        let converting = self.conversion_busy();
        let can_remove = idle && !converting;

        let meta = tf!(
            lang,
            "{} installed · {}",
            installed.len(),
            if piper.is_ok() {
                t!(lang, "Piper ready")
            } else {
                t!(lang, "Piper missing")
            }
        );
        screen_header(ui, t!(lang, "Casting"), &meta);
        ui.label(
            theme::body(t!(
                lang,
                "Download a voice once; it lives on this machine and works offline."
            ))
            .color(p.muted),
        );
        ui.add_space(6.0);

        if let Some(task) = &task {
            if task.running {
                theme::inset_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    theme::segmented_meter(
                        ui,
                        task.fraction,
                        ui.available_width(),
                        32,
                        p.accent,
                        p.surface_high,
                    );
                    ui.label(theme::mono(task.message.clone()).color(p.muted).size(12.0));
                });
                ui.add_space(8.0);
            }
        }

        let content_width = ui.available_width();
        let left_width = (content_width * 0.37).clamp(248.0, 330.0);
        let right_width = (content_width - left_width - 14.0).max(220.0);
        let content_height = ui.available_height().max(220.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left_width, content_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    theme::panel_frame(ui).show(ui, |ui| {
                        ui.set_min_width(left_width - pad * 2.0);
                        ui.set_max_width(left_width - pad * 2.0);
                        ui.set_min_height((content_height - pad * 2.0).max(160.0));
                        ui.horizontal(|ui| {
                            ui.label(theme::display(t!(lang, "On this machine"), 19.0).color(p.ink));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if piper.is_err()
                                        && ui
                                            .add(theme::accent_button(p, t!(lang, "Install Piper")))
                                            .clicked()
                                    {
                                        action = Some(Action::InstallPiper);
                                    }
                                },
                            );
                        });
                        theme::hairline(ui);
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, true])
                            .id_salt("installed-voices")
                            .max_height((content_height - pad * 2.0 - 210.0).max(64.0))
                            .show(ui, |ui| {
                                if installed.is_empty() {
                                    ui.label(
                                        theme::body(
                                            t!(lang, "No voices installed yet. Download one from the catalog or install a local folder."),
                                        )
                                        .color(p.muted),
                                    );
                                }
                                for voice in &installed {
                                    let pending = self.pending_voice_remove.as_deref()
                                        == Some(voice.id.as_str());
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    theme::mono(voice.id.clone())
                                                        .color(p.ink)
                                                        .size(12.0),
                                                );
                                                ui.label(
                                                    theme::mono(format!(
                                                        "{} · {} · {} Hz",
                                                        voice.language,
                                                        voice.quality,
                                                        voice.sample_rate
                                                    ))
                                                    .color(p.muted)
                                                    .size(12.0),
                                                );
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if pending {
                                                        if ui
                                                            .add_enabled(
                                                                can_remove,
                                                                theme::accent_button(
                                                                    p,
                                                                    t!(lang, "Remove"),
                                                                ),
                                                            )
                                                            .clicked()
                                                        {
                                                            action = Some(Action::RemoveVoice(
                                                                voice.id.clone(),
                                                            ));
                                                        }
                                                        if ui
                                                            .add(theme::ghost_button(
                                                                p,
                                                                t!(lang, "Cancel"),
                                                            ))
                                                            .clicked()
                                                        {
                                                            action =
                                                                Some(Action::CancelRemoveVoice);
                                                        }
                                                    } else if ui
                                                        .add_enabled(
                                                            can_remove,
                                                            theme::ghost_button(
                                                                p,
                                                                t!(lang, "Remove"),
                                                            ),
                                                        )
                                                        .on_hover_text(if converting {
                                                            t!(lang, "Conversion running")
                                                        } else {
                                                            t!(lang, "Remove")
                                                        })
                                                        .clicked()
                                                    {
                                                        action = Some(Action::AskRemoveVoice(
                                                            voice.id.clone(),
                                                        ));
                                                    }
                                                },
                                            );
                                        });
                                        if pending {
                                            ui.label(
                                                theme::body(tf!(
                                                    lang,
                                                    "Remove voice {} from this machine?",
                                                    voice.id
                                                ))
                                                .color(p.accent_ink)
                                                .size(12.0),
                                            );
                                        }
                                    });
                                    ui.add_space(4.0);
                                }
                            });
                        theme::hairline(ui);
                        ui.label(
                            theme::mono(t!(lang, "Install local folder"))
                                .color(p.muted)
                                .size(12.0),
                        );
                        let label = ui.label(
                            theme::body(t!(lang, "A folder with one .onnx model and its .onnx.json config"))
                                .color(p.muted)
                                .size(13.0),
                        );
                        let edit = ui
                            .add(
                                egui::TextEdit::singleline(&mut self.voice_path)
                                    .font(egui::TextStyle::Monospace)
                                    .hint_text("/path/to/voice-folder")
                                    .desired_width(ui.available_width()),
                            )
                            .labelled_by(label.id)
                            .on_hover_text(
                                t!(lang, "A folder containing one .onnx model and its .onnx.json config"),
                            );
                        let _ = edit;
                        if ui
                            .add(theme::ghost_button(p, t!(lang, "Install folder")))
                            .on_hover_text(t!(lang, "Copy and register this local voice"))
                            .clicked()
                        {
                            action =
                                Some(Action::InstallVoice(PathBuf::from(self.voice_path.trim())));
                        }
                    });
                },
            );
            ui.add_space(14.0);
            ui.allocate_ui_with_layout(
                egui::vec2(right_width, content_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                theme::panel_frame(ui).show(ui, |ui| {
                    ui.set_min_width(right_width - pad * 2.0);
                    ui.set_max_width(right_width - pad * 2.0);
                    ui.set_min_height((content_height - pad * 2.0).max(160.0));
                    ui.horizontal(|ui| {
                        ui.label(theme::display(t!(lang, "Public catalog"), 19.0).color(p.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(theme::ghost_button(p, t!(lang, "Fetch latest")))
                                .on_hover_text(t!(lang, "Download the latest public voice catalog"))
                                .clicked()
                            {
                                action = Some(Action::LoadCatalog { refresh: true });
                            }
                            if ui
                                .add(theme::ghost_button(p, t!(lang, "Load cached")))
                                .on_hover_text(t!(lang, "Open the saved catalog; download it if missing"))
                                .clicked()
                            {
                                action = Some(Action::LoadCatalog { refresh: false });
                            }
                        });
                    });
                    let languages = self
                        .catalog
                        .as_ref()
                        .map(VoiceCatalog::languages)
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        let label = ui.label(theme::mono(t!(lang, "Language")).color(p.muted).size(12.0));
                        let selected_label = self
                            .catalog_language
                            .as_ref()
                            .and_then(|selected| {
                                languages
                                    .iter()
                                    .find(|(family, _)| family == selected)
                                    .map(|(_, name)| name.clone())
                            })
                            .unwrap_or_else(|| t!(lang, "All languages").to_owned());
                        let combo = egui::ComboBox::from_id_salt("catalog-language")
                            .width(170.0)
                            .selected_text(theme::mono(selected_label).color(p.ink))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.catalog_language,
                                    None,
                                    t!(lang, "All languages"),
                                );
                                for (family, name) in &languages {
                                    ui.selectable_value(
                                        &mut self.catalog_language,
                                        Some(family.clone()),
                                        name,
                                    );
                                }
                            });
                        combo.response.labelled_by(label.id);
                    });
                    ui.horizontal(|ui| {
                        let label = ui.label(theme::mono(t!(lang, "Search")).color(p.muted).size(12.0));
                        let width = (ui.available_width() - 10.0).max(120.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.catalog_search)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("es, medium, davefx…")
                                .desired_width(width),
                        )
                        .labelled_by(label.id);
                    });
                    theme::hairline(ui);
                    if let Some(catalog) = &self.catalog {
                        let results = catalog
                            .search_filtered(&self.catalog_search, self.catalog_language.as_deref());
                        ui.label(
                            theme::mono(format!("{} voices match", results.len()))
                                .color(p.muted)
                                .size(12.0),
                        );
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .id_salt("voice-catalog")
                            .max_height((content_height - pad * 2.0 - 160.0).max(64.0))
                            .show(ui, |ui| {
                                for entry in results.iter().take(80) {
                                    let already_installed =
                                        installed.iter().any(|voice| voice.id == entry.key);
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                theme::display(entry.key.clone(), 15.0)
                                                    .color(p.ink),
                                            );
                                            ui.label(
                                                theme::mono(tf!(
                                                    lang,
                                                    "{} · {} · {} MB",
                                                    entry.language.code,
                                                    entry.quality,
                                                    format!(
                                                        "{:.1}",
                                                        entry.total_size() as f64 / 1_000_000.0
                                                    )
                                                ))
                                                .color(p.muted)
                                                .size(12.0),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if already_installed {
                                                    ui.label(
                                                        theme::mono(t!(lang, "Installed"))
                                                            .color(p.success)
                                                            .size(12.0),
                                                    );
                                                } else if ui
                                                    .add_enabled(
                                                        idle,
                                                        theme::ghost_button(p, t!(lang, "Download")),
                                                    )
                                                    .on_hover_text(tf!(
                                                        lang,
                                                        "Download {} and install it locally",
                                                        entry.key
                                                    ))
                                                    .clicked()
                                                {
                                                    action = Some(Action::DownloadVoice(
                                                        (*entry).clone(),
                                                    ));
                                                }
                                                if ui
                                                    .add_enabled(
                                                        idle,
                                                        theme::ghost_button(p, t!(lang, "Preview")),
                                                    )
                                                    .on_hover_text(tf!(
                                                        lang,
                                                        "Play a short sample with {} (downloads it if needed)",
                                                        entry.key
                                                    ))
                                                    .clicked()
                                                {
                                                    action = Some(Action::PreviewVoice(
                                                        (*entry).clone(),
                                                    ));
                                                }
                                            },
                                        );
                                    });
                                    theme::hairline(ui);
                                }
                            });
                    } else {
                        ui.label(
                            theme::body(
                                t!(lang, "Load the catalog to download voices from the public Piper repository."),
                            )
                            .color(p.muted),
                        );
                    }
                });
                },
            );
        });

        if let Some(action) = action {
            self.apply(action);
        }
    }

    fn theme_choice(&mut self, ui: &mut egui::Ui, p: &theme::Palette, theme: Theme, label: &str) {
        if ui
            .add(theme::nav_tab(p, self.settings.theme == theme, label))
            .clicked()
        {
            self.settings.theme = theme;
        }
    }

    fn style_choice(&mut self, ui: &mut egui::Ui, p: &theme::Palette, style: UiStyle, label: &str) {
        if ui
            .add(theme::nav_tab(p, self.settings.style == style, label))
            .clicked()
        {
            self.settings.style = style;
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let p = theme::current(ui);
        let pad = theme::PANEL_PAD;
        let root = self.model.workspace.root().to_path_buf();
        let installed = self.model.voices.clone();
        let task = self.catalog_task.as_ref().map(|handle| handle.snapshot());
        let busy = task.as_ref().is_some_and(|task| task.running);
        let update_info = self.update_info.clone();
        let update_installed = self.update_installed.clone();

        screen_header(
            ui,
            t!(lang, "Settings"),
            t!(lang, "Local preferences · stored in the library database"),
        );
        ui.horizontal(|ui| {
            if ui
                .add(theme::primary_button(p, t!(lang, "Save settings")))
                .clicked()
            {
                self.apply(Action::SaveSettings);
            }
            if ui
                .add(theme::ghost_button(p, t!(lang, "Restore defaults")))
                .on_hover_text(t!(lang, "Reset the unsaved form to the built-in defaults"))
                .clicked()
            {
                self.settings = Settings::default();
                self.speed = self.settings.default_speed;
                self.output_path = self
                    .settings
                    .effective_output_dir(&self.model.workspace)
                    .display()
                    .to_string();
                self.export_path = self
                    .settings
                    .effective_export_dir(&self.model.workspace)
                    .display()
                    .to_string();
                self.background_path = String::new();
            }
        });
        ui.add_space(8.0);

        let content_height = ui.available_height().max(220.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("settings-form")
            .max_height(content_height)
            .show(ui, |ui| {
                let form_width = (ui.available_width() - pad * 2.0 - 12.0).max(240.0);
                theme::panel_frame(ui).show(ui, |ui| {
                    ui.set_min_width(form_width);
                    ui.set_max_width(form_width);
                    ui.label(theme::display(t!(lang, "Appearance"), 19.0).color(p.ink));
                    theme::hairline(ui);
                    ui.horizontal(|ui| {
                        ui.label(theme::mono(t!(lang, "Theme")).color(p.muted).size(12.0));
                        self.theme_choice(ui, p, Theme::System, t!(lang, "System"));
                        self.theme_choice(ui, p, Theme::Light, t!(lang, "Light"));
                        self.theme_choice(ui, p, Theme::Dark, t!(lang, "Dark"));
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::mono(t!(lang, "Style")).color(p.muted).size(12.0));
                        for style in UiStyle::ALL {
                            let label = t!(lang, style.label());
                            self.style_choice(ui, p, style, label);
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(theme::mono(t!(lang, "Palette")).color(p.muted).size(12.0));
                        for palette in ColorPalette::ALL {
                            let label = t!(lang, palette.label());
                            if theme::palette_chip(
                                ui,
                                p,
                                palette,
                                self.settings.palette == palette,
                                label,
                            )
                            .clicked()
                            {
                                self.settings.palette = palette;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let label =
                            ui.label(theme::mono(t!(lang, "Language")).color(p.muted).size(12.0));
                        let automatic = tf!(
                            lang,
                            "Automatic ({})",
                            self.settings.language.resolved().native_name()
                        );
                        let selected = match self.settings.language {
                            Language::System => automatic.clone(),
                            other => other.native_name().to_owned(),
                        };
                        let combo = egui::ComboBox::from_id_salt("settings-language")
                            .selected_text(theme::mono(selected).color(p.ink))
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.settings.language,
                                    Language::System,
                                    &automatic,
                                );
                                for language in Language::ALL {
                                    ui.selectable_value(
                                        &mut self.settings.language,
                                        language,
                                        language.native_name(),
                                    );
                                }
                            });
                        combo.response.labelled_by(label.id);
                    });
                    ui.label(
                        theme::body(
                            t!(lang, "Changes preview immediately; Save settings persists them."),
                        )
                        .color(p.muted)
                        .size(13.0),
                    );
                });
                ui.add_space(10.0);

                theme::panel_frame(ui).show(ui, |ui| {
                    ui.set_min_width(form_width);
                    ui.set_max_width(form_width);
                    ui.label(theme::display(t!(lang, "Folders"), 19.0).color(p.ink));
                    theme::hairline(ui);
                    let output_label =
                        ui.label(theme::mono(t!(lang, "Output folder")).color(p.muted).size(12.0));
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 92.0).max(140.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.output_path)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("/path/to/output")
                                .desired_width(width),
                        )
                        .labelled_by(output_label.id);
                        if ui
                            .add(theme::ghost_button(p, t!(lang, "Browse")))
                            .on_hover_text(t!(lang, "Choose the output folder"))
                            .clicked()
                        {
                            if let Some(folder) = dialogs::pick_folder(t!(lang, "Choose the output folder")) {
                                self.output_path = folder.display().to_string();
                            }
                        }
                    });
                    ui.add_space(4.0);
                    let export_label =
                        ui.label(theme::mono(t!(lang, "Export folder")).color(p.muted).size(12.0));
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 92.0).max(140.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.export_path)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("/media/usb or /path/to/export")
                                .desired_width(width),
                        )
                        .labelled_by(export_label.id);
                        if ui
                            .add(theme::ghost_button(p, t!(lang, "Browse")))
                            .on_hover_text(t!(lang, "Choose the export folder"))
                            .clicked()
                        {
                            if let Some(folder) = dialogs::pick_folder(t!(lang, "Choose the export folder")) {
                                self.export_path = folder.display().to_string();
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(theme::mono(t!(lang, "Data root")).color(p.muted).size(12.0));
                        ui.add(
                            egui::Label::new(
                                theme::mono(root.display().to_string())
                                    .color(p.muted)
                                    .size(12.0),
                            )
                            .truncate(),
                        )
                        .on_hover_text(t!(lang, "Change it with --data-dir or AUREA_STUDIO_HOME"));
                    });
                });
                ui.add_space(10.0);

                theme::panel_frame(ui).show(ui, |ui| {
                    ui.set_min_width(form_width);
                    ui.set_max_width(form_width);
                    ui.label(theme::display(t!(lang, "Defaults"), 19.0).color(p.ink));
                    theme::hairline(ui);
                    ui.horizontal(|ui| {
                        let label = ui.label(theme::mono(t!(lang, "Voice")).color(p.muted).size(12.0));
                        if installed.is_empty() {
                            ui.label(
                                theme::body(t!(lang, "Install a Piper voice in the Casting tab first."))
                                    .color(p.muted),
                            );
                        } else {
                            if self.voice_index >= installed.len() {
                                self.voice_index = 0;
                            }
                            let combo = egui::ComboBox::from_id_salt("settings-voice")
                                .selected_text(theme::mono(&installed[self.voice_index].id))
                                .width(230.0)
                                .show_ui(ui, |ui| {
                                    for (index, voice) in installed.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.voice_index,
                                            index,
                                            &voice.id,
                                        );
                                    }
                                });
                            combo.response.labelled_by(label.id);
                        }
                    });
                    ui.add(
                        egui::Slider::new(&mut self.speed, 0.5..=2.0)
                            .text(t!(lang, "Speed"))
                            .max_decimals(2)
                            .trailing_fill(true),
                    );
                    ui.checkbox(
                        &mut self.settings.keep_temp,
                        t!(lang, "Keep per-chapter cache after each conversion"),
                    )
                    .on_hover_text(t!(lang, "Reuse unchanged chapters when editing and re-rendering"));
                    let background_label =
                        ui.label(theme::mono(t!(lang, "Background audio")).color(p.muted).size(12.0));
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 92.0).max(140.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.background_path)
                                .font(egui::TextStyle::Monospace)
                                .hint_text("/path/to/ambient.ogg (optional)")
                                .desired_width(width),
                        )
                        .labelled_by(background_label.id);
                        if ui
                            .add(theme::ghost_button(p, t!(lang, "Browse")))
                            .on_hover_text(t!(lang, "Choose the background audio file"))
                            .clicked()
                        {
                            if let Some(file) = dialogs::pick_audio(
                                t!(lang, "Choose the background audio file"),
                                t!(lang, "Audio"),
                            ) {
                                self.background_path = file.display().to_string();
                            }
                        }
                    });
                    ui.add(
                        egui::Slider::new(&mut self.settings.background_volume, 0.0..=1.0)
                            .text(t!(lang, "Volume"))
                            .max_decimals(2)
                            .trailing_fill(true),
                    );
                });
                ui.add_space(10.0);

                theme::panel_frame(ui).show(ui, |ui| {
                    ui.set_min_width(form_width);
                    ui.set_max_width(form_width);
                    ui.label(theme::display(t!(lang, "Updates"), 19.0).color(p.ink));
                    theme::hairline(ui);
                    ui.label(
                        theme::body(tf!(
                            lang,
                            "Aurea Studio {}. Releases come from GitHub and are verified with SHA256SUMS before installing.",
                            env!("CARGO_PKG_VERSION")
                        ))
                        .color(p.muted)
                        .size(13.0),
                    );
                    if let Some(task) = &task {
                        if task.running {
                            ui.add_space(4.0);
                            theme::segmented_meter(
                                ui,
                                task.fraction,
                                ui.available_width(),
                                24,
                                p.accent,
                                p.surface_high,
                            );
                            ui.label(
                                theme::mono(task.message.clone()).color(p.muted).size(12.0),
                            );
                        }
                    }
                    if let Some(info) = &update_info {
                        ui.add_space(4.0);
                        if info.available {
                            ui.label(
                                theme::body(tf!(
                                    lang,
                                    "Version {} is available (running {}).",
                                    info.latest,
                                    info.current
                                ))
                                .color(p.ink),
                            );
                        } else {
                            ui.label(
                                theme::body(tf!(
                                    lang,
                                    "You are on the latest version ({}).",
                                    info.current
                                ))
                                .color(p.muted),
                            );
                        }
                    }
                    if let Some(version) = &update_installed {
                        ui.add_space(4.0);
                        ui.label(
                            theme::body(tf!(
                                lang,
                                "Version {} installed. Restart Aurea Studio to use it.",
                                version
                            ))
                            .color(p.success),
                        );
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !busy,
                                theme::primary_button(p, t!(lang, "Check for updates")),
                            )
                            .on_hover_text(t!(lang, "Compare with the latest GitHub release"))
                            .clicked()
                        {
                            self.apply(Action::CheckUpdate);
                        }
                        if let Some(info) = &update_info {
                            if info.available {
                                let info = info.clone();
                                if ui
                                    .add_enabled(
                                        !busy,
                                        theme::ghost_button(
                                            p,
                                            tf!(lang, "Install {}", info.latest),
                                        ),
                                    )
                                    .on_hover_text(
                                        t!(lang, "Download, verify and install the release automatically"),
                                    )
                                    .clicked()
                                {
                                    self.apply(Action::InstallUpdate(info));
                                }
                            }
                        }
                        if update_installed.is_some()
                            && ui
                                .add(theme::ghost_button(p, t!(lang, "Restart now")))
                                .on_hover_text(t!(lang, "Relaunch Aurea Studio with the updated version"))
                                .clicked()
                        {
                            let root = self.model.workspace.root().to_path_buf();
                            let executable = std::env::var_os("APPIMAGE")
                                .filter(|value| !value.is_empty())
                                .map(PathBuf::from)
                                .or_else(|| current_executable().ok());
                            match executable {
                                Some(executable) => match std::process::Command::new(executable)
                                    .arg("--data-dir")
                                    .arg(&root)
                                    .arg("ui")
                                    .spawn()
                                {
                                    Ok(_) => ui
                                        .ctx()
                                        .send_viewport_cmd(egui::ViewportCommand::Close),
                                    Err(error) => {
                                        self.model.status = tf!(
                                            lang,
                                            "Cannot restart Aurea Studio: {}",
                                            error
                                        );
                                    }
                                },
                                None => {
                                    self.model.status =
                                        t!(lang, "Cannot locate the executable to restart").to_owned();
                                }
                            }
                        }
                    });
                });
            });
    }

    fn apply_appearance(&mut self, context: &egui::Context) {
        self.lang = self.settings.language.resolved();
        let dark = match self.settings.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => context.system_theme() == Some(egui::Theme::Dark),
        };
        if self.applied_theme != self.settings.theme
            || self.applied_dark != Some(dark)
            || self.applied_style != self.settings.style
            || self.applied_palette != self.settings.palette
        {
            theme::apply(context, dark, self.settings.style, self.settings.palette);
            self.applied_theme = self.settings.theme;
            self.applied_dark = Some(dark);
            self.applied_style = self.settings.style;
            self.applied_palette = self.settings.palette;
        }
    }

    fn jobs(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let p = theme::current(ui);
        let jobs = self.model.jobs.clone();
        let books = self.model.books.clone();
        let active = self
            .convert
            .as_ref()
            .map(|handle| handle.snapshot())
            .filter(|state| state.running);
        let active_book = self.convert_book.clone();
        let queued: Vec<QueuedConversion> = self.queued.iter().cloned().collect();
        let pending_remove = self.pending_job_remove.clone();
        let mut action: Option<Action> = None;
        let mut go_library = false;
        let meta = match jobs.len() {
            1 => t!(lang, "1 run").to_owned(),
            count => tf!(lang, "{} runs", count),
        };
        screen_header(ui, t!(lang, "Press log"), &meta);
        ui.label(
            theme::body(t!(
                lang,
                "Resumable runs: the last completed chapter stays cached."
            ))
            .color(p.muted),
        );
        ui.add_space(8.0);
        let content_height = ui.available_height().max(220.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("press-log-scroll")
            .max_height(content_height)
            .show(ui, |ui| {
                if active.is_some() || !queued.is_empty() {
                    theme::panel_frame(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(theme::display(t!(lang, "Press queue"), 20.0).color(p.ink));
                        theme::hairline(ui);
                        if let Some(state) = &active {
                            let title = active_book
                                .as_ref()
                                .and_then(|id| books.iter().find(|book| &book.id == id))
                                .map(|book| book.title.clone())
                                .unwrap_or_else(|| {
                                    active_book
                                        .as_ref()
                                        .map(|id| id.to_string())
                                        .unwrap_or_default()
                                });
                            ui.horizontal(|ui| {
                                theme::state_dot(ui, p.accent);
                                ui.label(theme::display(title, 17.0).color(p.ink));
                                ui.label(
                                    theme::mono(t!(lang, "Conversion running"))
                                        .color(p.accent_ink)
                                        .size(12.0),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(theme::ghost_button(p, t!(lang, "Pause")))
                                            .clicked()
                                        {
                                            action = Some(Action::Pause);
                                        }
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    theme::mono(format!(
                                        "{:>3}%",
                                        (state.fraction * 100.0).round()
                                    ))
                                    .color(p.ink)
                                    .size(12.0),
                                );
                                theme::segmented_meter(
                                    ui,
                                    state.fraction,
                                    180.0,
                                    16,
                                    p.accent,
                                    p.outline,
                                );
                                ui.add(
                                    egui::Label::new(
                                        theme::mono(state.message.clone())
                                            .color(p.muted)
                                            .size(12.0),
                                    )
                                    .truncate(),
                                );
                            });
                            theme::hairline(ui);
                        }
                        for (index, job) in queued.iter().enumerate() {
                            let title = books
                                .iter()
                                .find(|book| book.id == job.book_id)
                                .map(|book| book.title.clone())
                                .unwrap_or_else(|| job.book_id.to_string());
                            ui.horizontal(|ui| {
                                ui.label(
                                    theme::mono(format!("{:02}", index + 1))
                                        .color(p.muted)
                                        .size(12.0),
                                );
                                ui.vertical(|ui| {
                                    ui.label(theme::display(title, 16.0).color(p.ink));
                                    ui.label(
                                        theme::mono(format!(
                                            "{} · {:.2}x",
                                            job.voice.as_deref().unwrap_or("-"),
                                            job.speed
                                        ))
                                        .color(p.muted)
                                        .size(12.0),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(theme::ghost_button(
                                                p,
                                                t!(lang, "Remove from queue"),
                                            ))
                                            .clicked()
                                        {
                                            action =
                                                Some(Action::CancelQueued(job.book_id.clone()));
                                        }
                                    },
                                );
                            });
                            theme::hairline(ui);
                        }
                    });
                    ui.add_space(8.0);
                }
                if jobs.is_empty() {
                    if active.is_none() && queued.is_empty() {
                        theme::panel_frame(ui).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(theme::display(t!(lang, "No presses yet"), 24.0).color(p.ink));
                            ui.label(
                                theme::body(t!(
                                    lang,
                                    "Convert a book from the Library and its run will appear here."
                                ))
                                .color(p.muted),
                            );
                            if ui
                                .add(theme::primary_button(p, t!(lang, "Go to library")))
                                .clicked()
                            {
                                go_library = true;
                            }
                        });
                    }
                } else {
                    theme::panel_frame(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for (index, job) in jobs.iter().enumerate() {
                            let title = books
                                .iter()
                                .find(|book| book.id == job.book_id)
                                .map(|book| book.title.clone())
                                .unwrap_or_else(|| job.book_id.to_string());
                            let (status_label, status_color) = match job.status {
                                aurea_core::JobStatus::Completed => {
                                    (t!(lang, "Completed"), p.success)
                                }
                                aurea_core::JobStatus::Failed => (t!(lang, "Failed"), p.error),
                                aurea_core::JobStatus::Paused => (t!(lang, "Paused"), p.warning),
                                aurea_core::JobStatus::Queued => (t!(lang, "Queued"), p.primary),
                                aurea_core::JobStatus::Running => (t!(lang, "Running"), p.primary),
                                aurea_core::JobStatus::Cancelled => {
                                    (t!(lang, "Cancelled"), p.muted)
                                }
                            };
                            let short = job.id.to_string();
                            let short = short.get(..8).unwrap_or(&short).to_owned();
                            let pending = pending_remove.as_deref() == Some(job.id.as_str());
                            let running_here =
                                active.is_some() && active_book.as_ref() == Some(&job.book_id);
                            ui.horizontal(|ui| {
                                ui.label(
                                    theme::mono(format!("{:02}", index + 1))
                                        .color(p.muted)
                                        .size(12.0),
                                );
                                theme::state_dot(ui, status_color);
                                ui.vertical(|ui| {
                                    ui.label(theme::display(title, 18.0).color(p.ink));
                                    ui.label(
                                        theme::mono(format!(
                                            "{} · {} · {:.2}x",
                                            job.voice_id, short, job.speed
                                        ))
                                        .color(p.muted)
                                        .size(12.0),
                                    )
                                    .on_hover_text(tf!(lang, "Job {}", job.id));
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            theme::mono(status_label)
                                                .color(status_color)
                                                .size(12.0),
                                        );
                                        ui.label(
                                            theme::mono(format!(
                                                "{}%",
                                                (job.progress * 100.0).round()
                                            ))
                                            .color(p.muted)
                                            .size(12.0),
                                        );
                                        theme::segmented_meter(
                                            ui,
                                            job.progress,
                                            140.0,
                                            14,
                                            status_color,
                                            p.surface_high,
                                        );
                                    },
                                );
                            });
                            if let Some(error) = &job.error {
                                ui.add(
                                    egui::Label::new(
                                        theme::mono(error.clone()).color(p.accent_ink).size(12.0),
                                    )
                                    .truncate(),
                                );
                            }
                            if running_here {
                                ui.label(
                                    theme::mono(t!(lang, "Conversion running"))
                                        .color(p.accent_ink)
                                        .size(12.0),
                                );
                            } else if pending {
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(theme::accent_button(p, t!(lang, "Remove")))
                                        .clicked()
                                    {
                                        action = Some(Action::RemoveJob(job.id.to_string()));
                                    }
                                    if ui.add(theme::ghost_button(p, t!(lang, "Cancel"))).clicked()
                                    {
                                        action = Some(Action::CancelRemoveJob);
                                    }
                                });
                                ui.label(
                                    theme::body(tf!(
                                        lang,
                                        "Remove run {} from the press log?",
                                        short
                                    ))
                                    .color(p.accent_ink)
                                    .size(12.0),
                                );
                            } else {
                                ui.horizontal(|ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            match job.status {
                                                aurea_core::JobStatus::Paused
                                                | aurea_core::JobStatus::Failed => {
                                                    let label = if job.status
                                                        == aurea_core::JobStatus::Paused
                                                    {
                                                        t!(lang, "Resume")
                                                    } else {
                                                        t!(lang, "Retry")
                                                    };
                                                    if ui
                                                        .add(theme::accent_button(p, label))
                                                        .clicked()
                                                    {
                                                        action = Some(Action::ResumeJob(
                                                            job.id.to_string(),
                                                        ));
                                                    }
                                                }
                                                _ => {}
                                            }
                                            if job.output_dir.is_dir()
                                                && ui
                                                    .add(theme::ghost_button(
                                                        p,
                                                        t!(lang, "Open folder"),
                                                    ))
                                                    .clicked()
                                            {
                                                action = Some(Action::OpenOutput(
                                                    job.output_dir.clone(),
                                                ));
                                            }
                                            if job.status != aurea_core::JobStatus::Running
                                                && ui
                                                    .add(theme::ghost_button(p, t!(lang, "Remove")))
                                                    .clicked()
                                            {
                                                action =
                                                    Some(Action::AskRemoveJob(job.id.to_string()));
                                            }
                                        },
                                    );
                                });
                            }
                            theme::hairline(ui);
                        }
                    });
                }
            });
        if go_library {
            self.tab = Tab::Library;
        }
        if let Some(action) = action {
            self.apply(action);
        }
    }
}

fn screen_header(ui: &mut egui::Ui, title: &str, meta: &str) {
    let p = theme::current(ui);
    ui.horizontal(|ui| {
        ui.label(theme::display(title, 30.0).color(p.ink));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(theme::mono(meta).color(p.muted).size(12.0));
        });
    });
    ui.add_space(2.0);
    theme::rule(ui);
    ui.add_space(4.0);
}

fn empty_press_art(ui: &mut egui::Ui, p: &theme::Palette, lang: Language) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(250.0, 180.0), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    let face =
        egui::Rect::from_min_size(rect.min + egui::vec2(34.0, 8.0), egui::vec2(150.0, 164.0));
    painter.rect_filled(
        egui::Rect::from_min_size(face.min + egui::vec2(5.0, 5.0), face.size()),
        0.0,
        p.accent,
    );
    painter.rect_filled(face, 0.0, p.inverse_bg);
    painter.rect_stroke(
        face,
        0.0,
        egui::Stroke::new(1.5, p.border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        face.min + egui::vec2(14.0, 14.0),
        egui::Align2::LEFT_TOP,
        "áurea",
        egui::FontId::new(10.0, theme::mono_family()),
        p.inverse_muted,
    );
    painter.text(
        face.min + egui::vec2(14.0, 44.0),
        egui::Align2::LEFT_TOP,
        t!(lang, "Untitled\npress run"),
        egui::FontId::new(24.0, theme::heading_family()),
        p.inverse_ink,
    );
    for line in 0..7 {
        let height = 8.0 + ((line * 13) % 28) as f32;
        let bar = egui::Rect::from_min_size(
            egui::pos2(
                face.left() + 14.0 + line as f32 * 17.0,
                face.bottom() - 18.0 - height,
            ),
            egui::vec2(9.0, height),
        );
        painter.rect_filled(bar, 0.0, p.accent);
    }
}

fn draw_waveform(ui: &mut egui::Ui, p: &theme::Palette, waveform: &Waveform, lang: Language) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 86.0), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, p.surface_low);
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, p.outline),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.min + egui::vec2(8.0, 5.0),
        egui::Align2::LEFT_TOP,
        tf!(
            lang,
            "Peak waveform · {} bars · {} min",
            waveform.buckets.len(),
            format!("{:.1}", waveform.duration_ms as f64 / 60_000.0)
        ),
        egui::FontId::new(12.0, theme::mono_family()),
        p.muted,
    );
    let bar_area = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, rect.top() + 20.0),
        egui::pos2(rect.right() - 1.0, rect.bottom() - 2.0),
    );
    let baseline_y = bar_area.center().y;
    painter.hline(
        bar_area.x_range(),
        baseline_y,
        egui::Stroke::new(1.0, p.outline),
    );
    let bars = waveform.buckets.len().max(1);
    let width = bar_area.width() / bars as f32;
    for (position, peak) in waveform.buckets.iter().enumerate() {
        let amplitude = (bar_area.height() * 0.46 * f32::from(*peak) / 255.0).max(1.5);
        let left = bar_area.left() + position as f32 * width;
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(left, baseline_y - amplitude),
                egui::pos2(left + (width * 0.64).max(1.0), baseline_y + amplitude),
            ),
            0.0,
            p.primary,
        );
    }
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.icon_sent {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(
                    app_icon(),
                ))));
            self.icon_sent = true;
        }
        self.render(ui);
    }
}

impl StudioApp {
    fn render(&mut self, ui: &mut egui::Ui) {
        self.apply_appearance(ui.ctx());
        let lang = self.lang;
        self.poll_conversion(ui.ctx());
        self.poll_tasks(ui.ctx());

        let dropped: Vec<PathBuf> = ui.ctx().input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            self.tab = Tab::Library;
            self.apply(Action::Import(path));
        }
        let hovering_files = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
        if hovering_files {
            let p = theme::current(ui);
            egui::Area::new(egui::Id::unique("aurea-drop-overlay"))
                .order(egui::Order::Foreground)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(p.primary)
                        .stroke(Stroke::new(2.0, p.border))
                        .inner_margin(egui::Margin::symmetric(28, 18))
                        .show(ui, |ui| {
                            ui.label(
                                theme::display(t!(lang, "Drop to import"), 30.0)
                                    .color(p.on_primary),
                            );
                            ui.label(
                                theme::mono(t!(lang, "EPUB or PDF"))
                                    .color(p.on_primary)
                                    .size(12.0),
                            );
                        });
                });
        }

        let p = theme::current(ui);
        egui::Panel::top("aurea-header")
            .frame(
                egui::Frame::new()
                    .fill(p.paper)
                    .inner_margin(egui::Margin::symmetric(24, 8))
                    .stroke(Stroke::new(2.0, p.border)),
            )
            .show(ui, |ui| {
                self.header(ui);
            });
        egui::CentralPanel::default()
            .frame(theme::page_frame(p))
            .show(ui, |ui| match self.tab {
                Tab::Library => self.library(ui),
                Tab::Voices => self.voices(ui),
                Tab::Jobs => self.jobs(ui),
                Tab::Settings => self.settings(ui),
            });
        self.editor_window(ui.ctx());
    }

    fn editor_window(&mut self, context: &egui::Context) {
        let lang = self.lang;
        if !self.editor.open {
            return;
        }
        let Some(book_id) = self.editor.book_id().cloned() else {
            self.editor.open = false;
            return;
        };
        let Some(book) = self
            .model
            .books
            .iter()
            .find(|book| book.id == book_id)
            .cloned()
        else {
            self.editor.open = false;
            return;
        };
        let workspace = self.model.workspace.clone();
        let mut open = self.editor.open;
        let mut event = None;
        let p = theme::current_ui(context);
        egui::Window::new(tf!(lang, "Proofing desk · {}", book.title))
            .open(&mut open)
            .default_size([980.0, 640.0])
            .min_size([680.0, 440.0])
            .resizable(true)
            .collapsible(false)
            .frame(theme::window_frame(context, p))
            .show(context, |ui| {
                event = self.editor.show(ui, &workspace, &book, lang);
            });
        self.editor.open = open;
        match event {
            Some(EditorEvent::Saved) => {
                self.model.status =
                    t!(lang, "Text saved; unchanged chapters will be reused").to_owned();
                if let Err(error) = self.model.refresh() {
                    self.model.status = error.to_string();
                }
            }
            Some(EditorEvent::Reconvert) => {
                self.apply(Action::Convert {
                    book_id: book.id.to_string(),
                    voice: self
                        .model
                        .voices
                        .get(self.voice_index)
                        .map(|voice| voice.id.clone()),
                    speed: self.speed,
                    output_dir: self.settings.effective_output_dir(&self.model.workspace),
                    keep_temp: self.settings.keep_temp,
                    force: true,
                });
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod visual_tests;
