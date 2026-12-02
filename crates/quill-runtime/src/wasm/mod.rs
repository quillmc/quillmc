//! WebAssembly plugin subsystem for Quill.

pub mod dependency;
pub mod instance;
pub mod loader;
pub mod manifest;

pub use instance::WasmPluginInstance;
pub use loader::{DEFAULT_PLUGINS_DIR, load_all_at_startup, load_plugin_async};
pub use manifest::PluginManifest;
