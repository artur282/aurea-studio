use std::sync::Arc;

use ai_core::adapters::{AnthropicProvider, GeminiProvider, OpenAiCompatibleProvider};
use ai_core::{
    AiError, AppConfig, ChatRequest, MemoryStore, Message, Provider, ProviderConfig,
    ProviderRegistry, ProviderType,
};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn openai_config(server: &MockServer) -> ProviderConfig {
    ProviderConfig::new(
        "openai",
        ProviderType::OpenaiCompatible,
        &server.uri(),
        Some("TEST_KEY"),
        &["test-model"],
        Some("test-model"),
    )
}

#[tokio::test]
async fn openai_compatible_chat() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "test-model",
            "choices": [{"message": {"content": "hello"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 2, "completion_tokens": 1, "total_tokens": 3}
        })))
        .mount(&server)
        .await;

    let provider =
        OpenAiCompatibleProvider::new(openai_config(&server), Some("test-key".to_string()), None);
    let response = provider
        .chat(ChatRequest::new("test-model", vec![Message::user("hi")]))
        .await
        .expect("chat");
    assert_eq!(response.text, "hello");
    assert_eq!(response.usage.total_tokens, 3);
}

#[tokio::test]
async fn openai_missing_key_is_typed() {
    let server = MockServer::start().await;
    let provider = OpenAiCompatibleProvider::new(openai_config(&server), None, None);
    let error = provider
        .chat(ChatRequest::new("test-model", vec![Message::user("hi")]))
        .await
        .expect_err("missing key");
    assert!(matches!(error, AiError::MissingApiKey { .. }));
}

#[tokio::test]
async fn anthropic_messages() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "test-model",
            "content": [{"type": "text", "text": "hello"}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 4, "output_tokens": 2}
        })))
        .mount(&server)
        .await;

    let config = ProviderConfig::new(
        "anthropic",
        ProviderType::Anthropic,
        &server.uri(),
        Some("TEST_KEY"),
        &["test-model"],
        Some("test-model"),
    );
    let provider = AnthropicProvider::new(config, Some("test-key".to_string()), None);
    let response = provider
        .chat(ChatRequest::new(
            "test-model",
            vec![Message::system("be brief"), Message::user("hi")],
        ))
        .await
        .expect("chat");
    assert_eq!(response.text, "hello");
    assert_eq!(response.usage.total_tokens, 6);
}

#[tokio::test]
async fn gemini_generate_content() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/models/test-model:generateContent"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "candidates": [{
                "content": {"parts": [{"text": "hello"}]},
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 3,
                "candidatesTokenCount": 2,
                "totalTokenCount": 5
            }
        })))
        .mount(&server)
        .await;

    let config = ProviderConfig::new(
        "gemini",
        ProviderType::Gemini,
        &server.uri(),
        Some("TEST_KEY"),
        &["test-model"],
        Some("test-model"),
    );
    let provider = GeminiProvider::new(config, Some("test-key".to_string()), None);
    let response = provider
        .chat(ChatRequest::new("test-model", vec![Message::user("hi")]))
        .await
        .expect("chat");
    assert_eq!(response.text, "hello");
    assert_eq!(response.usage.total_tokens, 5);
}

#[tokio::test]
async fn rate_limit_is_typed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_json(json!({"error": "slow"})))
        .mount(&server)
        .await;

    let mut config = openai_config(&server);
    config.max_retries = 0;
    let provider = OpenAiCompatibleProvider::new(config, Some("test-key".to_string()), None);
    let error = provider
        .chat(ChatRequest::new("test-model", vec![Message::user("hi")]))
        .await
        .expect_err("rate limit");
    assert!(matches!(error, AiError::RateLimited(_)));
}

#[tokio::test]
async fn registry_mock_needs_no_key() {
    let config = AppConfig::default();
    let registry = ProviderRegistry::new(config, Arc::new(MemoryStore::new()));
    let response = registry
        .chat(vec![Message::user("hola")], None, None, None, None)
        .await
        .expect("mock chat");
    assert_eq!(response.text, "mock: hola");
    let models = registry.models(None).await.expect("models");
    assert!(models.iter().any(|model| model.id == "mock-1"));
    assert!(models.iter().any(|model| model.id == "gpt-4.1-mini"));
}

#[tokio::test]
async fn registry_unknown_provider_is_typed() {
    let registry = ProviderRegistry::new(AppConfig::default(), Arc::new(MemoryStore::new()));
    let error = registry.probe("missing").await.expect_err("unknown");
    assert!(matches!(error, AiError::UnsupportedProvider(_)));
}
