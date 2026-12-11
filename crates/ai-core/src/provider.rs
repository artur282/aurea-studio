use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::AiError;
use crate::types::{ChatRequest, ChatResponse, ModelInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub provider: String,
    pub ok: bool,
    pub message: String,
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> &str;

    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, AiError>;

    async fn list_models(&self) -> Result<Vec<ModelInfo>, AiError>;

    async fn test(&self) -> Result<ProbeResult, AiError> {
        Ok(ProbeResult {
            provider: self.id().to_string(),
            ok: true,
            message: "configured".to_string(),
        })
    }
}
