use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde_json::{json, Value};

use crate::adapters::HttpAdapter;
use crate::config::ProviderConfig;
use crate::error::AiError;
use crate::provider::{ProbeResult, Provider};
use crate::types::{ChatRequest, ChatResponse, ModelInfo, Usage};

pub struct OpenAiCompatibleProvider {
    http: HttpAdapter,
}

impl OpenAiCompatibleProvider {
    pub fn new(
        config: ProviderConfig,
        api_key: Option<String>,
        client: Option<reqwest::Client>,
    ) -> Self {
        Self {
            http: HttpAdapter::new(config, api_key, client),
        }
    }
}

#[async_trait]
impl Provider for OpenAiCompatibleProvider {
    fn id(&self) -> &str {
        &self.http.config().id
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, AiError> {
        self.http.require_key()?;
        let model = self.http.require_model(&request)?;
        let messages: Vec<Value> = request
            .messages
            .iter()
            .map(|message| {
                let mut value = json!({
                    "role": message.role,
                    "content": message.content,
                });
                if let Some(name) = &message.name {
                    value["name"] = json!(name);
                }
                value
            })
            .collect();
        let mut body = json!({"model": model, "messages": messages});
        if let Some(temperature) = request.temperature {
            body["temperature"] = json!(temperature);
        }
        if let Some(max_tokens) = request.max_tokens {
            body["max_tokens"] = json!(max_tokens);
        }
        let headers = self.headers()?;
        let data = self
            .http
            .post_json("/chat/completions", &body, headers)
            .await?;
        let text = content_text(data.pointer("/choices/0/message/content"))
            .ok_or_else(|| AiError::InvalidResponse(format!("{} returned no text", self.id())))?;
        let usage = Usage {
            input_tokens: data
                .pointer("/usage/prompt_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            output_tokens: data
                .pointer("/usage/completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            total_tokens: data
                .pointer("/usage/total_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        };
        Ok(ChatResponse {
            provider: self.id().to_string(),
            model: data
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&model)
                .to_string(),
            text,
            usage,
            finish_reason: data
                .pointer("/choices/0/finish_reason")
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

impl OpenAiCompatibleProvider {
    fn headers(&self) -> Result<HeaderMap, AiError> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(key) = &self.http.api_key {
            let value = format!("Bearer {key}")
                .parse()
                .map_err(|_| AiError::Config("invalid characters in API key".to_string()))?;
            headers.insert(AUTHORIZATION, value);
        }
        Ok(headers)
    }
}

fn content_text(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Array(parts)) => {
            let text: String = parts
                .iter()
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        }
        _ => None,
    }
}
