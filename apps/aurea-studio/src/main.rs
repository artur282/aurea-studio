mod commands;

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use ai_core::{
    AiError, AppConfig, ChainStore, EnvStore, KeyringStore, Message, ProviderRegistry, SecretStore,
};
use aurea_core::CoreError;
use clap::{Parser, Subcommand};
use serde_json::json;

use aurea_pipeline::Workspace;

#[derive(Parser)]
#[command(
    name = "aurea-studio",
    version,
    about = "Aurea Studio: prepare audiobooks locally, then send them to Aurea"
)]
struct Cli {
    /// Data directory (defaults to $AUREA_STUDIO_HOME or ~/AureaStudio).
    #[arg(long, global = true, value_name = "PATH", env = "AUREA_STUDIO_HOME")]
    data_dir: Option<PathBuf>,
    /// JSON configuration file for AI providers.
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum UpdateCommand {
    /// Compare the running version with the latest GitHub release.
    Check {
        #[arg(long)]
        json: bool,
    },
    /// Download, verify and install the latest GitHub release.
    Install {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum CastCommand {
    /// Show chapter, sentence and dialogue voice assignments.
    Show {
        book_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Set the automatic dialogue voice (use "none" to clear).
    Dialogue {
        book_id: String,
        voice: String,
        #[arg(long)]
        json: bool,
    },
    /// Set a chapter voice override (use "none" to clear).
    Chapter {
        book_id: String,
        index: u32,
        voice: String,
        #[arg(long)]
        json: bool,
    },
    /// Set a sentence voice override (use "none" to clear).
    Sentence {
        book_id: String,
        chapter: u32,
        sentence: u32,
        voice: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum PronounceCommand {
    /// List a book's pronunciation entries.
    List {
        book_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Add or update a pronunciation entry.
    Set {
        book_id: String,
        pattern: String,
        replacement: String,
        #[arg(long)]
        json: bool,
    },
    /// Remove a pronunciation entry.
    Remove { book_id: String, pattern: String },
}

#[derive(Subcommand)]
enum ChaptersCommand {
    /// List chapters and their diff against the imported source.
    Show {
        book_id: String,
        #[arg(long)]
        json: bool,
    },
    /// Move a chapter up or down.
    Move {
        book_id: String,
        index: u32,
        #[arg(long, default_value = "up", value_parser = ["up", "down"])]
        direction: String,
    },
    /// Merge a chapter with the next one.
    Merge { book_id: String, index: u32 },
    /// Split a chapter before the given 1-based sentence number.
    Split {
        book_id: String,
        index: u32,
        #[arg(long)]
        at: u32,
        #[arg(long)]
        title: Option<String>,
    },
}

#[derive(Subcommand)]
enum Command {
    /// Open the desktop workshop UI.
    Ui,
    /// Configure multi-voice casting per chapter, sentence and dialogue.
    Cast {
        #[command(subcommand)]
        command: CastCommand,
    },
    /// Manage a book's pronunciation dictionary.
    Pronounce {
        #[command(subcommand)]
        command: PronounceCommand,
    },
    /// Merge, split or reorder chapters and inspect their diff.
    Chapters {
        #[command(subcommand)]
        command: ChaptersCommand,
    },
    /// Build or refresh the peak waveform of a converted bundle.
    Waveform {
        book_id: String,
        #[arg(long, default_value_t = 600)]
        buckets: usize,
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        json: bool,
    },
    /// Check for updates or install the latest release.
    Update {
        #[command(subcommand)]
        command: UpdateCommand,
    },
    /// Convert every selected book with the same voice and settings.
    Batch {
        /// Only books whose language matches this tag (for example es or es-ES).
        #[arg(long)]
        language: Option<String>,
        #[arg(long)]
        voice: Option<String>,
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        /// Parent folder; each book is written to <out>/<slug>/.
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        bitrate: Option<String>,
        #[arg(long)]
        keep_temp: bool,
        /// Overwrite bundles that already exist.
        #[arg(long)]
        force: bool,
        /// Optional background audio file mixed under the speech with ducking.
        #[arg(long)]
        background: Option<PathBuf>,
        /// Background gain relative to speech, 0.0..1.0.
        #[arg(long, default_value_t = 0.15)]
        background_volume: f32,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        quiet: bool,
    },
    /// Import an EPUB or PDF into the library. Scanned PDFs use OCR.
    Import {
        path: PathBuf,
        /// Tesseract language code for OCR (for example spa or eng).
        #[arg(long)]
        ocr_language: Option<String>,
        /// Do not run OCR; reject PDFs without a text layer.
        #[arg(long)]
        no_ocr: bool,
        #[arg(long)]
        json: bool,
    },
    /// Inspect or delete the library.
    Library {
        #[command(subcommand)]
        command: LibraryCommand,
    },
    /// List, download or install Piper voices.
    Voices {
        #[command(subcommand)]
        command: VoicesCommand,
    },
    /// Export a converted bundle to a folder, a zip or a one-time LAN link.
    Export {
        book_id: String,
        /// Destination folder for the bundle and its zip.
        #[arg(long)]
        to: Option<PathBuf>,
        /// Also write <book>.zip next to the bundle folder.
        #[arg(long)]
        zip: bool,
        /// Replace an existing export.
        #[arg(long)]
        force: bool,
        /// Also write Android/Áurea camelCase sidecars into android/.
        #[arg(long)]
        android_sidecars: bool,
        /// Serve the bundle once over the LAN instead of writing to disk.
        #[arg(long)]
        serve: bool,
        /// Seconds before the LAN link expires.
        #[arg(long, default_value_t = 600)]
        timeout: u64,
        /// Bundle folder/zip, or a single M4B/MP3 audiobook file.
        #[arg(long, default_value = "bundle", value_parser = ["bundle", "m4b", "mp3"])]
        format: String,
        #[arg(long)]
        json: bool,
    },
    /// Manage the app-managed Piper runtime.
    Piper {
        #[command(subcommand)]
        command: PiperCommand,
    },
    /// Convert a book with a Piper voice.
    Convert {
        book_id: String,
        #[arg(long)]
        voice: Option<String>,
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        bitrate: Option<String>,
        #[arg(long)]
        keep_temp: bool,
        /// Overwrite an existing bundle.
        #[arg(long)]
        force: bool,
        /// Optional background audio file mixed under the speech with ducking.
        #[arg(long)]
        background: Option<PathBuf>,
        /// Background gain relative to speech, 0.0..1.0.
        #[arg(long, default_value_t = 0.15)]
        background_volume: f32,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        quiet: bool,
    },
    /// List conversion jobs or show one.
    Jobs {
        #[command(subcommand)]
        command: JobsCommand,
    },
    /// Serve the MCP stdio server.
    Mcp {
        /// Allow tools that change state, such as convert_book.
        #[arg(long)]
        allow_write: bool,
    },
    /// Inspect the built-in and configured AI providers.
    Providers {
        #[command(subcommand)]
        command: ProvidersCommand,
    },
    /// List known AI models without calling a provider.
    Models {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Send one message to an AI provider. The mock provider needs no key.
    Chat {
        prompt: String,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Print the binary version.
    Version {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum LibraryCommand {
    /// List every book.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show one book with its chapters and jobs.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Delete a book and its library folder.
    Delete {
        id: String,
        /// Confirm the deletion; without it the command refuses.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum VoicesCommand {
    /// List installed Piper voices.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Install a local voice folder (ONNX model plus JSON config).
    Install {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Browse the downloadable voice catalog.
    Catalog {
        /// Re-download the catalog index.
        #[arg(long)]
        refresh: bool,
        /// Filter by language code or family, for example es or es_ES.
        #[arg(long)]
        language: Option<String>,
        /// Filter by id, language or quality.
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Download a voice from the catalog into the workspace.
    Download {
        id: String,
        /// Re-download the catalog index first.
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        json: bool,
    },
    /// Remove an installed voice from the workspace.
    Remove {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum PiperCommand {
    /// Download and install the app-managed Piper runtime.
    Install {
        #[arg(long)]
        force: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show whether a Piper runtime is available.
    Status {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum JobsCommand {
    /// List conversion jobs.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show one conversion job and its chapters.
    Status {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Remove a paused, failed or finished job from the press log.
    Remove {
        id: String,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ProvidersCommand {
    /// List providers.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Check whether a provider is configured. It never prints the key.
    Test {
        provider: String,
        #[arg(long)]
        json: bool,
    },
    /// Store an API key in the OS keyring. Reads the key from stdin unless
    /// --from-env names an environment variable.
    SetKey {
        provider: String,
        #[arg(long, value_name = "ENV")]
        from_env: Option<String>,
    },
    /// Remove a provider API key from the OS keyring.
    DeleteKey { provider: String },
}

/// A CLI error that preserves the exit code of the layer that produced it.
enum CliError {
    Core(CoreError),
    Ai(AiError),
}

impl CliError {
    fn exit_code(&self) -> u8 {
        match self {
            Self::Core(error) => error.exit_code(),
            Self::Ai(error) => error.exit_code(),
        }
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Core(error) => error.fmt(formatter),
            Self::Ai(error) => error.fmt(formatter),
        }
    }
}

impl From<CoreError> for CliError {
    fn from(error: CoreError) -> Self {
        Self::Core(error)
    }
}

impl From<AiError> for CliError {
    fn from(error: AiError) -> Self {
        Self::Ai(error)
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}

async fn run(cli: Cli) -> Result<(), CliError> {
    let Cli {
        data_dir,
        config: config_path,
        command,
    } = cli;
    let workspace = Workspace::new(data_dir)?;
    match aurea_pipeline::install_bundled_voices(&workspace) {
        Ok(0) => {}
        Ok(count) => eprintln!("Installed {count} bundled voice(s)"),
        Err(error) => eprintln!("warning: cannot install the bundled voice: {error}"),
    }
    let Some(command) = command else {
        aurea_ui::run(workspace)?;
        return Ok(());
    };
    match command {
        Command::Ui => {
            aurea_ui::run(workspace)?;
            Ok(())
        }
        Command::Cast { command } => {
            match command {
                CastCommand::Show { book_id, json } => {
                    commands::cast::show(&workspace, &book_id, json)?;
                }
                CastCommand::Dialogue {
                    book_id,
                    voice,
                    json,
                } => {
                    commands::cast::dialogue(&workspace, &book_id, &voice, json)?;
                }
                CastCommand::Chapter {
                    book_id,
                    index,
                    voice,
                    json,
                } => {
                    commands::cast::chapter(&workspace, &book_id, index, &voice, json)?;
                }
                CastCommand::Sentence {
                    book_id,
                    chapter,
                    sentence,
                    voice,
                    json,
                } => {
                    commands::cast::sentence(
                        &workspace, &book_id, chapter, sentence, &voice, json,
                    )?;
                }
            }
            Ok(())
        }
        Command::Pronounce { command } => {
            match command {
                PronounceCommand::List { book_id, json } => {
                    commands::pronounce::list(&workspace, &book_id, json)?;
                }
                PronounceCommand::Set {
                    book_id,
                    pattern,
                    replacement,
                    json,
                } => {
                    commands::pronounce::set(&workspace, &book_id, &pattern, &replacement, json)?;
                }
                PronounceCommand::Remove { book_id, pattern } => {
                    commands::pronounce::remove(&workspace, &book_id, &pattern)?;
                }
            }
            Ok(())
        }
        Command::Chapters { command } => {
            match command {
                ChaptersCommand::Show { book_id, json } => {
                    commands::chapters::show(&workspace, &book_id, json)?;
                }
                ChaptersCommand::Move {
                    book_id,
                    index,
                    direction,
                } => {
                    commands::chapters::move_chapter(&workspace, &book_id, index, &direction)?;
                }
                ChaptersCommand::Merge { book_id, index } => {
                    commands::chapters::merge(&workspace, &book_id, index)?;
                }
                ChaptersCommand::Split {
                    book_id,
                    index,
                    at,
                    title,
                } => {
                    commands::chapters::split(&workspace, &book_id, index, at, title.as_deref())?;
                }
            }
            Ok(())
        }
        Command::Waveform {
            book_id,
            buckets,
            refresh,
            json,
        } => {
            commands::waveform::run(
                &workspace,
                commands::waveform::WaveformSettings {
                    book_id,
                    buckets,
                    refresh,
                    json,
                },
            )?;
            Ok(())
        }
        Command::Update { command } => {
            match command {
                UpdateCommand::Check { json } => commands::update::check(json)?,
                UpdateCommand::Install { json } => commands::update::install(json)?,
            }
            Ok(())
        }
        Command::Batch {
            language,
            voice,
            speed,
            out,
            bitrate,
            keep_temp,
            force,
            background,
            background_volume,
            json,
            quiet,
        } => {
            commands::batch::run(
                &workspace,
                commands::batch::BatchSettings {
                    language,
                    voice,
                    speed,
                    out,
                    bitrate,
                    keep_temp,
                    force,
                    background,
                    background_volume,
                    json,
                    quiet,
                },
            )?;
            Ok(())
        }
        Command::Import {
            path,
            ocr_language,
            no_ocr,
            json,
        } => {
            commands::import::run(&workspace, &path, ocr_language.as_deref(), no_ocr, json)?;
            Ok(())
        }
        Command::Library { command } => match command {
            LibraryCommand::List { json } => {
                commands::library::list(&workspace, json)?;
                Ok(())
            }
            LibraryCommand::Show { id, json } => {
                commands::library::show(&workspace, &id, json)?;
                Ok(())
            }
            LibraryCommand::Delete { id, yes } => {
                commands::library::delete(&workspace, &id, yes)?;
                Ok(())
            }
        },
        Command::Voices { command } => match command {
            VoicesCommand::List { json } => {
                commands::voices::list(&workspace, json)?;
                Ok(())
            }
            VoicesCommand::Install { path, json } => {
                commands::voices::install(&workspace, &path, json)?;
                Ok(())
            }
            VoicesCommand::Catalog {
                refresh,
                language,
                search,
                json,
            } => {
                commands::voices::catalog(
                    &workspace,
                    refresh,
                    language.as_deref(),
                    search.as_deref(),
                    json,
                )?;
                Ok(())
            }
            VoicesCommand::Download { id, refresh, json } => {
                commands::voices::download(&workspace, &id, refresh, json)?;
                Ok(())
            }
            VoicesCommand::Remove { id, json } => {
                commands::voices::remove(&workspace, &id, json)?;
                Ok(())
            }
        },
        Command::Export {
            book_id,
            to,
            zip,
            force,
            android_sidecars,
            serve,
            timeout,
            format,
            json,
        } => {
            commands::export::run(
                &workspace,
                commands::export::ExportOptions {
                    book_id,
                    to,
                    zip,
                    force,
                    android_sidecars,
                    serve,
                    timeout,
                    format,
                    json,
                },
            )?;
            Ok(())
        }
        Command::Piper { command } => match command {
            PiperCommand::Install { force, json } => {
                commands::voices::piper_install(&workspace, force, json)?;
                Ok(())
            }
            PiperCommand::Status { json } => {
                commands::voices::piper_status(&workspace, json)?;
                Ok(())
            }
        },
        Command::Convert {
            book_id,
            voice,
            speed,
            out,
            bitrate,
            keep_temp,
            force,
            background,
            background_volume,
            json,
            quiet,
        } => {
            commands::convert::run(
                &workspace,
                &book_id,
                commands::convert::ConvertSettings {
                    voice,
                    speed,
                    out,
                    bitrate,
                    keep_temp,
                    force,
                    background,
                    background_volume,
                    json,
                    quiet,
                },
            )?;
            Ok(())
        }
        Command::Mcp { allow_write } => {
            let config = aurea_mcp::ServerConfig {
                db_path: workspace.db_path(),
                voices_dir: workspace.voices_dir(),
                output_dir: workspace.output_dir(),
                temp_dir: workspace.temp_dir(),
                bin_dir: workspace.bin_dir(),
            };
            aurea_mcp::serve(&config, allow_write)?;
            Ok(())
        }
        Command::Jobs { command } => match command {
            JobsCommand::List { json } => {
                commands::jobs::list(&workspace, json)?;
                Ok(())
            }
            JobsCommand::Status { id, json } => {
                commands::jobs::status(&workspace, &id, json)?;
                Ok(())
            }
            JobsCommand::Remove { id, json } => {
                commands::jobs::remove(&workspace, &id, json)?;
                Ok(())
            }
        },
        Command::Version { json: as_json } => {
            if as_json {
                println!(
                    "{}",
                    json!({"name": "aurea-studio", "version": env!("CARGO_PKG_VERSION")})
                );
            } else {
                println!("aurea-studio {}", env!("CARGO_PKG_VERSION"));
            }
            Ok(())
        }
        Command::Providers { command } => {
            let registry = registry(config_path)?;
            match command {
                ProvidersCommand::List { json: as_json } => {
                    let entries: Vec<_> = registry
                        .provider_ids()
                        .into_iter()
                        .filter_map(|id| registry.provider_config(&id).ok())
                        .map(|provider| {
                            json!({
                                "id": provider.id,
                                "type": provider.provider_type.as_str(),
                                "base_url": provider.base_url,
                                "models": provider.models,
                                "api_key_env": provider.api_key_env,
                                "has_key": registry.has_key(&provider.id),
                            })
                        })
                        .collect();
                    if as_json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&entries).unwrap_or_default()
                        );
                    } else {
                        println!("{:<12} {:<20} {:<5} BASE URL", "ID", "TYPE", "KEY");
                        for entry in entries {
                            println!(
                                "{:<12} {:<20} {:<5} {}",
                                entry["id"].as_str().unwrap_or("-"),
                                entry["type"].as_str().unwrap_or("-"),
                                if entry["has_key"].as_bool().unwrap_or(false) {
                                    "yes"
                                } else {
                                    "no"
                                },
                                entry["base_url"].as_str().unwrap_or("-"),
                            );
                        }
                    }
                    Ok(())
                }
                ProvidersCommand::SetKey { provider, from_env } => {
                    let key = read_secret(from_env.as_deref())?;
                    registry.set_key(&provider, &key)?;
                    println!("Stored the API key for {provider} in the OS keyring");
                    Ok(())
                }
                ProvidersCommand::DeleteKey { provider } => {
                    registry.delete_key(&provider)?;
                    println!("Removed the API key for {provider}");
                    Ok(())
                }
                ProvidersCommand::Test {
                    provider,
                    json: as_json,
                } => {
                    let result = registry.probe(&provider).await?;
                    if as_json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&result).unwrap_or_default()
                        );
                    } else {
                        let state = if result.ok { "ok" } else { "not ready" };
                        println!("{}: {state} - {}", result.provider, result.message);
                    }
                    if !result.ok {
                        return Err(AiError::Unavailable(result.message).into());
                    }
                    Ok(())
                }
            }
        }
        Command::Models {
            provider,
            json: as_json,
        } => {
            let registry = registry(config_path)?;
            let models = registry.models(provider.as_deref()).await?;
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&models).unwrap_or_default()
                );
            } else {
                println!("{:<12} MODEL", "PROVIDER");
                for model in models {
                    println!("{:<12} {}", model.provider, model.id);
                }
            }
            Ok(())
        }
        Command::Chat {
            prompt,
            provider,
            model,
            json: as_json,
        } => {
            let registry = registry(config_path)?;
            let messages = vec![Message::user(prompt)];
            let response = registry
                .chat(messages, provider.as_deref(), model.as_deref(), None, None)
                .await?;
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&response).unwrap_or_default()
                );
            } else {
                println!("{}", response.text);
            }
            Ok(())
        }
    }
}

fn read_secret(from_env: Option<&str>) -> Result<String, AiError> {
    let raw = match from_env {
        Some(variable) => std::env::var(variable)
            .map_err(|_| AiError::Config(format!("environment variable {variable} is not set")))?,
        None => {
            let mut buffer = String::new();
            std::io::stdin()
                .read_to_string(&mut buffer)
                .map_err(|error| {
                    AiError::Config(format!("cannot read the key from stdin: {error}"))
                })?;
            buffer
        }
    };
    let key = raw.trim().to_owned();
    if key.is_empty() {
        return Err(AiError::InvalidInput("the API key is empty".to_owned()));
    }
    Ok(key)
}

fn registry(config_path: Option<PathBuf>) -> Result<ProviderRegistry, AiError> {
    let config = match config_path {
        Some(path) => AppConfig::load(&path)?,
        None => AppConfig::default(),
    };
    let store: Arc<dyn SecretStore> = Arc::new(ChainStore::new(vec![
        Box::new(KeyringStore::default()),
        Box::new(EnvStore::new()),
    ]));
    Ok(ProviderRegistry::new(config, store))
}
