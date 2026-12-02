//! Persistent Key-Value Storage system for Quill plugins.
//!
//! Automatically persists plugin key-value data to `plugins/<plugin_name>/data.json`.

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub struct PluginStorage {
    base_dir: PathBuf,
    cache: HashMap<String, Map<String, Value>>,
}

impl PluginStorage {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
            cache: HashMap::new(),
        }
    }

    fn file_path(&self, plugin_name: &str) -> PathBuf {
        self.base_dir.join(plugin_name).join("data.json")
    }

    fn load_plugin_data(&mut self, plugin_name: &str) -> &mut Map<String, Value> {
        if !self.cache.contains_key(plugin_name) {
            let path = self.file_path(plugin_name);
            let map = if path.exists() {
                fs::read_to_string(&path)
                    .ok()
                    .and_then(|c| match serde_json::from_str(&c) {
                        Ok(Value::Object(m)) => Some(m),
                        _ => None,
                    })
                    .unwrap_or_default()
            } else {
                Map::new()
            };
            self.cache.insert(plugin_name.to_string(), map);
        }
        self.cache.get_mut(plugin_name).unwrap()
    }

    fn save_plugin_data(&self, plugin_name: &str) {
        if let Some(data) = self.cache.get(plugin_name) {
            let path = self.file_path(plugin_name);
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(data) {
                let _ = fs::write(path, json);
            }
        }
    }

    pub fn get(&mut self, plugin_name: &str, key: &str) -> Option<String> {
        let data = self.load_plugin_data(plugin_name);
        data.get(key).and_then(|v| match v {
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        })
    }

    pub fn set(&mut self, plugin_name: &str, key: &str, value: &str) {
        let data = self.load_plugin_data(plugin_name);
        data.insert(key.to_string(), Value::String(value.to_string()));
        self.save_plugin_data(plugin_name);
    }

    pub fn delete(&mut self, plugin_name: &str, key: &str) -> bool {
        let data = self.load_plugin_data(plugin_name);
        let removed = data.remove(key).is_some();
        if removed {
            self.save_plugin_data(plugin_name);
        }
        removed
    }

    pub fn keys(&mut self, plugin_name: &str) -> Vec<String> {
        let data = self.load_plugin_data(plugin_name);
        data.keys().cloned().collect()
    }
}

static STORAGE: OnceLock<Mutex<PluginStorage>> = OnceLock::new();

pub fn global_storage() -> &'static Mutex<PluginStorage> {
    STORAGE.get_or_init(|| Mutex::new(PluginStorage::new("plugins")))
}

/// Retrieve a value from persistent storage for a plugin.
pub fn storage_get(plugin_name: &str, key: &str) -> Option<String> {
    global_storage().lock().ok()?.get(plugin_name, key)
}

/// Store a key-value pair in persistent storage for a plugin (saved to `plugins/<plugin_name>/data.json`).
pub fn storage_set(plugin_name: &str, key: &str, value: &str) {
    if let Ok(mut storage) = global_storage().lock() {
        storage.set(plugin_name, key, value);
    }
}

/// Delete a key from persistent storage.
pub fn storage_delete(plugin_name: &str, key: &str) -> bool {
    global_storage()
        .lock()
        .map(|mut s| s.delete(plugin_name, key))
        .unwrap_or(false)
}

/// List all stored keys for a plugin.
pub fn storage_keys(plugin_name: &str) -> Vec<String> {
    global_storage()
        .lock()
        .map(|mut s| s.keys(plugin_name))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_lifecycle() {
        let temp_dir = std::env::temp_dir().join(format!("quill_storage_test_{}", std::process::id()));
        let mut storage = PluginStorage::new(&temp_dir);

        assert_eq!(storage.get("AuthPlugin", "hash_steve"), None);

        storage.set("AuthPlugin", "hash_steve", "secret_argon2_hash");
        assert_eq!(
            storage.get("AuthPlugin", "hash_steve"),
            Some("secret_argon2_hash".to_string())
        );

        let keys = storage.keys("AuthPlugin");
        assert_eq!(keys, vec!["hash_steve".to_string()]);

        assert!(storage.delete("AuthPlugin", "hash_steve"));
        assert_eq!(storage.get("AuthPlugin", "hash_steve"), None);

        let _ = fs::remove_dir_all(temp_dir);
    }
}
