use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use ai_core::{AiError, AppConfig, ChainStore, EnvStore, Message, ProviderRegistry, SecretStore};
use clap::{Parser, Subcommand};
use serde_json::json;

#[derive(Parser)]
#[command(
    name = "aurea-studio",
    version,
    about = "Aurea Studio: prepare audiobooks locally, then send them to Aurea"
)]
struct Cli {
    #[arg(
        long,
        global = true,
        value_name = "PATH",
        help = "JSON configuration file"
    )]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inspect the built-in and configured providers.
    Providers {
        #[command(subcommand)]
        command: ProvidersCommand,
    },
    /// List known models without calling a provider.
    Models {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Send one message to a provider. The mock provider needs no key.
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

async fn run(cli: Cli) -> Result<(), AiError> {
    let Cli {
        config: config_path,
        command,
    } = cli;
    let config = match config_path {
        Some(path) => AppConfig::load(&path)?,
        None => AppConfig::default(),
    };
    let store: Arc<dyn SecretStore> = Arc::new(ChainStore::new(vec![Box::new(EnvStore::new())]));
    let registry = ProviderRegistry::new(config, store);

    match command {
        Command::Version { json: as_json } => {
            if as_json {
                println!(
                    "{}",
                    json!({"name": "aurea-studio", "version": env!("CARGO_PKG_VERSION")})
                );
            } else {
                println!("aurea-studio {}", env!("CARGO_PKG_VERSION"));
            }
        }
        Command::Providers { command } => match command {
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
                        })
                    })
                    .collect();
                if as_json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&entries).unwrap_or_default()
                    );
                } else {
                    println!("{:<12} {:<20} BASE URL", "ID", "TYPE");
                    for entry in entries {
                        println!(
                            "{:<12} {:<20} {}",
                            entry["id"].as_str().unwrap_or("-"),
                            entry["type"].as_str().unwrap_or("-"),
                            entry["base_url"].as_str().unwrap_or("-"),
                        );
                    }
                }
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
                    return Err(AiError::Unavailable(result.message));
                }
            }
        },
        Command::Models {
            provider,
            json: as_json,
        } => {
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
        }
        Command::Chat {
            prompt,
            provider,
            model,
            json: as_json,
        } => {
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
        }
    }
    Ok(())
}
