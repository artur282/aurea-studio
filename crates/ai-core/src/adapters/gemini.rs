use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use serde_json::{json, Value};

use crate::adapters::HttpAdapter;
use crate::config::ProviderConfig;
use crate::error::AiError;
use crate::provider::{ProbeResult, Provider};
use crate::types::{ChatRequest, ChatResponse, ModelInfo, Role, Usage};

pub struct GeminiProvider {
    http: HttpAdapter,
}

impl GeminiProvider {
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
        if let Some(key) = &self.http.api_key {
            let value = HeaderValue::from_str(key)
                .map_err(|_| AiError::Config("invalid characters in API key".to_string()))?;
            headers.insert(HeaderName::from_static("x-goog-api-key"), value);
        }
        Ok(headers)
    }
}

#[async_trait]
impl Provider for GeminiProvider {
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
        let contents: Vec<Value> = request
            .messages
            .iter()
            .filter(|message| message.role != Role::System)
            .map(|message| {
                json!({
                    "role": if message.role == Role::Assistant { "model" } else { "user" },
                    "parts": [{"text": message.content}],
                })
            })
            .collect();
        let mut body = json!({"contents": contents});
        if !system.is_empty() {
            body["systemInstruction"] = json!({"parts": [{"text": system.join("\n\n")}]});
        }
        if let Some(temperature) = request.temperature {
            body["generationConfig"] = json!({"temperature": temperature});
        }
        let path = format!("/v1beta/models/{model}:generateContent");
        let data = self.http.post_json(&path, &body, self.headers()?).await?;
        let candidates = data
            .get("candidates")
            .and_then(Value::as_array)
            .ok_or_else(|| AiError::InvalidResponse("missing candidates".to_string()))?;
        let candidate = candidates
            .first()
            .ok_or_else(|| AiError::InvalidResponse("empty candidates".to_string()))?;
        let text: String = candidate
            .pointer("/content/parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|part| part.get("text").and_then(Value::as_str))
                    .collect()
            })
            .unwrap_or_default();
        if text.is_empty() {
            return Err(AiError::InvalidResponse(format!(
                "{} returned no text",
                self.id()
            )));
        }
        let input_tokens = data
            .pointer("/usageMetadata/promptTokenCount")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let output_tokens = data
            .pointer("/usageMetadata/candidatesTokenCount")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        Ok(ChatResponse {
            provider: self.id().to_string(),
            model,
            text,
            usage: Usage {
                input_tokens,
                output_tokens,
                total_tokens: data
                    .pointer("/usageMetadata/totalTokenCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(input_tokens + output_tokens),
            },
            finish_reason: candidate
                .get("finishReason")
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
