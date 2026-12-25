//! Item and Data Components system for Quill.

use serde::{Deserialize, Serialize};

/// Represents an item stack with modern 1.20.5+ / 26.3 Data Components.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemStack {
    /// Item numerical or registry ID (e.g. 1 for stone, or diamond sword ID).
    pub item_id: i32,
    /// Number of items in stack.
    pub count: i32,
    /// Custom item name (supports MiniMessage/HEX formatting).
    pub custom_name: Option<String>,
    /// Custom lore lines (supports MiniMessage/HEX formatting).
    pub lore: Vec<String>,
    /// Legacy CustomModelData number (e.g. 10001 for Nexo models).
    pub custom_model_data: Option<i32>,
    /// Modern 1.21.4+ item model identifier (e.g. "nexo:ruby_sword").
    pub item_model: Option<String>,
    /// Whether the item is unbreakable.
    pub unbreakable: bool,
    #[serde(default)]
    pub enchantments: Vec<(String, i32)>,
    #[serde(default)]
    pub custom_data: Option<serde_json::Value>,
    #[serde(default)]
    pub component_blob: Option<Vec<u8>>,
}

impl ItemStack {
    pub fn new(item_id: i32, count: i32) -> Self {
        Self {
            item_id,
            count,
            custom_name: None,
            lore: Vec::new(),
            custom_model_data: None,
            item_model: None,
            unbreakable: false,
            enchantments: Vec::new(),
            custom_data: None,
            component_blob: None,
        }
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.custom_name = Some(name.into());
        self
    }

    pub fn with_lore(mut self, lore: Vec<String>) -> Self {
        self.lore = lore;
        self
    }

    pub fn with_custom_model_data(mut self, cmd: i32) -> Self {
        self.custom_model_data = Some(cmd);
        self
    }

    pub fn with_item_model(mut self, model: impl Into<String>) -> Self {
        self.item_model = Some(model.into());
        self
    }

    pub fn set_unbreakable(mut self, unbreakable: bool) -> Self {
        self.unbreakable = unbreakable;
        self
    }
}
