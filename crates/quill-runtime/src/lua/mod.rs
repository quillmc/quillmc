//! Embedded Lua scripting engine (Skript / Roblox-style rapid prototyping).

pub mod instance;
pub mod loader;

pub use instance::LuaPluginInstance;
pub use loader::{load_scripts_from_dir, start_hot_reload_watcher};
