use async_trait::async_trait;

use crate::error::AiError;
use crate::provider::{ProbeResult, Provider};
use crate::types::{ChatRequest, ChatResponse, ModelInfo, Role, Usage};

pub struct MockProvider;

impl MockProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MockProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Provider for MockProvider {
    fn id(&self) -> &str {
        "mock"
    }

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, AiError> {
        let last_user = request
            .messages
            .iter()
            .rev()
            .find(|message| message.role == Role::User)
            .map(|message| message.content.as_str())
            .unwrap_or("");
        let text = format!("mock: {last_user}");
        let input_tokens = request
            .messages
            .iter()
            .map(|message| message.content.split_whitespace().count() as u64)
            .sum();
        Ok(ChatResponse {
            provider: self.id().to_string(),
            model: if request.model.is_empty() {
                "mock-1".to_string()
            } else {
                request.model
            },
            text,
            usage: Usage {
                input_tokens,
                output_tokens: 0,
                total_tokens: input_tokens,
            },
            finish_reason: Some("stop".to_string()),
        })
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, AiError> {
        Ok(vec![ModelInfo {
            id: "mock-1".to_string(),
            provider: self.id().to_string(),
            context_window: Some(8192),
            capabilities: vec!["chat".to_string()],
            verified: true,
        }])
    }

    async fn test(&self) -> Result<ProbeResult, AiError> {
        Ok(ProbeResult {
            provider: self.id().to_string(),
            ok: true,
            message: "mock provider always available".to_string(),
        })
    }
}
