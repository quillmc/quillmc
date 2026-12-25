//! Built-in commands for the Quill server platform (/quill, /plugins).

use quill_api::command::{Command, CommandSender};
use std::collections::HashSet;

pub const PREFIX: &str = "<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>» ";

fn format_plugins_and_scripts() -> (String, String) {
    let active = crate::manager::cached_plugin_infos();
    let (active_scripts, active_wasm): (Vec<_>, Vec<_>) =
        active.into_iter().partition(|p| p.is_script);

    let active_wasm_names: HashSet<String> = active_wasm
        .iter()
        .map(|p| p.name.to_ascii_lowercase())
        .collect();
    let active_script_names: HashSet<String> = active_scripts
        .iter()
        .map(|p| p.name.to_ascii_lowercase())
        .collect();

    // Check disk for unloaded WASM plugins
    let mut all_wasm = Vec::new();
    for p in &active_wasm {
        all_wasm.push((p.name.clone(), true));
    }
    if let Ok(entries) = std::fs::read_dir(crate::wasm::DEFAULT_PLUGINS_DIR) {
        for e in entries.flatten() {
            let path = e.path();
            if path.extension().and_then(|s| s.to_str()) == Some("wasm")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                && !active_wasm_names.contains(&stem.to_ascii_lowercase())
            {
                all_wasm.push((stem.to_string(), false));
            }
        }
    }
    all_wasm.sort_by_key(|a| a.0.to_ascii_lowercase());

    // Check disk for unloaded Lua scripts (standalone and directory scripts)
    let mut all_scripts = Vec::new();
    for p in &active_scripts {
        all_scripts.push((p.name.clone(), true));
    }
    if let Ok(entries) = std::fs::read_dir("scripts") {
        for e in entries.flatten() {
            let path = e.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("lua") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                    && !active_script_names.contains(&stem.to_ascii_lowercase())
                {
                    all_scripts.push((stem.to_string(), false));
                }
            } else if path.is_dir()
                && (path.join("init.lua").is_file() || path.join("main.lua").is_file())
                && let Some(stem) = path.file_name().and_then(|s| s.to_str())
                && !active_script_names.contains(&stem.to_ascii_lowercase())
            {
                all_scripts.push((stem.to_string(), false));
            }
        }
    }
    all_scripts.sort_by_key(|a| a.0.to_ascii_lowercase());

    let wasm_count = active_wasm.len();
    let wasm_str = if all_wasm.is_empty() {
        "<gray>(none)</gray>".to_string()
    } else {
        all_wasm
            .into_iter()
            .map(|(name, is_active)| {
                if is_active {
                    format!("<green>{name}</green>")
                } else {
                    format!("<red>{name}</red>")
                }
            })
            .collect::<Vec<_>>()
            .join("<dark_gray>, </dark_gray>")
    };

    let script_count = active_scripts.len();
    let script_str = if all_scripts.is_empty() {
        "<gray>(none)</gray>".to_string()
    } else {
        all_scripts
            .into_iter()
            .map(|(name, is_active)| {
                let display_name = if name.ends_with(".lua") {
                    name
                } else {
                    format!("{name}.lua")
                };
                if is_active {
                    format!("<green>{display_name}</green>")
                } else {
                    format!("<red>{display_name}</red>")
                }
            })
            .collect::<Vec<_>>()
            .join("<dark_gray>, </dark_gray>")
    };

    let wasm_line = format!(
        "<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>- <b><gradient:#F66D2B:#FF8945>ⓘ</gradient></b> <white>Plugins ({wasm_count}): {wasm_str}"
    );
    let script_line = format!(
        "<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>- <b><gradient:#F66D2B:#FF8945>ⓘ</gradient></b> <white>Scripts ({script_count}): {script_str}"
    );

    (wasm_line, script_line)
}

pub struct QuillCommand;

impl Command for QuillCommand {
    fn name(&self) -> &'static str {
        "quill"
    }

    fn description(&self) -> &'static str {
        "Displays Quill server platform information"
    }

    fn execute(&self, _sender: &CommandSender, _args: &[&str], replies: &mut Vec<String>) -> bool {
        const BUILD_TIME: &str = env!("QUILL_BUILD_TIME");
        replies.push(format!(
            "{PREFIX}<white>Running on <gradient:#F66D2B:#FF8945>QuillMC</gradient>"
        ));
        replies.push(format!(
            "<gray>QuillMC 26.3 <dark_gray>(build v1.0.0-{BUILD_TIME})</dark_gray>"
        ));
        replies.push("<reset>".to_string());
        replies.push("<white>Download it at <yellow>https://quillmc.eu</white>".to_string());
        true
    }
}

pub struct PluginsCommand;

impl Command for PluginsCommand {
    fn name(&self) -> &'static str {
        "plugins"
    }

    fn description(&self) -> &'static str {
        "Lists active Quill plugins"
    }

    fn execute(&self, _sender: &CommandSender, _args: &[&str], replies: &mut Vec<String>) -> bool {
        let (wasm_line, script_line) = format_plugins_and_scripts();
        replies.push(wasm_line);
        replies.push(script_line);
        true
    }
}

pub struct PluginCommand;

impl Command for PluginCommand {
    fn name(&self) -> &'static str {
        "plugin"
    }

    fn description(&self) -> &'static str {
        "Manages Quill plugins and scripts (/plugin <list|load|unload|reload>)"
    }

    fn usage(&self) -> &'static str {
        "/plugin <list|load|unload|reload> [name]"
    }

    fn permission(&self) -> Option<&str> {
        Some("quill.command.plugin")
    }

    fn execute(&self, _sender: &CommandSender, args: &[&str], replies: &mut Vec<String>) -> bool {
        if args.is_empty() {
            replies.push("<dark_gray><st>        </st></dark_gray> <b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray><st>        </st></dark_gray>".to_string());
            replies.push("<reset>".to_string());
            replies.push(
                "<dark_gray>- <white>/plugin load (plugin/script)</white></dark_gray>".to_string(),
            );
            replies.push(
                "<dark_gray>- <white>/plugin unload (plugin/script)</white></dark_gray>"
                    .to_string(),
            );
            replies.push(
                "<dark_gray>- <white>/plugin reload (plugin/script)</white></dark_gray>"
                    .to_string(),
            );
            replies.push("<dark_gray>- <white>/plugin list</white></dark_gray>".to_string());
            replies.push("<reset>".to_string());
            return true;
        }

        match args[0].to_ascii_lowercase().as_str() {
            "list" => {
                let (wasm_line, script_line) = format_plugins_and_scripts();
                replies.push(wasm_line);
                replies.push(script_line);
                true
            }
            "load" => {
                if args.len() < 2 {
                    replies.push(format!(
                        "{PREFIX}<red>Specify target: /plugin load (plugin/script)</red>"
                    ));
                    return true;
                }
                let target = args[1];
                match crate::manager::load_plugin(target) {
                    Ok(loaded_name) => {
                        replies.push(format!(
                            "{PREFIX}<green>Successfully loaded {loaded_name}!</green>"
                        ));
                    }
                    Err(e) => {
                        replies.push(format!("{PREFIX}<red>Failed to load '{target}': {e}</red>"));
                    }
                }
                true
            }
            "unload" => {
                if args.len() < 2 {
                    replies.push(format!(
                        "{PREFIX}<red>Specify target: /plugin unload (plugin/script)</red>"
                    ));
                    return true;
                }
                let target = args[1];
                if crate::manager::unload_plugin(target) {
                    replies.push(format!(
                        "{PREFIX}<green>Successfully unloaded '{target}'.</green>"
                    ));
                } else {
                    replies.push(format!(
                        "{PREFIX}<red>Plugin or script '{target}' is not loaded.</red>"
                    ));
                }
                true
            }
            "reload" => {
                if args.len() >= 2 {
                    let target = args[1];
                    match crate::manager::load_plugin(target) {
                        Ok(reloaded_name) => {
                            replies.push(format!(
                                "{PREFIX}<green>Successfully reloaded {reloaded_name}!</green>"
                            ));
                        }
                        Err(e) => {
                            replies.push(format!(
                                "{PREFIX}<red>Failed to reload '{target}': {e}</red>"
                            ));
                        }
                    }
                } else {
                    replies.push(format!(
                        "{PREFIX}<yellow>Reloading all plugins and scripts...</yellow>"
                    ));
                    let (scripts, total) = crate::manager::reload_all();
                    replies.push(format!(
                        "{PREFIX}<green>Reload complete! ({total} total, {scripts} scripts)</green>"
                    ));
                }
                true
            }
            _ => {
                replies.push(format!("{PREFIX}<white>Unknown subcommand."));
                true
            }
        }
    }

    fn tab_complete(&self, _sender: &CommandSender, args: &[&str]) -> Vec<String> {
        if args.is_empty() {
            return vec![
                "list".into(),
                "load".into(),
                "unload".into(),
                "reload".into(),
            ];
        }
        if args.len() == 1 {
            let prefix = args[0].to_ascii_lowercase();
            return ["list", "load", "unload", "reload"]
                .iter()
                .filter(|sub| sub.starts_with(&prefix))
                .map(|s| (*s).to_string())
                .collect();
        }
        if args.len() == 2 {
            let sub = args[0].to_ascii_lowercase();
            let prefix = args[1].to_ascii_lowercase();
            match sub.as_str() {
                "load" => {
                    let mut files = Vec::new();
                    if let Ok(entries) = std::fs::read_dir("scripts") {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("lua")
                            {
                                if let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                                    && stem.to_ascii_lowercase().starts_with(&prefix)
                                {
                                    files.push(stem.to_string());
                                }
                            } else if p.is_dir()
                                && (p.join("init.lua").is_file() || p.join("main.lua").is_file())
                                && let Some(name) = p.file_name().and_then(|s| s.to_str())
                                && name.to_ascii_lowercase().starts_with(&prefix)
                            {
                                files.push(name.to_string());
                            }
                        }
                    }
                    if let Ok(entries) = std::fs::read_dir(crate::wasm::DEFAULT_PLUGINS_DIR) {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.extension().and_then(|s| s.to_str()) == Some("wasm")
                                && let Some(name) = p.file_name().and_then(|s| s.to_str())
                                && name.to_ascii_lowercase().starts_with(&prefix)
                            {
                                files.push(name.to_string());
                            }
                        }
                    }
                    files.sort();
                    return files;
                }
                "unload" | "reload" => {
                    let plugins = crate::manager::cached_plugin_infos();
                    let mut names: Vec<String> = plugins
                        .into_iter()
                        .map(|p| {
                            if p.is_script {
                                format!("{}.script", p.name)
                            } else {
                                p.name
                            }
                        })
                        .filter(|n| n.to_ascii_lowercase().starts_with(&prefix))
                        .collect();
                    names.sort();
                    return names;
                }
                _ => {}
            }
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_tab_complete() {
        let cmd = PluginCommand;
        let sender = CommandSender::Console;

        let subs = cmd.tab_complete(&sender, &[]);
        assert_eq!(subs, vec!["list", "load", "unload", "reload"]);

        let subs_l = cmd.tab_complete(&sender, &["l"]);
        assert_eq!(subs_l, vec!["list", "load"]);

        let subs_un = cmd.tab_complete(&sender, &["un"]);
        assert_eq!(subs_un, vec!["unload"]);
    }
}
