//! Plugin manifest parsing for WASM plugins.

use quill_api::event::EventPriority;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub depends: Vec<String>,
    #[serde(default)]
    pub soft_depends: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub command_args: HashMap<String, Vec<String>>,
}

#[derive(Deserialize, Default)]
struct ManifestPriorities {
    #[serde(default)]
    event_priorities: HashMap<String, EventPriority>,
}

#[derive(Deserialize, Default)]
struct ManifestCapabilities {
    #[serde(default)]
    capabilities: Option<Vec<quill_api::virtual_world::Capability>>,
}

pub fn parse_event_priorities(content: &str) -> HashMap<String, EventPriority> {
    toml::from_str::<ManifestPriorities>(content)
        .map(|m| m.event_priorities)
        .unwrap_or_default()
}

/// Reads the optional `capabilities = [...]` list of a plugin manifest.
///
/// `None` means the manifest says nothing, which grants every capability.
pub fn parse_capabilities(content: &str) -> Option<Vec<quill_api::virtual_world::Capability>> {
    match toml::from_str::<ManifestCapabilities>(content) {
        Ok(m) => m.capabilities,
        Err(_) if content.contains("capabilities") => Some(Vec::new()),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_capabilities;
    use quill_api::virtual_world::Capability;

    #[test]
    fn capabilities_are_optional() {
        assert_eq!(
            parse_capabilities("name = \"x\"\ncapabilities = [\"fx\", \"hud\"]\n"),
            Some(vec![Capability::Fx, Capability::Hud])
        );
        assert_eq!(parse_capabilities("name = \"x\"\n"), None);
        assert_eq!(
            parse_capabilities("name = \"x\"\ncapabilities = [\"hudx\"]\n"),
            Some(Vec::new())
        );
    }
}

impl PluginManifest {
    pub fn from_toml(content: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(content)
    }
}
