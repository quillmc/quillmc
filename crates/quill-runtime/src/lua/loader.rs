//! Dynamic file loader and background hot-reloader for .lua scripts in the scripts/ folder.

use super::instance::LuaPluginInstance;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::SystemTime;

pub fn load_scripts_from_dir(dir: impl AsRef<Path>) -> Vec<LuaPluginInstance> {
    let mut instances = Vec::new();
    let path = dir.as_ref();
    if !path.exists() {
        let _ = fs::create_dir_all(path);
        return instances;
    }

    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let entry_path = entry.path();
            if entry_path.is_file()
                && entry_path.extension().and_then(|s| s.to_str()) == Some("lua")
            {
                let name = entry_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown_script")
                    .to_string();

                if let Ok(content) = fs::read_to_string(&entry_path) {
                    match LuaPluginInstance::from_source(&name, &content) {
                        Ok(inst) => {
                            log::info!("Loaded Lua script plugin: {name}");
                            instances.push(inst);
                        }
                        Err(e) => {
                            log::error!("Failed to load Lua script {name}: {e}");
                        }
                    }
                }
            } else if entry_path.is_dir() {
                let dir_name = entry_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown_script")
                    .to_string();

                let entry_file = if entry_path.join("init.lua").is_file() {
                    Some(entry_path.join("init.lua"))
                } else if entry_path.join("main.lua").is_file() {
                    Some(entry_path.join("main.lua"))
                } else {
                    None
                };

                if let Some(main_file) = entry_file
                    && let Ok(content) = fs::read_to_string(&main_file)
                {
                    match LuaPluginInstance::from_source_with_dir(
                        &dir_name,
                        &content,
                        Some(&entry_path),
                    ) {
                        Ok(inst) => {
                            log::info!("Loaded directory-based Lua script plugin: {dir_name}");
                            instances.push(inst);
                        }
                        Err(e) => {
                            log::error!(
                                "Failed to load directory-based Lua script {dir_name}: {e}"
                            );
                        }
                    }
                }
            }
        }
    }

    instances
}

fn collect_lua_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_lua_files(&p, out);
            } else if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("lua") {
                out.push(p);
            }
        }
    }
}

/// Starts an automatic background file watcher thread that hot-reloads .lua scripts
/// the exact moment they are edited and saved on disk (supports standalone and folder scripts).
pub fn start_hot_reload_watcher(dir: impl Into<PathBuf>, poll_interval_ms: u64) -> Arc<AtomicBool> {
    let dir = dir.into();
    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    thread::spawn(move || {
        let mut last_mtimes: HashMap<PathBuf, SystemTime> = HashMap::new();

        while running_clone.load(Ordering::Relaxed) {
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("lua") {
                        if let Ok(meta) = fs::metadata(&path)
                            && let Ok(mtime) = meta.modified()
                        {
                            let changed = match last_mtimes.get(&path) {
                                Some(&prev) => mtime > prev,
                                None => true,
                            };

                            if changed {
                                last_mtimes.insert(path.clone(), mtime);
                                let name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("unknown_script")
                                    .to_string();

                                if let Ok(content) = fs::read_to_string(&path)
                                    && let Ok(inst) =
                                        LuaPluginInstance::from_source(&name, &content)
                                    && let Ok(mut mgr) = crate::manager::global_manager().lock()
                                {
                                    mgr.reload_plugin(Box::new(inst));
                                }
                            }
                        }
                    } else if path.is_dir() {
                        let dir_name = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("unknown_script")
                            .to_string();

                        let entry_file = if path.join("init.lua").is_file() {
                            Some(path.join("init.lua"))
                        } else if path.join("main.lua").is_file() {
                            Some(path.join("main.lua"))
                        } else {
                            None
                        };

                        if let Some(main_file) = entry_file {
                            let mut files = Vec::new();
                            collect_lua_files(&path, &mut files);
                            let mut any_changed = false;

                            for f in files {
                                if let Ok(meta) = fs::metadata(&f)
                                    && let Ok(mtime) = meta.modified()
                                {
                                    let changed = match last_mtimes.get(&f) {
                                        Some(&prev) => mtime > prev,
                                        None => true,
                                    };
                                    if changed {
                                        last_mtimes.insert(f, mtime);
                                        any_changed = true;
                                    }
                                }
                            }

                            if any_changed
                                && let Ok(content) = fs::read_to_string(&main_file)
                                && let Ok(inst) = LuaPluginInstance::from_source_with_dir(
                                    &dir_name,
                                    &content,
                                    Some(&path),
                                )
                                && let Ok(mut mgr) = crate::manager::global_manager().lock()
                            {
                                mgr.reload_plugin(Box::new(inst));
                            }
                        }
                    }
                }
            }
            thread::sleep(std::time::Duration::from_millis(poll_interval_ms));
        }
    });

    running
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hot_reload_watcher() {
        let temp_dir = std::env::temp_dir().join(format!("quill_lua_watch_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);

        let script_file = temp_dir.join("counter.lua");
        fs::write(
            &script_file,
            r#"
            function on_enable()
                quill.storage_set("test_count", "v1")
            end
            "#,
        )
        .unwrap();

        let cancel_flag = start_hot_reload_watcher(&temp_dir, 50);

        // Allow initial scan
        thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(
            crate::storage::storage_get("counter", "test_count").as_deref(),
            Some("v1")
        );

        // Modify file (v2)
        thread::sleep(std::time::Duration::from_millis(50));
        fs::write(
            &script_file,
            r#"
            function on_enable()
                quill.storage_set("test_count", "v2")
            end
            "#,
        )
        .unwrap();

        // Wait for watcher to detect change
        thread::sleep(std::time::Duration::from_millis(250));
        assert_eq!(
            crate::storage::storage_get("counter", "test_count").as_deref(),
            Some("v2")
        );

        cancel_flag.store(false, Ordering::SeqCst);
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_load_folder_based_script() {
        let temp_dir =
            std::env::temp_dir().join(format!("quill_lua_folder_{}", std::process::id()));
        let plugin_dir = temp_dir.join("test_modular");
        let _ = fs::create_dir_all(&plugin_dir);

        let sub_module = plugin_dir.join("sub.lua");
        fs::write(
            &sub_module,
            "local M = {}\nfunction M.get_val() return 42 end\nreturn M",
        )
        .unwrap();

        let init_file = plugin_dir.join("init.lua");
        fs::write(
            &init_file,
            r#"
            local sub = require("sub")
            quill.storage_set("result", tostring(sub.get_val()))
            "#,
        )
        .unwrap();

        let plugins = load_scripts_from_dir(&temp_dir);
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].name(), "test_modular");

        assert_eq!(
            crate::storage::storage_get("test_modular", "result").as_deref(),
            Some("42")
        );

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
