//! Centralized PlaceholderAPI system for Quill.

use quill_api::placeholder::PlaceholderExpansion;
use quill_api::types::PlayerRef;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub struct PlaceholderManager {
    expansions: HashMap<String, Box<dyn PlaceholderExpansion>>,
}

impl Default for PlaceholderManager {
    fn default() -> Self {
        let mut mgr = Self {
            expansions: HashMap::new(),
        };
        mgr.register(Box::new(QuillPlaceholderExpansion));
        mgr.register(Box::new(PlayerPlaceholderExpansion));
        mgr.register(Box::new(LuckPermsPlaceholderExpansion));
        mgr
    }
}

impl PlaceholderManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new placeholder expansion.
    pub fn register(&mut self, expansion: Box<dyn PlaceholderExpansion>) {
        let id = expansion.identifier().to_ascii_lowercase();
        self.expansions.insert(id, expansion);
    }

    /// Unregister a placeholder expansion by identifier.
    pub fn unregister(&mut self, identifier: &str) {
        self.expansions.remove(&identifier.to_ascii_lowercase());
    }

    /// Replace all registered placeholders formatted as `%identifier_params%` in `text`.
    pub fn set_placeholders(&self, player: Option<&PlayerRef>, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();

        while let Some(ch) = chars.next() {
            if ch == '%' {
                // Collect until closing '%'
                let mut token = String::new();
                let mut closed = false;

                for inner_ch in chars.by_ref() {
                    if inner_ch == '%' {
                        closed = true;
                        break;
                    }
                    if inner_ch == ' ' || inner_ch == '\n' {
                        // Whitespace cannot be inside placeholder token
                        token.push(inner_ch);
                        break;
                    }
                    token.push(inner_ch);
                }

                if closed && !token.is_empty() {
                    if let Some((id, params)) = token.split_once('_') {
                        let id_lower = id.to_ascii_lowercase();
                        if let Some(exp) = self.expansions.get(&id_lower)
                            && let Some(replacement) = exp.on_placeholder_request(player, params)
                        {
                            result.push_str(&replacement);
                            continue;
                        }
                    }
                    // If not resolved, keep original placeholder
                    result.push('%');
                    result.push_str(&token);
                    result.push('%');
                } else {
                    result.push('%');
                    result.push_str(&token);
                }
            } else {
                result.push(ch);
            }
        }

        result
    }
}

static GLOBAL_PLACEHOLDERS: OnceLock<Mutex<PlaceholderManager>> = OnceLock::new();

pub fn global_placeholders() -> &'static Mutex<PlaceholderManager> {
    GLOBAL_PLACEHOLDERS.get_or_init(|| Mutex::new(PlaceholderManager::new()))
}

/// Register a global placeholder expansion.
pub fn register_expansion(expansion: Box<dyn PlaceholderExpansion>) {
    if let Ok(mut mgr) = global_placeholders().lock() {
        mgr.register(expansion);
    }
}

/// Replace all `%identifier_params%` placeholders in `text`.
pub fn set_placeholders(player: Option<&PlayerRef>, text: &str) -> String {
    if let Ok(mgr) = global_placeholders().lock() {
        mgr.set_placeholders(player, text)
    } else {
        text.to_string()
    }
}

// Built-in expansions:
struct QuillPlaceholderExpansion;

impl PlaceholderExpansion for QuillPlaceholderExpansion {
    fn identifier(&self) -> &'static str {
        "quill"
    }

    fn on_placeholder_request(&self, _player: Option<&PlayerRef>, params: &str) -> Option<String> {
        match params.to_ascii_lowercase().as_str() {
            "version" => Some(env!("CARGO_PKG_VERSION").to_string()),
            "plugins" => {
                let count = crate::manager::cached_plugin_count();
                Some(count.to_string())
            }
            _ => None,
        }
    }
}

struct PlayerPlaceholderExpansion;

impl PlaceholderExpansion for PlayerPlaceholderExpansion {
    fn identifier(&self) -> &'static str {
        "player"
    }

    fn on_placeholder_request(&self, player: Option<&PlayerRef>, params: &str) -> Option<String> {
        let p = player?;
        match params.to_ascii_lowercase().as_str() {
            "name" => Some(p.name.clone()),
            "uuid" => Some(format!("{:032x}", p.uuid)),
            "prefix" => Some(crate::manager::get_player_prefix(p.uuid).unwrap_or_default()),
            "suffix" => Some(crate::manager::get_player_suffix(p.uuid).unwrap_or_default()),
            "group" | "primary_group" => Some(
                crate::manager::get_player_groups(p.uuid)
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "default".to_string()),
            ),
            "groups" => Some(crate::manager::get_player_groups(p.uuid).join(", ")),
            _ => None,
        }
    }
}

struct LuckPermsPlaceholderExpansion;

impl PlaceholderExpansion for LuckPermsPlaceholderExpansion {
    fn identifier(&self) -> &'static str {
        "luckperms"
    }

    fn on_placeholder_request(&self, player: Option<&PlayerRef>, params: &str) -> Option<String> {
        let p = player?;
        let p_lower = params.to_ascii_lowercase();
        match p_lower.as_str() {
            "prefix" => Some(crate::manager::get_player_prefix(p.uuid).unwrap_or_default()),
            "suffix" => Some(crate::manager::get_player_suffix(p.uuid).unwrap_or_default()),
            "primary_group_name" => Some(
                crate::manager::get_player_groups(p.uuid)
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "default".to_string()),
            ),
            "groups" => Some(crate::manager::get_player_groups(p.uuid).join(", ")),
            _ => {
                if let Some(node) = p_lower.strip_prefix("has_permission_") {
                    let has = crate::manager::has_permission(p.uuid, node);
                    Some(if has {
                        "yes".to_string()
                    } else {
                        "no".to_string()
                    })
                } else if let Some(node) = p_lower.strip_prefix("check_permission_") {
                    let has = crate::manager::has_permission(p.uuid, node);
                    Some(if has {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    })
                } else {
                    None
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct VaultExpansion;
    impl PlaceholderExpansion for VaultExpansion {
        fn identifier(&self) -> &'static str {
            "vault"
        }
        fn on_placeholder_request(
            &self,
            _player: Option<&PlayerRef>,
            params: &str,
        ) -> Option<String> {
            match params {
                "eco_balance" => Some("1,250.50$".to_string()),
                _ => None,
            }
        }
    }

    #[test]
    fn test_placeholder_parsing() {
        let mut mgr = PlaceholderManager::new();
        mgr.register(Box::new(VaultExpansion));

        let player = PlayerRef::new(0x1337, "Steve");

        let text = "Hello %player_name%! Your balance is %vault_eco_balance%. Server running Quill v%quill_version%. Unknown: %unknown_test%.";
        let parsed = mgr.set_placeholders(Some(&player), text);

        assert!(parsed.contains("Hello Steve!"));
        assert!(parsed.contains("balance is 1,250.50$"));
        assert!(parsed.contains("Unknown: %unknown_test%."));
    }
}
