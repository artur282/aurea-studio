use std::path::PathBuf;
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, RichText};

use aurea_core::{Book, CoreError, Job};
use aurea_pipeline::Workspace;
use aurea_tts::VoiceInfo;

use crate::convert::{start, ConvertHandle};
use crate::model::UiModel;

/// Opens the desktop window. Blocks until the window closes.
pub fn run(workspace: Workspace) -> Result<(), CoreError> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 660.0])
            .with_min_inner_size([780.0, 520.0])
            .with_title("Aurea Studio"),
        ..Default::default()
    };
    eframe::run_native(
        "Aurea Studio",
        options,
        Box::new(move |_context| Ok(Box::new(StudioApp::new(workspace)))),
    )
    .map_err(|error| CoreError::Io(format!("cannot start the desktop UI: {error}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Library,
    Voices,
    Jobs,
}

enum Action {
    Refresh,
    Import(PathBuf),
    InstallVoice(PathBuf),
    Convert {
        book_id: String,
        voice: Option<String>,
        speed: f32,
        force: bool,
    },
    Cancel,
    OpenOutput(PathBuf),
}

struct StudioApp {
    model: UiModel,
    tab: Tab,
    selected: usize,
    import_path: String,
    voice_path: String,
    voice_index: usize,
    speed: f32,
    overwrite: bool,
    convert: Option<ConvertHandle>,
    conversion_reported: bool,
}

impl StudioApp {
    fn new(workspace: Workspace) -> Self {
        let mut model = UiModel::new(workspace);
        if let Err(error) = model.refresh() {
            model.status = format!("Cannot open the library: {error}");
        }
        Self {
            model,
            tab: Tab::Library,
            selected: 0,
            import_path: String::new(),
            voice_path: String::new(),
            voice_index: 0,
            speed: 1.0,
            overwrite: false,
            convert: None,
            conversion_reported: false,
        }
    }

    fn apply(&mut self, action: Action) {
        match action {
            Action::Refresh => match self.model.refresh() {
                Ok(()) => self.model.status = "Library refreshed".to_owned(),
                Err(error) => self.model.status = error.to_string(),
            },
            Action::Import(path) => {
                if path.as_os_str().is_empty() {
                    self.model.status = "Type the path to an EPUB file first".to_owned();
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
                    force,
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
                if let Err(error) = std::process::Command::new("xdg-open").arg(&path).spawn() {
                    self.model.status = format!("Cannot open {}: {error}", path.display());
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

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Aurea Studio");
            ui.add_space(12.0);
            ui.selectable_value(&mut self.tab, Tab::Library, "Library");
            ui.selectable_value(&mut self.tab, Tab::Voices, "Voices");
            ui.selectable_value(&mut self.tab, Tab::Jobs, "Jobs");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    self.apply(Action::Refresh);
                }
                ui.label(
                    RichText::new(format!("{}", self.model.workspace.root().display()))
                        .small()
                        .color(Color32::GRAY),
                );
            });
        });
        ui.separator();
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let state = self
            .convert
            .as_ref()
            .map(|handle| handle.snapshot())
            .filter(|state| state.running || state.outcome.is_some());
        if let Some(state) = state {
            ui.horizontal(|ui| {
                if state.running {
                    ui.spinner();
                    ui.add(egui::ProgressBar::new(state.fraction).show_percentage());
                    if ui.button("Cancel").clicked() {
                        self.apply(Action::Cancel);
                    }
                } else if let Some(outcome) = &state.outcome {
                    match outcome {
                        Ok(outcome) => {
                            ui.label(
                                RichText::new(format!(
                                    "Done: {} chapters, {:.1} min",
                                    outcome.chapters,
                                    outcome.duration_ms as f64 / 60_000.0
                                ))
                                .color(Color32::LIGHT_GREEN),
                            );
                            if ui.button("Open folder").clicked() {
                                self.apply(Action::OpenOutput(outcome.output_dir.clone()));
                            }
                        }
                        Err(message) => {
                            ui.label(RichText::new(message).color(Color32::LIGHT_RED));
                        }
                    }
                }
            });
            ui.label(RichText::new(&state.message).small());
        }
        ui.label(RichText::new(&self.model.status).small());
    }

    fn library(&mut self, ui: &mut egui::Ui) {
        let books = self.model.books.clone();
        let voices = self.model.voices.clone();
        if self.selected >= books.len() {
            self.selected = 0;
        }
        let running = self
            .convert
            .as_ref()
            .is_some_and(|handle| handle.snapshot().running);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(340.0, ui.available_height()),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.heading("Library");
                    ui.add_space(4.0);
                    if books.is_empty() {
                        ui.label("No books yet. Import an EPUB on the right.");
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (index, book) in books.iter().enumerate() {
                            let label = format!(
                                "{}\n{}",
                                book.title,
                                book.author.as_deref().unwrap_or("Unknown author")
                            );
                            if ui
                                .selectable_label(
                                    self.selected == index && matches!(self.tab, Tab::Library),
                                    label,
                                )
                                .clicked()
                            {
                                self.selected = index;
                            }
                        }
                    });
                },
            );
            ui.separator();
            ui.vertical(|ui| {
                ui.heading("Import");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_path)
                            .hint_text("/path/to/book.epub")
                            .desired_width(430.0),
                    );
                    if ui.button("Import EPUB").clicked() {
                        self.apply(Action::Import(PathBuf::from(self.import_path.trim())));
                    }
                });
                ui.separator();
                if let Some(book) = books.get(self.selected) {
                    self.book_detail(ui, book, &voices, running);
                } else {
                    ui.label("Import a book to see its details.");
                }
            });
        });
    }

    fn book_detail(&mut self, ui: &mut egui::Ui, book: &Book, voices: &[VoiceInfo], running: bool) {
        ui.heading(&book.title);
        ui.label(
            RichText::new(format!(
                "{} · {} · {}",
                book.author.as_deref().unwrap_or("Unknown author"),
                book.language.as_deref().unwrap_or("und"),
                book.id
            ))
            .small()
            .color(Color32::GRAY),
        );
        ui.label(
            RichText::new(book.source_path.display().to_string())
                .small()
                .color(Color32::GRAY),
        );
        ui.separator();
        ui.heading("Convert");
        if voices.is_empty() {
            ui.label("Install a Piper voice in the Voices tab first.");
            return;
        }
        if self.voice_index >= voices.len() {
            self.voice_index = 0;
        }
        egui::ComboBox::from_label("Voice")
            .selected_text(&voices[self.voice_index].id)
            .show_ui(ui, |ui| {
                for (index, voice) in voices.iter().enumerate() {
                    ui.selectable_value(&mut self.voice_index, index, &voice.id);
                }
            });
        ui.add(egui::Slider::new(&mut self.speed, 0.5..=2.0).text("Speed"));
        ui.checkbox(&mut self.overwrite, "Overwrite an existing bundle");
        let enabled = !running;
        if ui
            .add_enabled(enabled, egui::Button::new("Convert book"))
            .clicked()
        {
            self.apply(Action::Convert {
                book_id: book.id.to_string(),
                voice: voices.get(self.voice_index).map(|voice| voice.id.clone()),
                speed: self.speed,
                force: self.overwrite,
            });
        }
        if running {
            ui.label(RichText::new("A conversion is already running.").small());
        }
    }

    fn voices(&mut self, ui: &mut egui::Ui) {
        let voices = self.model.voices.clone();
        ui.heading("Voices");
        ui.label("Local Piper voices in the workspace voices folder.");
        ui.separator();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.voice_path)
                    .hint_text("/path/to/voice-folder")
                    .desired_width(430.0),
            );
            if ui.button("Install folder").clicked() {
                self.apply(Action::InstallVoice(PathBuf::from(self.voice_path.trim())));
            }
        });
        ui.separator();
        if voices.is_empty() {
            ui.label(
                "No voices installed. A voice folder contains voice.onnx and its JSON config.",
            );
        }
        for voice in &voices {
            ui.label(
                RichText::new(format!(
                    "{} · {} · {} · {} Hz",
                    voice.id, voice.language, voice.quality, voice.sample_rate
                ))
                .monospace(),
            );
        }
    }

    fn jobs(&mut self, ui: &mut egui::Ui) {
        let jobs = self.model.jobs.clone();
        ui.heading("Jobs");
        if jobs.is_empty() {
            ui.label("No conversion jobs yet.");
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for job in &jobs {
                ui.horizontal(|ui| {
                    ui.label(job_status_color(job));
                    ui.label(RichText::new(job.id.to_string()).monospace());
                    ui.label(format!("{:.0}%", job.progress * 100.0));
                    ui.label(&job.voice_id);
                });
            }
        });
    }
}

fn job_status_color(job: &Job) -> RichText {
    let color = match job.status {
        aurea_core::JobStatus::Completed => Color32::LIGHT_GREEN,
        aurea_core::JobStatus::Failed => Color32::LIGHT_RED,
        aurea_core::JobStatus::Paused => Color32::YELLOW,
        _ => Color32::LIGHT_BLUE,
    };
    RichText::new(job.status.as_str()).color(color)
}

impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_conversion(ui.ctx());
        egui::Panel::top("aurea-header").show(ui, |ui| {
            self.header(ui);
        });
        egui::Panel::bottom("aurea-footer").show(ui, |ui| {
            self.footer(ui);
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| match self.tab {
                Tab::Library => self.library(ui),
                Tab::Voices => self.voices(ui),
                Tab::Jobs => self.jobs(ui),
            });
    }
}
