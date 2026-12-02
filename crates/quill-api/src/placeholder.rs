//! PlaceholderAPI expansion traits and interfaces for Quill.

use crate::types::PlayerRef;

/// Trait implemented by plugins providing placeholders (e.g. `%player_name%`, `%luckperms_prefix%`).
pub trait PlaceholderExpansion: Send + Sync {
    /// The identifier for placeholders, e.g. "player" for `%player_name%` or "vault" for `%vault_eco_balance%`.
    fn identifier(&self) -> &str;

    /// The author of this expansion.
    fn author(&self) -> &'static str {
        "Quill"
    }

    /// The version of this expansion.
    fn version(&self) -> &'static str {
        "1.0.0"
    }

    /// Resolves a placeholder request.
    ///
    /// For `%player_name%`, `identifier` is "player" and `params` is "name".
    fn on_placeholder_request(&self, player: Option<&PlayerRef>, params: &str) -> Option<String>;
}
