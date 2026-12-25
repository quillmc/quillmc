//! Asynchronous and startup plugin loader.

use crate::manager::global_manager;
use crate::wasm::dependency::{DiscoveredPlugin, resolve_plugin_order};
use crate::wasm::instance::WasmPluginInstance;
use crate::wasm::manifest::PluginManifest;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_PLUGINS_DIR: &str = "plugins";

/// Scans the plugins directory for `.wasm` files and associated manifests.
pub fn scan_plugins_dir(dir: &Path) -> Vec<DiscoveredPlugin> {
    if !dir.exists() {
        let _ = fs::create_dir_all(dir);
        return Vec::new();
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut discovered = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "wasm") {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown");
            let toml_path = path.with_extension("toml");

            let manifest = if toml_path.exists() {
                fs::read_to_string(&toml_path)
                    .ok()
                    .and_then(|c| {
                        let m = PluginManifest::from_toml(&c).ok()?;
                        for (ev, prio) in crate::wasm::manifest::parse_event_priorities(&c) {
                            crate::manager::set_plugin_event_priority(&m.name, &ev, prio);
                        }
                        if let Some(caps) = crate::wasm::manifest::parse_capabilities(&c) {
                            crate::virtual_queue::set_plugin_capabilities(&m.name, caps);
                        }
                        Some(m)
                    })
                    .unwrap_or_else(|| default_manifest(stem))
            } else {
                default_manifest(stem)
            };

            discovered.push(DiscoveredPlugin {
                manifest,
                wasm_path: path,
            });
        }
    }

    discovered
}

fn default_manifest(name: &str) -> PluginManifest {
    PluginManifest {
        name: name.to_string(),
        version: "0.1.0".to_string(),
        author: None,
        description: None,
        depends: Vec::new(),
        soft_depends: Vec::new(),
        commands: Vec::new(),
        command_args: Default::default(),
    }
}

/// Loads all plugins at startup respecting dependencies and soft-dependencies.
pub fn load_all_at_startup(dir: &Path) {
    let discovered = scan_plugins_dir(dir);
    if discovered.is_empty() {
        log::info!("[Quill] No WASM plugins found in '{}'.", dir.display());
        return;
    }

    let (ordered, errors) = resolve_plugin_order(discovered);

    for err in errors {
        log::error!(
            "[Quill] Failed dependency check for plugin '{}': {}",
            err.plugin_name,
            err.reason
        );
    }

    for plugin in ordered {
        match fs::read(&plugin.wasm_path) {
            Ok(bytes) => match WasmPluginInstance::load(plugin.manifest.clone(), &bytes) {
                Ok(instance) => {
                    if let Ok(mut manager) = global_manager().lock() {
                        manager.register_plugin(Box::new(instance));
                    }
                }
                Err(e) => {
                    log::error!(
                        "[Quill] Failed to load WASM plugin '{}': {e}",
                        plugin.manifest.name
                    );
                }
            },
            Err(e) => {
                log::error!(
                    "[Quill] Could not read file '{}': {e}",
                    plugin.wasm_path.display()
                );
            }
        }
    }
}

/// Asynchronously loads a single plugin file in a background thread, preventing server lag.
pub fn load_plugin_async<F>(path: PathBuf, on_complete: F)
where
    F: FnOnce(Result<String, String>) + Send + 'static,
{
    std::thread::spawn(move || {
        if !path.exists() {
            on_complete(Err(format!("File does not exist: {}", path.display())));
            return;
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("plugin");
        let toml_path = path.with_extension("toml");

        let manifest = if toml_path.exists() {
            fs::read_to_string(&toml_path)
                .ok()
                .and_then(|c| {
                    let m = PluginManifest::from_toml(&c).ok()?;
                    if let Some(caps) = crate::wasm::manifest::parse_capabilities(&c) {
                        crate::virtual_queue::set_plugin_capabilities(&m.name, caps);
                    }
                    Some(m)
                })
                .unwrap_or_else(|| default_manifest(stem))
        } else {
            default_manifest(stem)
        };

        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                on_complete(Err(format!("Could not read file: {e}")));
                return;
            }
        };

        // Off-thread WASM module compilation & validation!
        let instance = match WasmPluginInstance::load(manifest.clone(), &bytes) {
            Ok(inst) => inst,
            Err(e) => {
                on_complete(Err(e));
                return;
            }
        };

        // Thread-safe registration & enable
        let name = manifest.name.clone();
        let version = manifest.version.clone();
        if let Ok(mut manager) = global_manager().lock() {
            manager.register_plugin(Box::new(instance));
            on_complete(Ok(format!("{name} v{version}")));
        } else {
            on_complete(Err("Failed to acquire plugin manager lock".to_string()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn test_async_plugin_load() {
        let (tx, rx) = mpsc::channel();
        let test_wasm_path = PathBuf::from("../../plugins/antigrief.wasm");
        if !test_wasm_path.exists() {
            return;
        }

        load_plugin_async(test_wasm_path, move |res| {
            tx.send(res).unwrap();
        });

        let res = rx
            .recv_timeout(Duration::from_secs(3))
            .expect("async load timeout");
        assert!(res.is_ok(), "Async load failed: {:?}", res);
    }
}
