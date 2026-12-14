use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;
use eframe::egui::Stroke;

use aurea_core::{Book, CoreError};
use aurea_pipeline::waveform::Waveform;
use aurea_pipeline::{Settings, Theme, Workspace};
use aurea_tts::VoiceInfo;

use aurea_voices::{CatalogEntry, VoiceCatalog};

use aurea_pipeline::audiobook::AudioFormat;

use crate::convert::{start, ConvertHandle};
use crate::downloads::{
    start_catalog, start_export, start_piper_install, start_voice_download, start_waveform,
    TaskHandle, TaskOutcome,
};
use crate::editor::{ChapterEditor, EditorEvent};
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
            theme::install_fonts(&context.egui_ctx);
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
    InstallVoice(PathBuf),
    Convert {
        book_id: String,
        voice: Option<String>,
        speed: f32,
        output_dir: PathBuf,
        keep_temp: bool,
        force: bool,
    },
    Cancel,
    OpenOutput(PathBuf),
    LoadCatalog {
        refresh: bool,
    },
    DownloadVoice(CatalogEntry),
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

struct StudioApp {
    model: UiModel,
    tab: Tab,
    selected: usize,
    import_path: String,
    voice_path: String,
    voice_index: usize,
    speed: f32,
    convert: Option<ConvertHandle>,
    conversion_reported: bool,
    catalog: Option<VoiceCatalog>,
    catalog_task: Option<TaskHandle>,
    catalog_search: String,
    catalog_reported: bool,
    export_path: String,
    export_android: bool,
    export_format: Option<AudioFormat>,
    background_path: String,
    output_path: String,
    waveform: Option<(String, Waveform)>,
    editor: ChapterEditor,
    settings: Settings,
    applied_theme: Theme,
    applied_dark: Option<bool>,
    applied_scale: f32,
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
        if let Err(error) = model.refresh() {
            model.status = format!("Cannot open the library: {error}");
        }
        let settings = model
            .workspace
            .open_store_read_only()
            .ok()
            .and_then(|store| Settings::load(&store).ok())
            .unwrap_or_default();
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
            import_path: String::new(),
            voice_path: String::new(),
            voice_index,
            speed,
            convert: None,
            conversion_reported: false,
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
            applied_theme: Theme::System,
            applied_dark: None,
            applied_scale: 1.0,
            icon_sent: false,
            catalog: None,
            catalog_task: None,
            catalog_search: String::new(),
            catalog_reported: false,
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::EditText { book_id } => {
                let Some(book) = self
                    .model
                    .books
                    .iter()
                    .find(|book| book.id.as_str() == book_id)
                    .cloned()
                else {
                    self.model.status = "Select a book first".to_owned();
                    return;
                };
                self.editor.open(&self.model.workspace, &book);
            }
            Action::Refresh => match self.model.refresh() {
                Ok(()) => self.model.status = "Library refreshed".to_owned(),
                Err(error) => self.model.status = error.to_string(),
            },
            Action::Import(path) => {
                if path.as_os_str().is_empty() {
                    self.model.status = "Type the path to an EPUB or PDF file first".to_owned();
                    return;
                }
                match self.model.import(&path) {
                    Ok(summary) => {
                        self.model.status = format!(
                            "Imported {}: {} chapters, {} sentences",
                            summary.book.title, summary.chapters, summary.sentences
                        );
                        self.selected = 0;
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
            }
            Action::InstallVoice(path) => {
                if path.as_os_str().is_empty() {
                    self.model.status = "Type the path to a voice folder first".to_owned();
                    return;
                }
                match self.model.install_voice(&path) {
                    Ok(voice) => {
                        self.model.status = format!(
                            "Installed {} ({} · {})",
                            voice.id, voice.language, voice.quality
                        );
                        self.voice_index = 0;
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
            }
            Action::Convert {
                book_id,
                voice,
                speed,
                output_dir,
                keep_temp,
                force,
            } => {
                if self
                    .convert
                    .as_ref()
                    .is_some_and(|handle| handle.snapshot().running)
                {
                    return;
                }
                let handle = start(
                    self.model.workspace.clone(),
                    aurea_core::Id::from(book_id),
                    voice,
                    speed,
                    output_dir,
                    keep_temp,
                    force,
                    self.settings.background_audio.clone(),
                    self.settings.background_volume,
                );
                self.convert = Some(handle);
                self.conversion_reported = false;
            }
            Action::Cancel => {
                if let Some(handle) = &self.convert {
                    handle.cancel();
                }
            }
            Action::OpenOutput(path) => {
                if let Err(error) = open_path(&path) {
                    self.model.status = format!("Cannot open {}: {error}", path.display());
                }
            }
            Action::LoadCatalog { refresh } => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_catalog(self.model.workspace.clone(), refresh));
                }
            }
            Action::DownloadVoice(entry) => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task =
                        Some(start_voice_download(self.model.workspace.clone(), entry));
                }
            }
            Action::InstallPiper => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task =
                        Some(start_piper_install(self.model.workspace.clone(), false));
                }
            }
            Action::Waveform { book_id, refresh } => {
                if self.catalog_task.is_none() {
                    self.catalog_reported = false;
                    self.catalog_task = Some(start_waveform(
                        self.model.workspace.clone(),
                        aurea_core::Id::from(book_id),
                        refresh,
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
                    self.model.status = "Choose an export folder first".to_owned();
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
                        self.model.status = "Settings saved".to_owned();
                        self.speed = self.settings.default_speed;
                    }
                    Err(error) => self.model.status = error.to_string(),
                }
            }
        }
    }

    fn poll_conversion(&mut self, context: &egui::Context) {
        let Some(handle) = &self.convert else {
            return;
        };
        let state = handle.snapshot();
        if state.running {
            context.request_repaint_after(Duration::from_millis(250));
        } else if !self.conversion_reported {
            self.conversion_reported = true;
            self.model.status = state.message.clone();
            if state.outcome.as_ref().is_some_and(Result::is_ok) {
                if let Err(error) = self.model.refresh() {
                    self.model.status = error.to_string();
                }
            }
        }
    }

    fn poll_tasks(&mut self, context: &egui::Context) {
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
                self.model.status = format!("Catalog loaded: {} voices", catalog.entries.len());
                self.catalog = Some(catalog);
            }
            Some(Ok(TaskOutcome::Voice(voice))) => {
                self.model.status = format!(
                    "Downloaded {} ({} · {})",
                    voice.id, voice.language, voice.quality
                );
                self.voice_index = 0;
                if let Err(error) = self.model.refresh() {
                    self.model.status = error.to_string();
                }
            }
            Some(Ok(TaskOutcome::Piper(binary))) => {
                self.model.status = format!("Piper installed at {}", binary.display());
            }
            Some(Ok(TaskOutcome::Export(summary))) => {
                self.model.status = format!(
                    "Exported to {}{}",
                    summary.folder.display(),
                    summary
                        .zip
                        .as_ref()
                        .map(|zip| format!(" and {}", zip.display()))
                        .unwrap_or_default()
                );
            }
            Some(Ok(TaskOutcome::Audiobook(summary))) => {
                self.model.status = format!(
                    "Exported {} to {}",
                    summary.format.label(),
                    summary.path.display()
                );
            }
            Some(Ok(TaskOutcome::Waveform { book_id, waveform })) => {
                self.model.status = format!(
                    "Waveform: {} bars, {:.1} min",
                    waveform.buckets.len(),
                    waveform.duration_ms as f64 / 60_000.0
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
        if ui.add(theme::nav_chip(p, self.tab == tab, label)).clicked() {
            self.tab = tab;
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let p = theme::current(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(theme::display("áurea", 30.0).color(p.ink));
            ui.label(theme::display(".", 30.0).color(p.terracotta));
            ui.add_space(20.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            self.nav_button(ui, Tab::Library, "LIBRARY");
            self.nav_button(ui, Tab::Voices, "VOICES");
            self.nav_button(ui, Tab::Jobs, "JOBS");
            self.nav_button(ui, Tab::Settings, "SETTINGS");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(theme::ghost_button(p, "REFRESH"))
                    .on_hover_text("Reload the library, voices and jobs")
                    .clicked()
                {
                    self.apply(Action::Refresh);
                }
            });
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let p = theme::current(ui);
        let state = self
            .convert
            .as_ref()
            .map(|handle| handle.snapshot())
            .filter(|state| state.running || state.outcome.is_some());
        if let Some(state) = state {
            ui.horizontal(|ui| {
                if state.running {
                    ui.spinner();
                    ui.add(
                        egui::ProgressBar::new(state.fraction)
                            .fill(p.terracotta)
                            .desired_width(260.0)
                            .show_percentage(),
                    );
                    if ui.add(theme::ghost_button(p, "CANCEL")).clicked() {
                        self.apply(Action::Cancel);
                    }
                } else if let Some(outcome) = &state.outcome {
                    match outcome {
                        Ok(outcome) => {
                            theme::dot(ui, p.success);
                            ui.label(
                                theme::mono(format!(
                                    "DONE · {} CHAPTERS · {:.1} MIN",
                                    outcome.chapters,
                                    outcome.duration_ms as f64 / 60_000.0
                                ))
                                .color(p.success),
                            );
                            if ui.add(theme::ghost_button(p, "OPEN FOLDER")).clicked() {
                                self.apply(Action::OpenOutput(outcome.output_dir.clone()));
                            }
                        }
                        Err(message) => {
                            theme::dot(ui, p.error);
                            ui.label(theme::mono(message.clone()).color(p.error));
                        }
                    }
                }
                ui.label(theme::mono(state.message.clone()).color(p.muted));
            });
        } else {
            ui.horizontal(|ui| {
                theme::dot(
                    ui,
                    if self.model.status.to_lowercase().contains("error") {
                        p.error
                    } else {
                        p.success
                    },
                );
                let status = if self.model.status.trim().is_empty() {
                    "READY · LOCAL LIBRARY"
                } else {
                    self.model.status.as_str()
                };
                ui.label(theme::mono(status).color(p.muted));
            });
        }
    }

    fn library(&mut self, ui: &mut egui::Ui) {
        let p = theme::current(ui);
        let books = self.model.books.clone();
        let voices = self.model.voices.clone();
        if self.selected >= books.len() {
            self.selected = 0;
        }
        let running = self
            .convert
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(theme::stamp("LIBRARY").color(p.terracotta));
                let count = match books.len() {
                    1 => "1 book".to_owned(),
                    count => format!("{count} books"),
                };
                ui.label(theme::display(count, 26.0).color(p.ink));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(theme::accent_button(p, "IMPORT"))
                    .on_hover_text("Import the EPUB or PDF path on the left")
                    .clicked()
                {
                    self.apply(Action::Import(PathBuf::from(self.import_path.trim())));
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.import_path)
                        .hint_text("/path/to/book.epub or book.pdf")
                        .desired_width(300.0),
                );
            });
        });
        ui.add_space(8.0);

        let list_height = (books.len() as f32 * 74.0 + 60.0)
            .clamp(120.0, 520.0)
            .min(ui.available_height().max(120.0));
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(300.0, list_height),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    theme::card_frame(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(theme::stamp("BOOKS").color(p.muted));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.label(theme::mono(books.len().to_string()).color(p.muted)),
                            );
                        });
                        ui.add_space(2.0);
                        if books.is_empty() {
                            ui.label(
                                theme::body("No books yet. Import an EPUB or PDF to begin.")
                                    .color(p.muted),
                            );
                            return;
                        }
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height((list_height - 56.0).max(60.0))
                            .show(ui, |ui| {
                                for (index, book) in books.iter().enumerate() {
                                    if self.book_card(ui, book, self.selected == index) {
                                        self.selected = index;
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                    });
                },
            );
            ui.add_space(12.0);
            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(book) = books.get(self.selected) {
                            self.book_detail(ui, book, &voices, running);
                        } else {
                            theme::flat_card_frame(ui).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    theme::body("Import a book to see its details.").color(p.muted),
                                );
                            });
                        }
                    });
            });
        });
    }
    fn book_card(&self, ui: &mut egui::Ui, book: &Book, selected: bool) -> bool {
        let p = theme::current(ui);
        let frame = egui::Frame::new()
            .fill(if selected { p.green } else { p.surface_low })
            .stroke(egui::Stroke::new(
                if selected { 1.5 } else { 1.0 },
                if selected { p.border } else { p.outline },
            ))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(9, 8));
        let response = frame
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(36.0, 48.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 5.0, p.paper);
                    ui.painter().rect_stroke(
                        rect,
                        5.0,
                        egui::Stroke::new(1.0, p.border),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(letter) = book.title.chars().next() {
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            letter.to_uppercase().to_string(),
                            egui::FontId::new(20.0, theme::heading_family()),
                            p.terracotta,
                        );
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(theme::display(book.title.clone(), 15.0).color(if selected {
                            p.on_green
                        } else {
                            p.ink
                        }));
                        ui.label(
                            theme::italic(
                                book.author
                                    .clone()
                                    .unwrap_or_else(|| "Unknown author".to_owned()),
                            )
                            .color(if selected { p.on_green } else { p.muted })
                            .size(11.0),
                        );
                        ui.label(
                            theme::mono(book.language.clone().unwrap_or_else(|| "und".to_owned()))
                                .color(if selected { p.on_green } else { p.terracotta })
                                .size(9.0),
                        );
                    });
                });
            })
            .response;
        response.interact(egui::Sense::click()).clicked()
    }

    fn book_detail(&mut self, ui: &mut egui::Ui, book: &Book, voices: &[VoiceInfo], running: bool) {
        let p = theme::current(ui);
        let busy = self
            .catalog_task
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running);
        let has_bundle = self.model.jobs.iter().any(|job| {
            job.book_id == book.id
                && job.status == aurea_core::JobStatus::Completed
                && job.output_dir.join("book.opus").is_file()
        });
        let source_name = book
            .source_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("source file");
        let language = book.language.as_deref().unwrap_or("und");

        theme::card_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(theme::stamp("BOOK").color(p.terracotta));
                    ui.label(theme::display(book.title.clone(), 26.0).color(p.ink));
                    ui.label(
                        theme::italic(
                            book.author
                                .clone()
                                .unwrap_or_else(|| "Unknown author".to_owned()),
                        )
                        .color(p.muted),
                    );
                    ui.label(theme::mono(format!("{language} · {source_name}")).color(p.muted))
                        .on_hover_text(book.source_path.display().to_string());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(theme::ghost_button(p, "EDIT TEXT"))
                        .on_hover_text(
                            "Edit chapter titles and sentences without changing the source",
                        )
                        .clicked()
                    {
                        self.apply(Action::EditText {
                            book_id: book.id.to_string(),
                        });
                    }
                });
            });
            ui.add_space(2.0);
            ui.separator();
            ui.add_space(2.0);

            ui.horizontal(|ui| {
                ui.label(theme::stamp("CONVERT").color(p.terracotta));
                ui.label(theme::mono("VOICE · SPEED").color(p.muted));
            });
            if voices.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(theme::body("Install a Piper voice first.").color(p.muted));
                    if ui.add(theme::ghost_button(p, "OPEN VOICES")).clicked() {
                        self.tab = Tab::Voices;
                    }
                });
            } else {
                if self.voice_index >= voices.len() {
                    self.voice_index = 0;
                }
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("book-voice")
                        .width(230.0)
                        .selected_text(&voices[self.voice_index].id)
                        .show_ui(ui, |ui| {
                            for (index, voice) in voices.iter().enumerate() {
                                ui.selectable_value(&mut self.voice_index, index, &voice.id);
                            }
                        });
                    ui.add(
                        egui::Slider::new(&mut self.speed, 0.5..=2.0)
                            .text("Speed")
                            .trailing_fill(true),
                    );
                });
                ui.horizontal(|ui| {
                    let action_label = if has_bundle {
                        "RE-RENDER BOOK"
                    } else {
                        "CONVERT BOOK"
                    };
                    let help = if has_bundle {
                        "Reuse unchanged chapters and re-synthesize only the edited ones"
                    } else {
                        "Synthesize the book with the selected voice and settings"
                    };
                    if ui
                        .add_enabled(!running, theme::primary_button(p, action_label))
                        .on_hover_text(help)
                        .clicked()
                    {
                        self.apply(Action::Convert {
                            book_id: book.id.to_string(),
                            voice: voices.get(self.voice_index).map(|voice| voice.id.clone()),
                            speed: self.speed,
                            output_dir: self.settings.effective_output_dir(&self.model.workspace),
                            keep_temp: self.settings.keep_temp,
                            force: has_bundle,
                        });
                    }
                    if running {
                        ui.label(theme::mono("CONVERSION RUNNING").color(p.terracotta));
                    }
                });
            }

            if has_bundle {
                ui.add_space(2.0);
                ui.separator();
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(theme::stamp("EXPORT").color(p.terracotta));
                    ui.label(theme::mono("FOLDER · M4B · MP3 · ÁUREA SIDECARS").color(p.muted));
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.export_path)
                            .hint_text("/media/usb or /path/to/export")
                            .desired_width(330.0),
                    );
                    let selected = match self.export_format {
                        None => "Bundle",
                        Some(AudioFormat::M4b) => "M4B audiobook",
                        Some(AudioFormat::Mp3) => "MP3 audiobook",
                    };
                    egui::ComboBox::from_id_salt("export-format")
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.export_format, None, "Bundle");
                            ui.selectable_value(
                                &mut self.export_format,
                                Some(AudioFormat::M4b),
                                "M4B audiobook",
                            );
                            ui.selectable_value(
                                &mut self.export_format,
                                Some(AudioFormat::Mp3),
                                "MP3 audiobook",
                            );
                        });
                    ui.add_enabled_ui(self.export_format.is_none(), |ui| {
                        ui.checkbox(&mut self.export_android, "Áurea sidecars")
                            .on_hover_text("Include android/ audio and camelCase sidecars");
                    });
                });
                ui.horizontal(|ui| {
                    if let Some(format) = self.export_format {
                        if ui
                            .add_enabled(
                                !busy,
                                theme::primary_button(p, format!("EXPORT {}", format.label())),
                            )
                            .on_hover_text("Export one audiobook file with chapters and cover")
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
                            .add_enabled(!busy, theme::primary_button(p, "EXPORT FOLDER"))
                            .on_hover_text("Copy the bundle into a folder")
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
                            .add_enabled(!busy, theme::ghost_button(p, "EXPORT ZIP"))
                            .on_hover_text("Create a zip of the bundle")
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
                    if ui
                        .add_enabled(!busy, theme::ghost_button(p, "SHOW WAVEFORM"))
                        .on_hover_text("Analyze book.opus and draw its peak waveform")
                        .clicked()
                    {
                        self.apply(Action::Waveform {
                            book_id: book.id.to_string(),
                            refresh: false,
                        });
                    }
                    if ui
                        .add_enabled(!busy, theme::ghost_button(p, "REFRESH WAVEFORM"))
                        .on_hover_text("Rebuild the cached waveform")
                        .clicked()
                    {
                        self.apply(Action::Waveform {
                            book_id: book.id.to_string(),
                            refresh: true,
                        });
                    }
                });
                if let Some((book_id, waveform)) = &self.waveform {
                    if book_id == &book.id.to_string() {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 76.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(rect, 6.0, p.surface_low);
                        let painter = ui.painter();
                        let bars = waveform.buckets.len().max(1);
                        let width = rect.width() / bars as f32;
                        for (position, peak) in waveform.buckets.iter().enumerate() {
                            let height = (rect.height() * f32::from(*peak) / 255.0).max(2.0);
                            let left = rect.left() + position as f32 * width;
                            painter.rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(left, rect.bottom() - height),
                                    egui::pos2(left + (width * 0.72).max(1.0), rect.bottom()),
                                ),
                                1.0,
                                p.terracotta,
                            );
                        }
                    }
                }
            } else {
                ui.label(
                    theme::mono("CONVERT THE BOOK TO UNLOCK EXPORT AND WAVEFORM").color(p.muted),
                );
            }
        });
    }
    fn voices(&mut self, ui: &mut egui::Ui) {
        let p = theme::current(ui);
        let mut action: Option<Action> = None;
        let installed = self.model.voices.clone();
        let piper = aurea_voices::resolve_piper(&self.model.workspace.bin_dir());
        let task = self.catalog_task.as_ref().map(|handle| handle.snapshot());
        let idle = task.as_ref().is_none_or(|task| !task.running);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(theme::stamp("VOICES").color(p.terracotta));
                ui.label(theme::display("Voices", 26.0).color(p.ink));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if piper.is_err() && ui.add(theme::accent_button(p, "INSTALL PIPER")).clicked() {
                    action = Some(Action::InstallPiper);
                }
                ui.label(theme::mono(format!("{} INSTALLED", installed.len())).color(p.muted));
                ui.label(theme::mono("·").color(p.muted));
                match &piper {
                    Ok(_) => {
                        theme::dot(ui, p.success);
                        ui.label(theme::mono("PIPER READY").color(p.success));
                    }
                    Err(_) => {
                        theme::dot(ui, p.terracotta);
                        ui.label(theme::mono("PIPER MISSING").color(p.terracotta));
                    }
                }
            });
        });
        ui.label(theme::mono("DOWNLOAD ONCE · LOCAL AND OFFLINE AFTER THAT").color(p.muted));
        if let Some(task) = &task {
            if task.running {
                ui.add(
                    egui::ProgressBar::new(task.fraction)
                        .fill(p.terracotta)
                        .desired_width(f32::INFINITY),
                );
                ui.label(theme::mono(task.message.clone()).color(p.muted));
            }
        }
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                theme::flat_card_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(theme::stamp("CATALOG").color(p.terracotta));
                        ui.label(theme::mono("PUBLIC PIPER VOICES").color(p.muted).size(9.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(theme::ghost_button(p, "FETCH LATEST"))
                                .on_hover_text("Download the latest public voice catalog")
                                .clicked()
                            {
                                action = Some(Action::LoadCatalog { refresh: true });
                            }
                            if ui
                                .add(theme::ghost_button(p, "LOAD CACHED"))
                                .on_hover_text("Open the saved catalog; download it if missing")
                                .clicked()
                            {
                                action = Some(Action::LoadCatalog { refresh: false });
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut self.catalog_search)
                                    .hint_text("search: es, medium, davefx…")
                                    .desired_width(260.0),
                            );
                        });
                    });
                    if let Some(catalog) = &self.catalog {
                        let results = catalog.search(&self.catalog_search);
                        ui.label(
                            theme::mono(format!("{} VOICES MATCH", results.len())).color(p.muted),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(250.0)
                            .show(ui, |ui| {
                                for entry in results.iter().take(80) {
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(idle, theme::ghost_button(p, "DOWNLOAD"))
                                            .on_hover_text(format!(
                                                "Download {} and install it locally",
                                                entry.key
                                            ))
                                            .clicked()
                                        {
                                            action = Some(Action::DownloadVoice((*entry).clone()));
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(
                                                theme::mono(entry.key.clone())
                                                    .color(p.ink)
                                                    .size(10.5),
                                            );
                                            ui.label(
                                                theme::mono(format!(
                                                    "{} · {} · {:.1} MB",
                                                    entry.language.code,
                                                    entry.quality,
                                                    entry.total_size() as f64 / 1_000_000.0
                                                ))
                                                .color(p.muted)
                                                .size(9.0),
                                            );
                                        });
                                    });
                                    ui.separator();
                                }
                            });
                    } else {
                        ui.label(
                        theme::body(
                            "Load the catalog to download voices from the public Piper repository.",
                        )
                        .color(p.muted),
                    );
                    }
                });
                ui.add_space(8.0);

                theme::flat_card_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(theme::stamp("INSTALLED").color(p.terracotta));
                        ui.label(
                            theme::mono(format!("{} ON THIS MACHINE", installed.len()))
                                .color(p.muted)
                                .size(9.0),
                        );
                    });
                    if installed.is_empty() {
                        ui.label(theme::body("No voices installed yet.").color(p.muted));
                    }
                    for voice in &installed {
                        ui.horizontal(|ui| {
                            theme::dot(ui, p.success);
                            ui.label(theme::mono(voice.id.clone()).color(p.ink));
                            ui.label(
                                theme::mono(format!(
                                    "{} · {} · {} HZ",
                                    voice.language, voice.quality, voice.sample_rate
                                ))
                                .color(p.muted)
                                .size(9.5),
                            );
                        });
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(theme::mono("LOCAL FOLDER").color(p.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.voice_path)
                                .hint_text("/path/to/voice-folder (.onnx + .onnx.json)")
                                .desired_width(430.0),
                        )
                        .on_hover_text(
                            "A folder containing one .onnx model and its .onnx.json config",
                        );
                        if ui
                            .add(theme::ghost_button(p, "INSTALL FOLDER"))
                            .on_hover_text("Copy and register this local voice")
                            .clicked()
                        {
                            action =
                                Some(Action::InstallVoice(PathBuf::from(self.voice_path.trim())));
                        }
                    });
                });
            });

        if let Some(action) = action {
            self.apply(action);
        }
    }

    fn theme_choice(&mut self, ui: &mut egui::Ui, p: &theme::Palette, theme: Theme, label: &str) {
        if ui
            .add(theme::nav_chip(p, self.settings.theme == theme, label))
            .clicked()
        {
            self.settings.theme = theme;
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let p = theme::current(ui);
        let root = self.model.workspace.root().to_path_buf();
        let installed = self.model.voices.clone();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(theme::stamp("SETTINGS").color(p.terracotta));
                ui.label(theme::display("Settings", 26.0).color(p.ink));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(theme::primary_button(p, "SAVE SETTINGS")).clicked() {
                    self.apply(Action::SaveSettings);
                }
                if ui
                    .add(theme::ghost_button(p, "RESTORE DEFAULTS"))
                    .on_hover_text("Reset the unsaved form to the built-in defaults")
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
        });
        ui.label(theme::mono("LOCAL PREFERENCES · STORED IN THE LIBRARY DATABASE").color(p.muted));
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                theme::flat_card_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(theme::stamp("FOLDERS").color(p.terracotta));
                    egui::Grid::new("settings-folders")
                        .num_columns(2)
                        .spacing([16.0, 7.0])
                        .show(ui, |ui| {
                            ui.label(theme::mono("OUTPUT FOLDER").color(p.muted));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.output_path)
                                    .hint_text("/path/to/output")
                                    .desired_width(f32::INFINITY),
                            );
                            ui.end_row();
                            ui.label(theme::mono("EXPORT FOLDER").color(p.muted));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.export_path)
                                    .hint_text("/media/usb or /path/to/export")
                                    .desired_width(f32::INFINITY),
                            );
                            ui.end_row();
                        });
                    ui.horizontal(|ui| {
                        ui.label(theme::mono("DATA ROOT").color(p.muted));
                        ui.label(
                            theme::mono(root.display().to_string())
                                .color(p.muted)
                                .size(9.5),
                        )
                        .on_hover_text("Change it with --data-dir or AUREA_STUDIO_HOME");
                    });
                });
                ui.add_space(8.0);

                theme::flat_card_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(theme::stamp("DEFAULTS").color(p.terracotta));
                    ui.horizontal(|ui| {
                        ui.label(theme::mono("VOICE").color(p.muted));
                        if installed.is_empty() {
                            ui.label(
                                theme::body("Install a Piper voice in the Voices tab first.")
                                    .color(p.muted),
                            );
                        } else {
                            if self.voice_index >= installed.len() {
                                self.voice_index = 0;
                            }
                            egui::ComboBox::from_id_salt("settings-voice")
                                .selected_text(&installed[self.voice_index].id)
                                .width(260.0)
                                .show_ui(ui, |ui| {
                                    for (index, voice) in installed.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.voice_index,
                                            index,
                                            &voice.id,
                                        );
                                    }
                                });
                        }
                        ui.add(
                            egui::Slider::new(&mut self.speed, 0.5..=2.0)
                                .text("Speed")
                                .max_decimals(2)
                                .trailing_fill(true),
                        );
                    });
                    ui.checkbox(
                        &mut self.settings.keep_temp,
                        "Keep per-chapter cache after each conversion",
                    )
                    .on_hover_text("Reuse unchanged chapters when editing and re-rendering");
                    ui.horizontal(|ui| {
                        ui.label(theme::mono("BACKGROUND AUDIO").color(p.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.background_path)
                                .hint_text("/path/to/ambient.ogg (optional, loops with ducking)")
                                .desired_width(360.0),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.settings.background_volume, 0.0..=1.0)
                                .text("Volume")
                                .max_decimals(2)
                                .trailing_fill(true),
                        );
                    });
                });
                ui.add_space(8.0);

                theme::flat_card_frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(theme::stamp("APPEARANCE").color(p.terracotta));
                    ui.horizontal(|ui| {
                        ui.label(theme::mono("THEME").color(p.muted));
                        self.theme_choice(ui, p, Theme::System, "SYSTEM");
                        self.theme_choice(ui, p, Theme::Light, "LIGHT");
                        self.theme_choice(ui, p, Theme::Dark, "DARK");
                        ui.add(
                            egui::Slider::new(&mut self.settings.font_scale, 0.8..=1.5)
                                .text("UI scale")
                                .max_decimals(2)
                                .trailing_fill(true),
                        );
                    });
                    ui.label(
                        theme::mono("PREVIEWS IMMEDIATELY · SAVE PERSISTS")
                            .color(p.muted)
                            .size(9.0),
                    );
                });
            });
    }

    fn apply_appearance(&mut self, context: &egui::Context) {
        let dark = match self.settings.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => context.system_theme() == Some(egui::Theme::Dark),
        };
        if self.applied_theme != self.settings.theme || self.applied_dark != Some(dark) {
            theme::apply(context, dark);
            self.applied_theme = self.settings.theme;
            self.applied_dark = Some(dark);
        }
        if (self.applied_scale - self.settings.font_scale).abs() > 0.001 {
            context.set_zoom_factor(self.settings.font_scale);
            self.applied_scale = self.settings.font_scale;
        }
    }

    fn jobs(&mut self, ui: &mut egui::Ui) {
        let p = theme::current(ui);
        let jobs = self.model.jobs.clone();
        let books = self.model.books.clone();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(theme::stamp("QUEUE").color(p.terracotta));
                ui.label(theme::display("Jobs", 26.0).color(p.ink));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    theme::mono(format!("{} TOTAL", jobs.len()))
                        .color(p.muted)
                        .size(9.5),
                );
            });
        });
        ui.label(theme::mono("RESUMABLE · THE LAST COMPLETED CHAPTER IS KEPT").color(p.muted));
        ui.add_space(8.0);
        if jobs.is_empty() {
            theme::flat_card_frame(ui).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(theme::body("No conversion jobs yet.").color(p.muted));
            });
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for job in &jobs {
                    let title = books
                        .iter()
                        .find(|book| book.id == job.book_id)
                        .map(|book| book.title.clone())
                        .unwrap_or_else(|| job.book_id.to_string());
                    let status_color = match job.status {
                        aurea_core::JobStatus::Completed => p.success,
                        aurea_core::JobStatus::Failed => p.error,
                        aurea_core::JobStatus::Paused => p.gold,
                        _ => p.info,
                    };
                    theme::flat_card_frame(ui).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            theme::dot(ui, status_color);
                            ui.label(theme::display(title, 17.0).color(p.ink));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        theme::mono(job.status.as_str().to_uppercase())
                                            .color(status_color),
                                    );
                                    ui.add(
                                        egui::ProgressBar::new(job.progress)
                                            .fill(status_color)
                                            .desired_width(120.0)
                                            .show_percentage(),
                                    );
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(theme::mono(job.voice_id.clone()).color(p.muted));
                            let short = job.id.to_string();
                            let short = short.get(..8).unwrap_or(&short).to_owned();
                            ui.label(theme::mono(short).color(p.muted).size(9.0))
                                .on_hover_text(format!("Job {}", job.id));
                        });
                    });
                    ui.add_space(6.0);
                }
            });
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
        self.apply_appearance(ui.ctx());
        self.poll_conversion(ui.ctx());
        self.poll_tasks(ui.ctx());
        let p = theme::current(ui);
        egui::Panel::top("aurea-header")
            .frame(
                egui::Frame::new()
                    .fill(p.paper)
                    .inner_margin(egui::Margin::symmetric(24, 10))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| {
                self.header(ui);
            });
        egui::Panel::bottom("aurea-footer")
            .frame(
                egui::Frame::new()
                    .fill(p.surface_low)
                    .inner_margin(egui::Margin::symmetric(24, 10))
                    .stroke(Stroke::new(1.0, p.outline)),
            )
            .show(ui, |ui| {
                self.footer(ui);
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
}

impl StudioApp {
    fn editor_window(&mut self, context: &egui::Context) {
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
        egui::Window::new("EDIT TEXT")
            .open(&mut open)
            .default_size([940.0, 620.0])
            .min_size([640.0, 420.0])
            .resizable(true)
            .show(context, |ui| {
                event = self.editor.show(ui, &workspace, &book);
            });
        self.editor.open = open;
        match event {
            Some(EditorEvent::Saved) => {
                self.model.status = "Text saved; unchanged chapters will be reused".to_owned();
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
