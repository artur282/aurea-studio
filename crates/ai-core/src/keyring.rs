use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::AiError;

pub trait SecretStore: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;

    fn set(&self, key: &str, value: &str) -> Result<(), AiError> {
        Err(AiError::Config(format!(
            "secret store is read-only; cannot write {key}={value}"
        )))
    }

    fn delete(&self, key: &str) -> Result<(), AiError> {
        Err(AiError::Config(format!(
            "secret store is read-only; cannot delete {key}"
        )))
    }
}

#[derive(Debug, Default)]
pub struct MemoryStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_value(key: &str, value: &str) -> Self {
        let store = Self::new();
        store
            .values
            .lock()
            .expect("memory store lock")
            .insert(key.to_string(), value.to_string());
        store
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, key: &str) -> Option<String> {
        self.values
            .lock()
            .expect("memory store lock")
            .get(key)
            .cloned()
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AiError> {
        self.values
            .lock()
            .expect("memory store lock")
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), AiError> {
        self.values.lock().expect("memory store lock").remove(key);
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct EnvStore {
    prefix: String,
}

impl EnvStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_prefix(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
        }
    }
}

impl SecretStore for EnvStore {
    fn get(&self, key: &str) -> Option<String> {
        std::env::var(format!("{}{}", self.prefix, key))
            .ok()
            .filter(|value| !value.is_empty())
    }
}

pub struct ChainStore {
    stores: Vec<Box<dyn SecretStore>>,
}

impl ChainStore {
    pub fn new(stores: Vec<Box<dyn SecretStore>>) -> Self {
        assert!(!stores.is_empty(), "at least one secret store is required");
        Self { stores }
    }
}

impl SecretStore for ChainStore {
    fn get(&self, key: &str) -> Option<String> {
        self.stores.iter().find_map(|store| store.get(key))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AiError> {
        self.stores[0].set(key, value)
    }

    fn delete(&self, key: &str) -> Result<(), AiError> {
        self.stores[0].delete(key)
    }
}

pub fn default_store() -> ChainStore {
    ChainStore::new(vec![Box::new(EnvStore::new())])
}
