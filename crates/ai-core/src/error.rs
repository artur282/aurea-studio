use thiserror::Error;

#[derive(Debug, Error)]
pub enum AiError {
    #[error("missing API key for {provider} ({env})")]
    MissingApiKey { provider: String, env: String },
    #[error("unknown provider: {0}")]
    UnsupportedProvider(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("provider request failed: {0}")]
    Network(String),
    #[error("provider rate limit reached: {0}")]
    RateLimited(String),
    #[error("provider is unavailable: {0}")]
    Unavailable(String),
    #[error("invalid provider response: {0}")]
    InvalidResponse(String),
    #[error("configuration error: {0}")]
    Config(String),
}

impl AiError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::MissingApiKey { .. } | Self::Unavailable(_) | Self::InvalidResponse(_) => 3,
            Self::UnsupportedProvider(_) | Self::InvalidInput(_) | Self::Config(_) => 2,
            Self::Network(_) | Self::RateLimited(_) => 5,
        }
    }
}
