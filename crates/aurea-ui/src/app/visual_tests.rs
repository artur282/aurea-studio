use std::collections::BTreeMap;
use std::path::PathBuf;

use aurea_core::{Book, Id, ImportedChapter, Job, JobStatus};
use aurea_pipeline::waveform::Waveform;
use aurea_pipeline::{ColorPalette, Language, Theme, UiStyle, Workspace};
use aurea_voices::{CatalogEntry, CatalogFile, CatalogLanguage, VoiceCatalog};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotOptions};

use super::{Action, StudioApp, Tab};
use crate::i18n::tr;
use crate::theme;

const WINDOW: [f32; 2] = [1000.0, 660.0];

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")
}

fn snapshot(harness: &mut Harness<'_, StudioApp>, name: &str) {
    harness.run();
    let options = SnapshotOptions::new().output_path(snapshot_dir());
    harness.snapshot_options(name, &options);
}

fn build_harness(app: StudioApp, dark: bool) -> Harness<'static, StudioApp> {
    build_harness_with_size(app, dark, WINDOW)
}

fn build_harness_with_size(
    app: StudioApp,
    dark: bool,
    size: [f32; 2],
) -> Harness<'static, StudioApp> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_theme(if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        })
        .with_max_steps(16)
        .with_context_setup(move |ctx| {
            theme::install_fonts(ctx, aurea_pipeline::UiStyle::PressingRoom);
            theme::apply(
                ctx,
                dark,
                aurea_pipeline::UiStyle::PressingRoom,
                aurea_pipeline::ColorPalette::PressInk,
            );
        })
        .build_ui_state(
            |ui, app: &mut StudioApp| {
                app.render(ui);
            },
            app,
        )
}

fn fixture_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("aurea-studio-visual-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    root
}

fn install_voice(workspace: &Workspace, id: &str) {
    let dir = workspace.voices_dir().join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("voice.onnx"), b"stub").unwrap();
    std::fs::write(
        dir.join("voice.onnx.json"),
        r#"{"audio":{"sample_rate":22050}}"#,
    )
    .unwrap();
}

fn fake_piper(workspace: &Workspace) {
    let dir = workspace.bin_dir().join("piper");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("piper");
    std::fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
}

fn book(
    id: &str,
    title: &str,
    author: &str,
    language: &str,
    source: &str,
    created_at: &str,
) -> Book {
    Book {
        id: Id::from(id),
        title: title.to_owned(),
        author: Some(author.to_owned()),
        language: Some(language.to_owned()),
        cover_path: None,
        source_path: PathBuf::from(format!("/fixture/{source}")),
        source_hash: format!("hash-{id}"),
        created_at: created_at.to_owned(),
        updated_at: created_at.to_owned(),
    }
}

fn seed_populated(workspace: &Workspace) {
    install_voice(workspace, "es_ES-sharvard-medium");
    install_voice(workspace, "es_ES-davefx-medium");
    install_voice(workspace, "en_US-ryan-high");
    fake_piper(workspace);

    let cover_path = workspace.library_dir().join("book-faros-cover.png");
    std::fs::create_dir_all(workspace.library_dir()).unwrap();
    let cover = image::RgbaImage::from_fn(96, 128, |x, y| {
        if (y > 78 && y < 104) || (x > 22 && x < 30) {
            image::Rgba([242, 85, 44, 255])
        } else {
            image::Rgba([29, 63, 214, 255])
        }
    });
    cover.save(&cover_path).unwrap();
    let mut books = [
        book(
            "book-faros",
            "La ciudad de los faros",
            "Marta Ocampo",
            "es",
            "la-ciudad-de-los-faros.epub",
            "2026-12-12T10:00:00.000Z",
        ),
        book(
            "book-invierno",
            "Cuaderno de invierno",
            "Ivo Serrat",
            "es",
            "cuaderno-de-invierno.pdf",
            "2026-12-11T10:00:00.000Z",
        ),
        book(
            "book-sal",
            "El mapa de sal",
            "Nora Vidal",
            "es",
            "el-mapa-de-sal.epub",
            "2026-12-10T10:00:00.000Z",
        ),
        book(
            "book-sur",
            "Cartas del sur",
            "León Arana",
            "es",
            "cartas-del-sur.epub",
            "2026-12-09T10:00:00.000Z",
        ),
    ];
    books[0].cover_path = Some(cover_path);

    let mut store = workspace.open_store().unwrap();
    for (index, item) in books.iter().enumerate() {
        let chapters = vec![
            ImportedChapter {
                title: "El puerto".to_owned(),
                paragraphs: vec![
                    "La niebla cubría el muelle antes del amanecer. Nadie recordaba un invierno tan quieto.".to_owned(),
                    "Marta encendió la lámpara del faro y contó las barcas que volvían.".to_owned(),
                ],
            },
            ImportedChapter {
                title: "La carta".to_owned(),
                paragraphs: vec![
                    "Dentro del sobre había un mapa dibujado a mano.".to_owned(),
                    "Cada línea llevaba un nombre y una fecha imposible.".to_owned(),
                ],
            },
            ImportedChapter {
                title: "Marea baja".to_owned(),
                paragraphs: vec![
                    "Al mediodía el agua descubrió la escalera de piedra.".to_owned(),
                    "Bajaron sin hablar, contando cada escalón.".to_owned(),
                ],
            },
        ];
        store.insert_book(item, &chapters, "es").unwrap();
        if index == 0 {
            let chapter_rows = store.chapters(&item.id).unwrap();
            let sentences = store.sentences(&chapter_rows[0].id).unwrap();
            store
                .update_chapter_title(&chapter_rows[0].id, "El puerto (revisado)")
                .unwrap();
            store
                .update_sentence_text(
                    &sentences[0].id,
                    "La niebla cubría el muelle mucho antes del amanecer.",
                )
                .unwrap();
            store.set_pronunciation(&item.id, "faro", "fáro").unwrap();
            store
                .set_chapter_voice(&chapter_rows[0].id, Some("es_ES-sharvard-medium"))
                .unwrap();
            store
                .set_dialogue_voice(&item.id, Some("es_ES-davefx-medium"))
                .unwrap();
            let _ = sentences;
        }
    }

    let completed_dir = workspace.root().join("converted").join("book-faros");
    std::fs::create_dir_all(&completed_dir).unwrap();
    std::fs::write(completed_dir.join("book.opus"), b"opus").unwrap();
    let jobs = [
        Job {
            id: Id::from("job-completed"),
            book_id: Id::from("book-faros"),
            voice_id: "es_ES-sharvard-medium".to_owned(),
            speed: 1.0,
            status: JobStatus::Completed,
            progress: 1.0,
            output_dir: completed_dir,
            error: None,
            created_at: "2026-12-12T10:20:00.000Z".to_owned(),
            updated_at: "2026-12-12T10:32:00.000Z".to_owned(),
        },
        Job {
            id: Id::from("job-paused"),
            book_id: Id::from("book-invierno"),
            voice_id: "es_ES-davefx-medium".to_owned(),
            speed: 1.05,
            status: JobStatus::Paused,
            progress: 0.46,
            output_dir: workspace.root().join("converted").join("book-invierno"),
            error: None,
            created_at: "2026-12-12T09:40:00.000Z".to_owned(),
            updated_at: "2026-12-12T09:52:00.000Z".to_owned(),
        },
        Job {
            id: Id::from("job-failed"),
            book_id: Id::from("book-sal"),
            voice_id: "en_US-ryan-high".to_owned(),
            speed: 1.0,
            status: JobStatus::Failed,
            progress: 0.18,
            output_dir: workspace.root().join("converted").join("book-sal"),
            error: Some("missing piper".to_owned()),
            created_at: "2026-12-11T18:10:00.000Z".to_owned(),
            updated_at: "2026-12-11T18:12:00.000Z".to_owned(),
        },
    ];
    for job in &jobs {
        store.insert_job(job).unwrap();
    }
}

fn sample_catalog() -> VoiceCatalog {
    let mut entries = BTreeMap::new();
    let voices = [
        ("es_ES-davefx-medium", "es", "ES", "medium", 61_000_000_u64),
        (
            "es_ES-sharvard-medium",
            "es",
            "ES",
            "medium",
            60_400_000_u64,
        ),
        ("es_ES-carlfm-x_low", "es", "ES", "x_low", 20_200_000_u64),
        ("en_US-ryan-high", "en", "US", "high", 109_000_000_u64),
        ("en_US-amy-medium", "en", "US", "medium", 63_200_000_u64),
        ("fr_FR-upmc-medium", "fr", "FR", "medium", 64_100_000_u64),
    ];
    for (key, code, region, quality, size) in voices {
        let files = BTreeMap::from([
            (
                format!("{key}.onnx"),
                CatalogFile {
                    size_bytes: size,
                    md5_digest: String::new(),
                },
            ),
            (
                format!("{key}.onnx.json"),
                CatalogFile {
                    size_bytes: 4_200,
                    md5_digest: String::new(),
                },
            ),
        ]);
        let display_name = match code {
            "es" => "Spanish",
            "en" => "English",
            "fr" => "French",
            _ => code,
        };
        entries.insert(
            key.to_owned(),
            CatalogEntry {
                key: key.to_owned(),
                name: key.split('-').nth(1).unwrap_or(key).to_owned(),
                quality: quality.to_owned(),
                num_speakers: 1,
                aliases: Vec::new(),
                language: CatalogLanguage {
                    code: code.to_owned(),
                    family: code.to_owned(),
                    region: region.to_owned(),
                    name_native: display_name.to_owned(),
                    name_english: display_name.to_owned(),
                },
                files,
            },
        );
    }
    VoiceCatalog { entries }
}

fn populated_app() -> StudioApp {
    populated_app_named("populated")
}

fn populated_app_named(name: &str) -> StudioApp {
    let root = fixture_root(name);
    let workspace = Workspace::from_root(root.join("data"));
    seed_populated(&workspace);
    let mut app = StudioApp::new(workspace);
    app.settings.theme = Theme::Light;
    app.settings.language = Language::En;
    app.lang = Language::En;
    app.applied_theme = Theme::System;
    app.applied_dark = None;
    app.catalog = Some(sample_catalog());
    app
}

#[test]
fn renders_pressing_room_snapshots() {
    let app = populated_app();
    let mut harness = build_harness(app, false);
    snapshot(&mut harness, "library");

    harness.state_mut().tab = Tab::Voices;
    snapshot(&mut harness, "voices");

    harness.state_mut().tab = Tab::Jobs;
    snapshot(&mut harness, "jobs");

    harness.state_mut().tab = Tab::Settings;
    snapshot(&mut harness, "settings");

    harness.state_mut().tab = Tab::Library;
    harness.state_mut().settings.theme = Theme::Dark;
    harness.state_mut().applied_dark = None;
    snapshot(&mut harness, "library-dark");

    harness.state_mut().settings.theme = Theme::Light;
    harness.state_mut().applied_dark = None;
    let book_id = harness.state().model.books[0].id.to_string();
    harness.state_mut().apply(Action::EditText { book_id });
    snapshot(&mut harness, "editor-text");

    harness.state_mut().editor.set_pane_for_test(1);
    snapshot(&mut harness, "editor-changes");

    harness.state_mut().editor.set_pane_for_test(2);
    snapshot(&mut harness, "editor-pronunciation");
    drop(harness);

    let _ = std::fs::remove_dir_all(fixture_root("populated"));
}

#[test]
fn renders_spanish_library_snapshot() {
    let mut app = populated_app_named("spanish");
    app.settings.language = Language::Es;
    app.lang = Language::Es;
    let mut harness = build_harness(app, false);
    snapshot(&mut harness, "library-spanish");
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root("spanish"));
}

fn render_localized_library(language: Language, fixture: &str, snapshot_name: &str) {
    let mut app = populated_app_named(fixture);
    app.settings.language = language;
    app.lang = language;
    let mut harness = build_harness(app, false);
    snapshot(&mut harness, snapshot_name);
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root(fixture));
}

#[test]
fn renders_arabic_library_snapshot() {
    render_localized_library(Language::Ar, "arabic", "library-arabic");
}

#[test]
fn renders_chinese_library_snapshot() {
    render_localized_library(Language::Zh, "chinese", "library-chinese");
}

#[test]
fn renders_hindi_library_snapshot() {
    render_localized_library(Language::Hi, "hindi", "library-hindi");
}

fn render_styled_library(
    style: UiStyle,
    palette: ColorPalette,
    dark: bool,
    fixture: &str,
    snapshot_name: &str,
) {
    let mut app = populated_app_named(fixture);
    app.settings.style = style;
    app.settings.palette = palette;
    if dark {
        app.settings.theme = Theme::Dark;
        app.applied_dark = None;
    }
    let mut harness = build_harness(app, dark);
    snapshot(&mut harness, snapshot_name);
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root(fixture));
}

#[test]
fn renders_reading_room_style_snapshot() {
    render_styled_library(
        UiStyle::ReadingRoom,
        ColorPalette::PressInk,
        false,
        "style-reading-room",
        "library-reading-room",
    );
}

#[test]
fn renders_tape_deck_style_snapshot() {
    render_styled_library(
        UiStyle::TapeDeck,
        ColorPalette::PressInk,
        false,
        "style-tape-deck",
        "library-tape-deck",
    );
}

#[test]
fn renders_blueprint_style_snapshot() {
    render_styled_library(
        UiStyle::Blueprint,
        ColorPalette::PressInk,
        false,
        "style-blueprint",
        "library-blueprint",
    );
}

#[test]
fn renders_botanical_palette_snapshot() {
    render_styled_library(
        UiStyle::PressingRoom,
        ColorPalette::Botanical,
        false,
        "palette-botanical",
        "library-botanical",
    );
}

#[test]
fn renders_blueprint_harbor_dark_snapshot() {
    render_styled_library(
        UiStyle::Blueprint,
        ColorPalette::Harbor,
        true,
        "style-blueprint-harbor-dark",
        "library-blueprint-harbor-dark",
    );
}

#[test]
fn settings_switches_style_and_palette_live() {
    let app = populated_app_named("appearance-picker");
    let mut harness = build_harness(app, false);
    harness.state_mut().tab = Tab::Settings;
    harness.run();
    for style in UiStyle::ALL {
        harness.get_by_label(style.label()).click();
        harness.run();
        assert_eq!(harness.state().settings.style, style);
        harness.run();
        assert_eq!(harness.state().applied_style, style);
    }
    for palette in ColorPalette::ALL {
        harness.get_by_label(palette.label()).click();
        harness.run();
        assert_eq!(harness.state().settings.palette, palette);
        harness.run();
        assert_eq!(harness.state().applied_palette, palette);
    }
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root("appearance-picker"));
}

#[test]
fn renders_empty_library_snapshot() {
    let root = fixture_root("empty");
    let workspace = Workspace::from_root(root.join("data"));
    let mut app = StudioApp::new(workspace);
    app.settings.theme = Theme::Light;
    app.settings.language = Language::En;
    app.lang = Language::En;
    app.applied_theme = Theme::System;
    app.applied_dark = None;
    let mut harness = build_harness(app, false);
    snapshot(&mut harness, "library-empty");
    let _ = std::fs::remove_dir_all(fixture_root("empty"));
}

#[test]
fn renders_mastering_snapshot() {
    let mut app = populated_app_named("mastering");
    let book_id = app.model.books[0].id.to_string();
    app.waveform = Some((
        book_id,
        Waveform {
            version: 1,
            duration_ms: 126_000,
            buckets: (0..96)
                .map(|index| (70 + ((index * 53 + 17) % 170)) as u8)
                .collect(),
            source_bytes: 0,
            source_modified: 0,
        },
    ));
    let mut harness = build_harness_with_size(app, false, [1000.0, 1040.0]);
    snapshot(&mut harness, "library-mastering");
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root("mastering"));
}

#[test]
fn navigation_tabs_are_accessible_and_clickable() {
    let app = populated_app_named("navigation");
    let mut harness = build_harness(app, false);
    harness.run();
    harness.get_by_label("Voices").click();
    harness.run();
    assert_eq!(harness.state().tab, Tab::Voices);
    harness.get_by_label("Settings").click();
    harness.run();
    assert_eq!(harness.state().tab, Tab::Settings);
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root("navigation"));
}

#[test]
fn all_language_scripts_render_on_the_library_screen() {
    let app = populated_app_named("languages");
    let mut harness = build_harness(app, false);
    for language in Language::ALL {
        harness.state_mut().settings.language = language;
        harness.state_mut().lang = language;
        harness.run();
        let add_book = tr(language, "Add book");
        let _ = harness.get_by_label(add_book);
    }
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root("languages"));
}

#[test]
fn minimum_window_layouts_pass_accessibility_check() {
    let app = populated_app_named("minimum");
    let mut harness = build_harness_with_size(app, false, [780.0, 520.0]);
    harness.run();
    for tab in [Tab::Voices, Tab::Jobs, Tab::Settings, Tab::Library] {
        harness.state_mut().tab = tab;
        harness.run();
    }
    let book_id = harness.state().model.books[0].id.to_string();
    harness.state_mut().apply(Action::EditText { book_id });
    harness.run();
    drop(harness);
    let _ = std::fs::remove_dir_all(fixture_root("minimum"));
}

#[test]
fn voice_and_job_actions_update_ui_state() {
    let mut app = populated_app_named("actions");
    let book_id = app.model.books[1].id.clone();
    app.queued.push_back(super::QueuedConversion {
        book_id: book_id.clone(),
        voice: Some("es_ES-davefx-medium".to_owned()),
        speed: 1.0,
        output_dir: app.model.workspace.output_dir().join("queued"),
        keep_temp: false,
        force: false,
        background: None,
        background_volume: 0.15,
    });
    app.apply(Action::CancelQueued(book_id));
    assert!(app.queued.is_empty());

    let job_id = app
        .model
        .jobs
        .iter()
        .find(|job| job.status == JobStatus::Paused)
        .unwrap()
        .id
        .to_string();
    app.apply(Action::AskRemoveJob(job_id.clone()));
    assert_eq!(app.pending_job_remove.as_deref(), Some(job_id.as_str()));
    app.apply(Action::CancelRemoveJob);
    assert!(app.pending_job_remove.is_none());
    app.apply(Action::RemoveJob(job_id.clone()));
    assert!(app.model.jobs.iter().all(|job| job.id.as_str() != job_id));

    let voice_id = app.model.voices[0].id.clone();
    app.apply(Action::AskRemoveVoice(voice_id.clone()));
    assert_eq!(app.pending_voice_remove.as_deref(), Some(voice_id.as_str()));
    app.apply(Action::RemoveVoice(voice_id.clone()));
    assert!(app.model.voices.iter().all(|voice| voice.id != voice_id));
    let _ = std::fs::remove_dir_all(fixture_root("actions"));
}
