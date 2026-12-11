use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::AiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderType {
    OpenaiCompatible,
    Anthropic,
    Gemini,
}

impl ProviderType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OpenaiCompatible => "openai-compatible",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub id: String,
    #[serde(rename = "type", default = "default_provider_type")]
    pub provider_type: ProviderType,
    pub base_url: String,
    #[serde(default)]
    pub api_key_env: Option<String>,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default = "default_capabilities")]
    pub capabilities: Vec<String>,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default)]
    pub default_model: Option<String>,
}

fn default_provider_type() -> ProviderType {
    ProviderType::OpenaiCompatible
}

fn default_capabilities() -> Vec<String> {
    vec!["chat".to_string()]
}

fn default_timeout_ms() -> u64 {
    60_000
}

fn default_max_retries() -> u32 {
    2
}

impl ProviderConfig {
    pub fn new(
        id: &str,
        provider_type: ProviderType,
        base_url: &str,
        api_key_env: Option<&str>,
        models: &[&str],
        default_model: Option<&str>,
    ) -> Self {
        Self {
            id: id.to_string(),
            provider_type,
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key_env: api_key_env.map(str::to_string),
            models: models.iter().map(|model| model.to_string()).collect(),
            capabilities: default_capabilities(),
            timeout_ms: default_timeout_ms(),
            max_retries: default_max_retries(),
            default_model: default_model.map(str::to_string),
        }
    }

    pub fn effective_model(&self, requested: Option<&str>) -> Result<String, AiError> {
        requested
            .map(str::to_string)
            .or_else(|| self.default_model.clone())
            .ok_or_else(|| {
                AiError::InvalidInput(format!("select a model for provider {}", self.id))
            })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
    #[serde(default = "default_provider")]
    pub default_provider: String,
    #[serde(default = "default_model")]
    pub default_model: String,
}

fn default_provider() -> String {
    "mock".to_string()
}

fn default_model() -> String {
    "mock-1".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            providers: BTreeMap::new(),
            default_provider: default_provider(),
            default_model: default_model(),
        }
    }
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self, AiError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)
            .map_err(|error| AiError::Config(format!("cannot read {}: {error}", path.display())))?;
        serde_json::from_str(&raw)
            .map_err(|error| AiError::Config(format!("invalid config {}: {error}", path.display())))
    }

    pub fn merged_providers(&self) -> BTreeMap<String, ProviderConfig> {
        let mut providers = builtin_providers();
        for (id, provider) in &self.providers {
            providers.insert(id.clone(), provider.clone());
        }
        providers
    }

    pub fn provider(&self, id: &str) -> Result<ProviderConfig, AiError> {
        self.merged_providers()
            .get(id)
            .cloned()
            .ok_or_else(|| AiError::UnsupportedProvider(id.to_string()))
    }

    pub fn effective_provider<'a>(&'a self, requested: Option<&'a str>) -> &'a str {
        requested.unwrap_or(&self.default_provider)
    }

    pub fn effective_model(
        &self,
        provider: &str,
        requested: Option<&str>,
    ) -> Result<String, AiError> {
        if let Some(model) = requested {
            return Ok(model.to_string());
        }
        let config = self.provider(provider)?;
        config.effective_model(None)
    }
}

pub fn builtin_providers() -> BTreeMap<String, ProviderConfig> {
    let mut providers = BTreeMap::new();
    let mut add = |provider: ProviderConfig| {
        providers.insert(provider.id.clone(), provider);
    };

    add(ProviderConfig::new(
        "mock",
        ProviderType::OpenaiCompatible,
        "http://mock.invalid",
        None,
        &["mock-1"],
        Some("mock-1"),
    ));
    add(ProviderConfig::new(
        "openai",
        ProviderType::OpenaiCompatible,
        "https://api.openai.com/v1",
        Some("OPENAI_API_KEY"),
        &["gpt-4.1-mini", "gpt-4.1"],
        Some("gpt-4.1-mini"),
    ));
    add(ProviderConfig::new(
        "anthropic",
        ProviderType::Anthropic,
        "https://api.anthropic.com",
        Some("ANTHROPIC_API_KEY"),
        &["claude-sonnet-4-5", "claude-haiku-4-5"],
        Some("claude-sonnet-4-5"),
    ));
    add(ProviderConfig::new(
        "gemini",
        ProviderType::Gemini,
        "https://generativelanguage.googleapis.com",
        Some("GEMINI_API_KEY"),
        &["gemini-2.5-pro", "gemini-2.5-flash"],
        Some("gemini-2.5-flash"),
    ));
    add(ProviderConfig::new(
        "openrouter",
        ProviderType::OpenaiCompatible,
        "https://openrouter.ai/api/v1",
        Some("OPENROUTER_API_KEY"),
        &["openai/gpt-4.1-mini", "anthropic/claude-sonnet-4-5"],
        Some("openai/gpt-4.1-mini"),
    ));
    add(ProviderConfig::new(
        "groq",
        ProviderType::OpenaiCompatible,
        "https://api.groq.com/openai/v1",
        Some("GROQ_API_KEY"),
        &["llama-3.3-70b-versatile"],
        Some("llama-3.3-70b-versatile"),
    ));
    add(ProviderConfig::new(
        "deepseek",
        ProviderType::OpenaiCompatible,
        "https://api.deepseek.com/v1",
        Some("DEEPSEEK_API_KEY"),
        &["deepseek-chat", "deepseek-reasoner"],
        Some("deepseek-chat"),
    ));
    add(ProviderConfig::new(
        "mistral",
        ProviderType::OpenaiCompatible,
        "https://api.mistral.ai/v1",
        Some("MISTRAL_API_KEY"),
        &["mistral-large-latest", "mistral-small-latest"],
        Some("mistral-small-latest"),
    ));
    add(ProviderConfig::new(
        "together",
        ProviderType::OpenaiCompatible,
        "https://api.together.xyz/v1",
        Some("TOGETHER_API_KEY"),
        &["meta-llama/Llama-3.3-70B-Instruct-Turbo"],
        Some("meta-llama/Llama-3.3-70B-Instruct-Turbo"),
    ));
    add(ProviderConfig::new(
        "opencode",
        ProviderType::OpenaiCompatible,
        "https://opencode.ai/zen/v1",
        Some("OPENCODE_API_KEY"),
        &[],
        None,
    ));
    add(ProviderConfig::new(
        "ollama",
        ProviderType::OpenaiCompatible,
        "http://127.0.0.1:11434/v1",
        None,
        &["llama3.2", "qwen2.5"],
        Some("llama3.2"),
    ));
    add(ProviderConfig::new(
        "lmstudio",
        ProviderType::OpenaiCompatible,
        "http://127.0.0.1:1234/v1",
        None,
        &["local-model"],
        Some("local-model"),
    ));
    providers
}
