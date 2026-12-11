use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::adapters::{AnthropicProvider, GeminiProvider, MockProvider, OpenAiCompatibleProvider};
use crate::config::{AppConfig, ProviderConfig, ProviderType};
use crate::error::AiError;
use crate::keyring::SecretStore;
use crate::provider::{ProbeResult, Provider};
use crate::types::{ChatRequest, ChatResponse, Message, ModelInfo};

pub struct ProviderRegistry {
    config: AppConfig,
    store: Arc<dyn SecretStore>,
    client: Option<reqwest::Client>,
    configs: BTreeMap<String, ProviderConfig>,
    providers: Mutex<std::collections::HashMap<String, Arc<dyn Provider>>>,
}

impl ProviderRegistry {
    pub fn new(config: AppConfig, store: Arc<dyn SecretStore>) -> Self {
        Self::with_client(config, store, None)
    }

    pub fn with_client(
        config: AppConfig,
        store: Arc<dyn SecretStore>,
        client: Option<reqwest::Client>,
    ) -> Self {
        let configs = config.merged_providers();
        let mut providers: std::collections::HashMap<String, Arc<dyn Provider>> =
            std::collections::HashMap::new();
        providers.insert("mock".to_string(), Arc::new(MockProvider::new()));
        Self {
            config,
            store,
            client,
            configs,
            providers: Mutex::new(providers),
        }
    }

    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    pub fn provider_ids(&self) -> Vec<String> {
        let mut ids = vec!["mock".to_string()];
        ids.extend(
            self.configs
                .keys()
                .filter(|id| id.as_str() != "mock")
                .cloned(),
        );
        ids
    }

    /// True when the keyring or an environment variable already holds a key.
    pub fn has_key(&self, id: &str) -> bool {
        self.provider_config(id)
            .ok()
            .and_then(|config| self.resolve_key(&config))
            .is_some()
    }

    /// Stores an API key in the OS keyring through the configured store.
    pub fn set_key(&self, id: &str, value: &str) -> Result<(), AiError> {
        self.provider_config(id)?;
        self.store.set(id, value)
    }

    pub fn delete_key(&self, id: &str) -> Result<(), AiError> {
        self.provider_config(id)?;
        self.store.delete(id)
    }

    pub fn provider_config(&self, id: &str) -> Result<ProviderConfig, AiError> {
        self.configs
            .get(id)
            .cloned()
            .ok_or_else(|| AiError::UnsupportedProvider(id.to_string()))
    }

    fn resolve_key(&self, config: &ProviderConfig) -> Option<String> {
        self.store.get(&config.id).or_else(|| {
            config
                .api_key_env
                .as_ref()
                .and_then(|env| std::env::var(env).ok())
                .filter(|value| !value.is_empty())
        })
    }

    fn build(&self, config: &ProviderConfig) -> Result<Arc<dyn Provider>, AiError> {
        let key = self.resolve_key(config);
        let provider: Arc<dyn Provider> = match config.provider_type {
            ProviderType::Anthropic => Arc::new(AnthropicProvider::new(
                config.clone(),
                key,
                self.client.clone(),
            )),
            ProviderType::Gemini => Arc::new(GeminiProvider::new(
                config.clone(),
                key,
                self.client.clone(),
            )),
            ProviderType::OpenaiCompatible => Arc::new(OpenAiCompatibleProvider::new(
                config.clone(),
                key,
                self.client.clone(),
            )),
        };
        Ok(provider)
    }

    pub fn provider(&self, id: &str) -> Result<Arc<dyn Provider>, AiError> {
        let mut providers = self
            .providers
            .lock()
            .map_err(|_| AiError::Config("provider registry lock poisoned".to_string()))?;
        if let Some(provider) = providers.get(id) {
            return Ok(provider.clone());
        }
        let config = self.provider_config(id)?;
        let provider = self.build(&config)?;
        providers.insert(id.to_string(), provider.clone());
        Ok(provider)
    }

    pub async fn chat(
        &self,
        messages: Vec<Message>,
        provider: Option<&str>,
        model: Option<&str>,
        temperature: Option<f32>,
        max_tokens: Option<u32>,
    ) -> Result<ChatResponse, AiError> {
        let id = self.config.effective_provider(provider);
        let model = self.config.effective_model(id, model)?;
        let request = ChatRequest {
            model,
            messages,
            temperature,
            max_tokens,
            response_schema: None,
        };
        self.provider(id)?.chat(request).await
    }

    pub async fn models(&self, provider: Option<&str>) -> Result<Vec<ModelInfo>, AiError> {
        if let Some(id) = provider {
            return self.provider(id)?.list_models().await;
        }
        let mut result = self.provider("mock")?.list_models().await?;
        for (id, config) in &self.configs {
            if id == "mock" {
                continue;
            }
            result.extend(config.models.iter().map(|model| ModelInfo {
                id: model.clone(),
                provider: id.clone(),
                context_window: None,
                capabilities: config.capabilities.clone(),
                verified: true,
            }));
        }
        Ok(result)
    }

    pub async fn probe(&self, provider: &str) -> Result<ProbeResult, AiError> {
        self.provider(provider)?.test().await
    }
}
