use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use serde_json::{json, Value};

use crate::adapters::HttpAdapter;
use crate::config::ProviderConfig;
use crate::error::AiError;
use crate::provider::{ProbeResult, Provider};
use crate::types::{ChatRequest, ChatResponse, ModelInfo, Role, Usage};

const ANTHROPIC_VERSION: &str = "2023-06-01";

pub struct AnthropicProvider {
    http: HttpAdapter,
}

impl AnthropicProvider {
    pub fn new(
        config: ProviderConfig,
        api_key: Option<String>,
        client: Option<reqwest::Client>,
    ) -> Self {
        Self {
            http: HttpAdapter::new(config, api_key, client),
        }
    }

    fn headers(&self) -> Result<HeaderMap, AiError> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            HeaderName::from_static("anthropic-version"),
            HeaderValue::from_static(ANTHROPIC_VERSION),
        );
        if let Some(key) = &self.http.api_key {
            let value = HeaderValue::from_str(key)
                .map_err(|_| AiError::Config("invalid characters in API key".to_string()))?;
            headers.insert(HeaderName::from_static("x-api-key"), value);
        }
        Ok(headers)
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn id(&self) -> &str {
        &self.http.config().id
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, AiError> {
        self.http.require_key()?;
        let model = self.http.require_model(&request)?;
        let system: Vec<&str> = request
            .messages
            .iter()
            .filter(|message| message.role == Role::System)
            .map(|message| message.content.as_str())
            .collect();
        let messages: Vec<Value> = request
            .messages
            .iter()
            .filter(|message| message.role != Role::System)
            .map(|message| {
                json!({
                    "role": if message.role == Role::Assistant { "assistant" } else { "user" },
                    "content": message.content,
                })
            })
            .collect();
        let mut body = json!({
            "model": model,
            "max_tokens": request.max_tokens.unwrap_or(1024),
            "messages": messages,
        });
        if !system.is_empty() {
            body["system"] = json!(system.join("\n\n"));
        }
        if let Some(temperature) = request.temperature {
            body["temperature"] = json!(temperature);
        }
        let data = self
            .http
            .post_json("/v1/messages", &body, self.headers()?)
            .await?;
        let blocks = data
            .get("content")
            .and_then(Value::as_array)
            .ok_or_else(|| AiError::InvalidResponse("missing content blocks".to_string()))?;
        let text: String = blocks
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect();
        if text.is_empty() {
            return Err(AiError::InvalidResponse(format!(
                "{} returned no text",
                self.id()
            )));
        }
        let input_tokens = data
            .pointer("/usage/input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let output_tokens = data
            .pointer("/usage/output_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        Ok(ChatResponse {
            provider: self.id().to_string(),
            model: data
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&model)
                .to_string(),
            text,
            usage: Usage {
                input_tokens,
                output_tokens,
                total_tokens: input_tokens + output_tokens,
            },
            finish_reason: data
                .get("stop_reason")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, AiError> {
        Ok(self
            .http
            .config()
            .models
            .iter()
            .map(|model| ModelInfo {
                id: model.clone(),
                provider: self.id().to_string(),
                context_window: None,
                capabilities: self.http.config().capabilities.clone(),
                verified: true,
            })
            .collect())
    }

    async fn test(&self) -> Result<ProbeResult, AiError> {
        Ok(self.http.probe())
    }
}
