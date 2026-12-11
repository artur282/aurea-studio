use std::path::Path;

use ai_core::{builtin_providers, AppConfig};

#[test]
fn builtins_include_core_providers() {
    let providers = builtin_providers();
    for id in [
        "mock",
        "openai",
        "anthropic",
        "gemini",
        "ollama",
        "lmstudio",
    ] {
        assert!(providers.contains_key(id), "missing {id}");
    }
    assert_eq!(providers["ollama"].api_key_env, None);
}

#[test]
fn missing_file_returns_defaults() {
    let config = AppConfig::load(Path::new("/tmp/aurea-studio-does-not-exist.json"))
        .expect("default config");
    assert_eq!(config.default_provider, "mock");
    assert_eq!(config.default_model, "mock-1");
}

#[test]
fn user_provider_overrides_builtin() {
    let raw = r#"{
        "providers": {
            "openai": {
                "id": "openai",
                "type": "openai-compatible",
                "base_url": "https://proxy.test/v1",
                "models": ["x"]
            }
        }
    }"#;
    let config: AppConfig = serde_json::from_str(raw).expect("config");
    let merged = config.merged_providers();
    assert_eq!(merged["openai"].base_url, "https://proxy.test/v1");
    assert_eq!(merged["openai"].models, vec!["x".to_string()]);
}

#[test]
fn effective_model_uses_provider_default() {
    let config = AppConfig::default();
    assert_eq!(
        config.effective_model("openai", None).expect("model"),
        "gpt-4.1-mini"
    );
    assert_eq!(
        config
            .effective_model("openai", Some("custom"))
            .expect("model"),
        "custom"
    );
}
