use std::time::Duration;

use reqwest::header::HeaderMap;
use serde_json::Value;

use crate::config::ProviderConfig;
use crate::error::AiError;
use crate::provider::ProbeResult;
use crate::types::ChatRequest;

pub(crate) struct HttpAdapter {
    pub(crate) config: ProviderConfig,
    pub(crate) api_key: Option<String>,
    client: reqwest::Client,
}

impl HttpAdapter {
    pub fn new(
        config: ProviderConfig,
        api_key: Option<String>,
        client: Option<reqwest::Client>,
    ) -> Self {
        let client = client.unwrap_or_else(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_millis(config.timeout_ms))
                .build()
                .expect("reqwest client")
        });
        Self {
            config,
            api_key,
            client,
        }
    }

    pub fn config(&self) -> &ProviderConfig {
        &self.config
    }

    pub fn require_key(&self) -> Result<(), AiError> {
        if self.config.api_key_env.is_some() && self.api_key.is_none() {
            return Err(AiError::MissingApiKey {
                provider: self.config.id.clone(),
                env: self.config.api_key_env.clone().unwrap_or_default(),
            });
        }
        Ok(())
    }

    pub fn require_model(&self, request: &ChatRequest) -> Result<String, AiError> {
        let requested = if request.model.is_empty() {
            None
        } else {
            Some(request.model.as_str())
        };
        self.config.effective_model(requested)
    }

    pub fn probe(&self) -> ProbeResult {
        match self.require_key() {
            Ok(()) => ProbeResult {
                provider: self.config.id.clone(),
                ok: true,
                message: "configured".to_string(),
            },
            Err(error) => ProbeResult {
                provider: self.config.id.clone(),
                ok: false,
                message: error.to_string(),
            },
        }
    }

    pub async fn post_json(
        &self,
        path: &str,
        body: &Value,
        headers: HeaderMap,
    ) -> Result<Value, AiError> {
        let url = format!("{}{}", self.config.base_url, path);
        let mut last_error = String::new();

        for attempt in 0..=self.config.max_retries {
            let result = self
                .client
                .post(&url)
                .headers(headers.clone())
                .json(body)
                .send()
                .await;

            match result {
                Ok(response) => {
                    let status = response.status();
                    if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
                    {
                        last_error = format!("status {status}");
                        if attempt < self.config.max_retries {
                            tokio::time::sleep(retry_delay(attempt)).await;
                            continue;
                        }
                        return Err(if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                            AiError::RateLimited(format!("{} returned {status}", self.config.id))
                        } else {
                            AiError::Network(format!("{} returned {status}", self.config.id))
                        });
                    }
                    if status == reqwest::StatusCode::UNAUTHORIZED
                        || status == reqwest::StatusCode::FORBIDDEN
                    {
                        return Err(AiError::MissingApiKey {
                            provider: self.config.id.clone(),
                            env: self.config.api_key_env.clone().unwrap_or_default(),
                        });
                    }
                    if !status.is_success() {
                        let text = response.text().await.unwrap_or_default();
                        return Err(AiError::Unavailable(format!(
                            "{} returned {status}: {}",
                            self.config.id,
                            truncate(&text, 300)
                        )));
                    }
                    return response
                        .json::<Value>()
                        .await
                        .map_err(|error| AiError::InvalidResponse(error.to_string()));
                }
                Err(error) if error.is_timeout() || error.is_connect() => {
                    last_error = error.to_string();
                    if attempt < self.config.max_retries {
                        tokio::time::sleep(retry_delay(attempt)).await;
                        continue;
                    }
                }
                Err(error) => return Err(AiError::Network(error.to_string())),
            }
        }

        Err(AiError::Network(format!(
            "{} request failed after retries: {last_error}",
            self.config.id
        )))
    }
}

fn retry_delay(attempt: u32) -> Duration {
    Duration::from_millis(250 * 2u64.pow(attempt))
}

fn truncate(value: &str, limit: usize) -> String {
    if value.len() <= limit {
        value.to_string()
    } else {
        format!("{}...", &value[..limit])
    }
}
