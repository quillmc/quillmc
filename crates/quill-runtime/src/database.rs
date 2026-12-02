//! Embedded table and SQL-like transactional database for plugins.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

static GLOBAL_DB: OnceLock<PluginDatabase> = OnceLock::new();

pub fn global_database() -> &'static PluginDatabase {
    GLOBAL_DB.get_or_init(|| PluginDatabase::new("plugins"))
}

/// A structured table containing string/JSON key-value pairs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DbTable {
    pub rows: HashMap<String, String>,
}

/// Transactional embedded database for plugins.
pub struct PluginDatabase {
    base_dir: PathBuf,
    // (plugin_name, table_name) -> DbTable
    tables: Arc<Mutex<HashMap<(String, String), DbTable>>>,
}

impl PluginDatabase {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
            tables: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn file_path(&self, plugin: &str, table: &str) -> PathBuf {
        self.base_dir.join(plugin).join(format!("{table}.db"))
    }

    fn load_table_if_needed(&self, plugin: &str, table: &str) {
        let key = (plugin.to_string(), table.to_string());
        let mut tables = self.tables.lock().unwrap();
        if !tables.contains_key(&key) {
            let path = self.file_path(plugin, table);
            let loaded = if path.exists() {
                fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<DbTable>(&s).ok())
                    .unwrap_or_default()
            } else {
                DbTable::default()
            };
            tables.insert(key, loaded);
        }
    }

    pub fn upsert(&self, plugin: &str, table: &str, row_key: &str, value: &str) {
        self.load_table_if_needed(plugin, table);
        let key = (plugin.to_string(), table.to_string());
        let mut tables = self.tables.lock().unwrap();
        if let Some(t) = tables.get_mut(&key) {
            t.rows.insert(row_key.to_string(), value.to_string());
            let path = self.file_path(plugin, table);
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(t) {
                let _ = fs::write(&path, json);
            }
        }
    }

    pub fn get(&self, plugin: &str, table: &str, row_key: &str) -> Option<String> {
        self.load_table_if_needed(plugin, table);
        let key = (plugin.to_string(), table.to_string());
        let tables = self.tables.lock().unwrap();
        tables.get(&key)?.rows.get(row_key).cloned()
    }

    pub fn delete(&self, plugin: &str, table: &str, row_key: &str) -> bool {
        self.load_table_if_needed(plugin, table);
        let key = (plugin.to_string(), table.to_string());
        let mut tables = self.tables.lock().unwrap();
        if let Some(t) = tables.get_mut(&key) {
            let removed = t.rows.remove(row_key).is_some();
            if removed {
                let path = self.file_path(plugin, table);
                if let Ok(json) = serde_json::to_string_pretty(t) {
                    let _ = fs::write(&path, json);
                }
            }
            removed
        } else {
            false
        }
    }

    pub fn select_all(&self, plugin: &str, table: &str) -> Vec<(String, String)> {
        self.load_table_if_needed(plugin, table);
        let key = (plugin.to_string(), table.to_string());
        let tables = self.tables.lock().unwrap();
        tables
            .get(&key)
            .map(|t| t.rows.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default()
    }

    /// Execute a simple SQL statement:
    /// - "INSERT INTO users KEY 12345 VALUE {...}"
    /// - "DELETE FROM users WHERE KEY = 12345"
    pub fn execute_sql(&self, plugin: &str, sql: &str) -> Result<usize, String> {
        let tokens: Vec<&str> = sql.split_whitespace().collect();
        if tokens.is_empty() {
            return Err("Empty query".to_string());
        }

        match tokens[0].to_uppercase().as_str() {
            "INSERT" => {
                // INSERT INTO <table> KEY <k> VALUE <v...>
                if tokens.len() < 6 || tokens[1].to_uppercase() != "INTO" || tokens[3].to_uppercase() != "KEY" || tokens[5].to_uppercase() != "VALUE" {
                    return Err("Syntax: INSERT INTO <table> KEY <k> VALUE <v>".to_string());
                }
                let table = tokens[2];
                let key = tokens[4];
                let value_idx = sql.find("VALUE ").unwrap() + 6;
                let value = &sql[value_idx..];
                self.upsert(plugin, table, key, value);
                Ok(1)
            }
            "DELETE" => {
                // DELETE FROM <table> WHERE KEY = <k>
                if tokens.len() < 7 || tokens[1].to_uppercase() != "FROM" || tokens[3].to_uppercase() != "WHERE" {
                    return Err("Syntax: DELETE FROM <table> WHERE KEY = <k>".to_string());
                }
                let table = tokens[2];
                let key = tokens[6];
                if self.delete(plugin, table, key) {
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            other => Err(format!("Unsupported SQL verb: {other}")),
        }
    }
}

// Global helper wrappers
pub fn db_upsert(plugin: &str, table: &str, row_key: &str, value: &str) {
    global_database().upsert(plugin, table, row_key, value);
}

pub fn db_get(plugin: &str, table: &str, row_key: &str) -> Option<String> {
    global_database().get(plugin, table, row_key)
}

pub fn db_delete(plugin: &str, table: &str, row_key: &str) -> bool {
    global_database().delete(plugin, table, row_key)
}

pub fn db_select_all(plugin: &str, table: &str) -> Vec<(String, String)> {
    global_database().select_all(plugin, table)
}

pub fn db_execute_sql(plugin: &str, sql: &str) -> Result<usize, String> {
    global_database().execute_sql(plugin, sql)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_database_crud_and_sql() {
        let temp_dir = std::env::temp_dir().join(format!("quill_db_test_{}", std::process::id()));
        let db = PluginDatabase::new(&temp_dir);

        // Test direct CRUD
        db.upsert("AuthPlugin", "users", "Notch", "{\"hash\":\"abc123\"}");
        assert_eq!(
            db.get("AuthPlugin", "users", "Notch"),
            Some("{\"hash\":\"abc123\"}".to_string())
        );

        // Test SQL INSERT
        let res = db.execute_sql(
            "AuthPlugin",
            "INSERT INTO users KEY Jeb_ VALUE {\"hash\":\"xyz456\"}",
        );
        assert_eq!(res, Ok(1));
        assert_eq!(
            db.get("AuthPlugin", "users", "Jeb_"),
            Some("{\"hash\":\"xyz456\"}".to_string())
        );

        // Test SQL DELETE
        let del = db.execute_sql("AuthPlugin", "DELETE FROM users WHERE KEY = Notch");
        assert_eq!(del, Ok(1));
        assert_eq!(db.get("AuthPlugin", "users", "Notch"), None);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
