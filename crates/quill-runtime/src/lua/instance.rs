//! Lua plugin execution environment using mlua.

use mlua::{Function, Lua};
use quill_api::command::{Command, CommandSender};
use quill_api::event::{
    BlockBreakEvent, BlockPlaceEvent, PlayerChatEvent,
    PlayerCommandPreprocessEvent, PlayerInteractEvent, PlayerJoinEvent, PlayerQuitEvent, ServerTickEvent,
};
use parking_lot::ReentrantMutex;
use quill_api::plugin::{Plugin, PluginMetadata};
use std::sync::Arc;

pub struct LuaCommand {
    pub plugin_name: String,
    pub name: String,
    pub description: String,
    pub usage: String,
    pub permission: Option<String>,
    pub permission_message: Option<String>,
    pub lua: Arc<ReentrantMutex<Lua>>,
}

impl Command for LuaCommand {
    fn name(&self) -> &str {
        &self.name
    }
    fn description(&self) -> &str {
        &self.description
    }
    fn usage(&self) -> &str {
        &self.usage
    }
    fn permission(&self) -> Option<&str> {
        self.permission.as_deref()
    }
    fn permission_message(&self) -> Option<&str> {
        self.permission_message.as_deref()
    }
    fn execute(&self, sender: &CommandSender, args: &[&str], replies: &mut Vec<String>) -> bool {
        let lua = self.lua.lock();
        let sender_table = match lua.create_table() {
            Ok(t) => {
                let (uuid_str, name_str, is_player) = match sender {
                    CommandSender::Player(p) => (p.uuid.to_string(), p.name.clone(), true),
                    CommandSender::Console => (String::new(), "CONSOLE".to_string(), false),
                };
                let _ = t.set("uuid", uuid_str);
                let _ = t.set("name", name_str);
                let _ = t.set("is_player", is_player);
                let _ = t.set("is_console", !is_player);
                t
            }
            Err(_) => return false,
        };
        let args_table = match lua.create_table() {
            Ok(t) => {
                for (i, arg) in args.iter().enumerate() {
                    let _ = t.set(i + 1, *arg);
                }
                t
            }
            Err(_) => return false,
        };

        if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_commands") {
            if let Ok(entry) = reg.get::<mlua::Value>(self.name.as_str()) {
                match entry {
                    mlua::Value::Function(func) => {
                        match func.call::<mlua::Value>((sender_table, args_table)) {
                            Ok(mlua::Value::Boolean(b)) => return b,
                            Ok(mlua::Value::String(s)) => {
                                if let Ok(s_str) = s.to_str() {
                                    replies.push(s_str.to_string());
                                }
                                return true;
                            }
                            Ok(_) => return true,
                            Err(e) => {
                                log::error!("[Lua] Error running /{}: {e}", self.name);
                                replies.push(format!("<red>Lua parancshiba: {e}</red>"));
                                return true;
                            }
                        }
                    }
                    mlua::Value::Table(tbl) => {
                        if let Ok(func) = tbl.get::<mlua::Function>("execute") {
                            match func.call::<mlua::Value>((sender_table, args_table)) {
                                Ok(mlua::Value::Boolean(b)) => return b,
                                Ok(mlua::Value::String(s)) => {
                                    if let Ok(s_str) = s.to_str() {
                                        replies.push(s_str.to_string());
                                    }
                                    return true;
                                }
                                Ok(_) => return true,
                                Err(e) => {
                                    log::error!("[Lua] Error running /{}: {e}", self.name);
                                    replies.push(format!("<red>Lua parancshiba: {e}</red>"));
                                    return true;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }

    fn tab_complete(&self, sender: &CommandSender, args: &[&str]) -> Vec<String> {
        let lua = self.lua.lock();
        let sender_table = match lua.create_table() {
            Ok(t) => {
                let (uuid_str, name_str, is_player) = match sender {
                    CommandSender::Player(p) => (p.uuid.to_string(), p.name.clone(), true),
                    CommandSender::Console => (String::new(), "CONSOLE".to_string(), false),
                };
                let _ = t.set("uuid", uuid_str);
                let _ = t.set("name", name_str);
                let _ = t.set("is_player", is_player);
                let _ = t.set("is_console", !is_player);
                t
            }
            Err(_) => return Vec::new(),
        };
        let args_table = match lua.create_table() {
            Ok(t) => {
                for (i, arg) in args.iter().enumerate() {
                    let _ = t.set(i + 1, *arg);
                }
                t
            }
            Err(_) => return Vec::new(),
        };

        if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_commands") {
            if let Ok(tbl) = reg.get::<mlua::Table>(self.name.as_str()) {
                if let Ok(func) = tbl.get::<mlua::Function>("tab_complete") {
                    if let Ok(res_tbl) = func.call::<mlua::Table>((sender_table, args_table)) {
                        let mut completions = Vec::new();
                        for val in res_tbl.sequence_values::<String>() {
                            if let Ok(s) = val {
                                completions.push(s);
                            }
                        }
                        return completions;
                    }
                }
            }
        }
        Vec::new()
    }
}

struct LuaPlaceholderExpansion {
    identifier: String,
    lua: Arc<ReentrantMutex<Lua>>,
}

impl quill_api::placeholder::PlaceholderExpansion for LuaPlaceholderExpansion {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn on_placeholder_request(
        &self,
        player: Option<&quill_api::types::PlayerRef>,
        params: &str,
    ) -> Option<String> {
        let lua = self.lua.lock();
        let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_placeholders") else { return None };
        let Ok(func) = reg.get::<mlua::Function>(&*self.identifier) else { return None };

        let player_val = match player {
            Some(p) => {
                let Ok(tbl) = lua.create_table() else { return None };
                let _ = tbl.set("uuid", p.uuid.to_string());
                let _ = tbl.set("name", p.name.clone());
                mlua::Value::Table(tbl)
            }
            None => mlua::Nil,
        };

        match func.call::<Option<String>>((player_val, params.to_string())) {
            Ok(s) => s,
            Err(e) => {
                log::error!("[Lua] Placeholder '{}' error: {e}", self.identifier);
                None
            }
        }
    }
}

pub struct LuaPluginInstance {
    name: String,
    lua: Arc<ReentrantMutex<Lua>>,
}

fn parse_player_target(val: &mlua::Value) -> Option<(u128, String)> {
    match val {
        mlua::Value::String(s) => {
            let str_val = s.to_str().ok()?;
            // 1. Try decimal u128
            if let Ok(uuid) = str_val.parse::<u128>() {
                let name = crate::manager::find_player_name_by_uuid(uuid)
                    .unwrap_or_else(|| format!("Player_{uuid}"));
                return Some((uuid, name));
            }
            // 2. Try hex UUID with or without hyphens
            let hex_str = str_val.replace('-', "");
            if hex_str.len() == 32 {
                if let Ok(uuid) = u128::from_str_radix(&hex_str, 16) {
                    let name = crate::manager::find_player_name_by_uuid(uuid)
                        .unwrap_or_else(|| str_val.to_string());
                    return Some((uuid, name));
                }
            }
            // 3. Try finding player by username across online players, permissions, and ops.json
            if let Some((uuid, name)) = crate::manager::find_player_by_name(&str_val) {
                return Some((uuid, name));
            }
            // Fallback hash
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            format!("Player:{}", str_val.to_lowercase()).hash(&mut hasher);
            let h = hasher.finish() as u128;
            Some((h, str_val.to_string()))
        }
        mlua::Value::Integer(i) if *i >= 0 => {
            let uuid = *i as u128;
            let name = crate::manager::find_player_name_by_uuid(uuid)
                .unwrap_or_else(|| format!("Player_{uuid}"));
            Some((uuid, name))
        }
        mlua::Value::Table(t) => {
            if let Ok(uuid_val) = t.get::<mlua::Value>("uuid") {
                if let Some((uuid, _)) = parse_player_target(&uuid_val) {
                    let name: String = t.get("name").unwrap_or_else(|_| {
                        crate::manager::find_player_name_by_uuid(uuid)
                            .unwrap_or_else(|| format!("Player_{uuid}"))
                    });
                    return Some((uuid, name));
                }
            }
            if let Ok(name) = t.get::<String>("name") {
                if let Some((uuid, real_name)) = crate::manager::find_player_by_name(&name) {
                    return Some((uuid, real_name));
                }
            }
            None
        }
        _ => None,
    }
}

impl LuaPluginInstance {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn from_source(name: impl Into<String>, source: &str) -> mlua::Result<Self> {
        Self::from_source_with_dir(name, source, None)
    }

    pub fn from_source_with_dir(
        name: impl Into<String>,
        source: &str,
        base_dir: Option<&std::path::Path>,
    ) -> mlua::Result<Self> {
        let name_str = name.into();
        let lua = Lua::new();

        // Configure package.path so require() resolves modules in scripts/<plugin_name>/
        if let Ok(pkg) = lua.globals().get::<mlua::Table>("package") {
            if let Ok(cur_path) = pkg.get::<String>("path") {
                let dir_extra = if let Some(bd) = base_dir {
                    let bd_str = bd.display().to_string();
                    format!("{bd_str}/?.lua;{bd_str}/?/init.lua;")
                } else {
                    String::new()
                };
                let new_path = format!(
                    "{dir_extra}./scripts/{name_str}/?.lua;./scripts/{name_str}/?/init.lua;./scripts/?.lua;./scripts/?/init.lua;./?.lua;{cur_path}"
                );
                let _ = pkg.set("path", new_path);
            }
        }

        // Registry for Lua registered commands
        let cmd_reg = lua.create_table()?;
        lua.globals().set("__quill_commands", cmd_reg)?;

        // Registry for Lua registered placeholder expansions
        let ph_reg = lua.create_table()?;
        lua.globals().set("__quill_placeholders", ph_reg)?;

        let lua_arc = Arc::new(ReentrantMutex::new(lua));

        // Register host bridge API under global table `quill`
        let quill_table = lua_arc.lock().create_table()?;

        {
            let lua = lua_arc.lock();

            // quill.register_command(name, handler_or_table)
            let reg_plugin_name = name_str.clone();
            let reg_lua = lua_arc.clone();
            quill_table.set(
                "register_command",
                lua.create_function(move |lua, (cmd_name, handler): (String, mlua::Value)| {
                    let name = cmd_name.trim().trim_start_matches('/').to_string();
                    if name.is_empty() {
                        return Ok(());
                    }
                    let mut desc = String::new();
                    let mut usage = format!("/{name}");
                    let mut perm = None;
                    let mut perm_msg = None;

                    if let mlua::Value::Table(ref t) = handler {
                        if let Ok(d) = t.get::<String>("description") {
                            desc = d;
                        }
                        if let Ok(u) = t.get::<String>("usage") {
                            usage = u;
                        }
                        if let Ok(p) = t.get::<String>("permission") {
                            perm = Some(p);
                        }
                        if let Ok(pm) = t.get::<String>("permission_message") {
                            perm_msg = Some(pm);
                        }
                    }

                    if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_commands") {
                        let _ = reg.set(name.clone(), handler);
                    }

                    let cmd = Arc::new(LuaCommand {
                        plugin_name: reg_plugin_name.clone(),
                        name,
                        description: desc,
                        usage,
                        permission: perm,
                        permission_message: perm_msg,
                        lua: reg_lua.clone(),
                    });
                    crate::manager::register_plugin_command(&reg_plugin_name, cmd);
                    Ok(())
                })?,
            )?;

        // quill.broadcast_chat(message)
        quill_table.set(
            "broadcast_chat",
            lua.create_function(|_, msg: String| {
                crate::virtual_queue::broadcast_chat(&msg);
                Ok(())
            })?,
        )?;

        // quill.send_message(target, message)
        quill_table.set(
            "send_message",
            lua.create_function(|_, (target, msg): (mlua::Value, String)| {
                let is_console = match &target {
                    mlua::Value::Table(t) => t.get::<bool>("is_console").unwrap_or(false),
                    mlua::Value::String(s) => s.to_str().map(|s| s.eq_ignore_ascii_case("console")).unwrap_or(false),
                    _ => false,
                };
                if is_console {
                    crate::virtual_queue::send_message(None, &msg);
                } else if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::virtual_queue::send_message(Some(uuid), &msg);
                }
                Ok(())
            })?,
        )?;

        // quill.send_title(target, title, subtitle)
        quill_table.set(
            "send_title",
            lua.create_function(|_, (target, title, subtitle): (mlua::Value, String, Option<String>)| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::virtual_queue::send_title(uuid, &title, subtitle.as_deref());
                }
                Ok(())
            })?,
        )?;

        // quill.send_action_bar(target, message)
        quill_table.set(
            "send_action_bar",
            lua.create_function(|_, (target, msg): (mlua::Value, String)| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::virtual_queue::send_action_bar(uuid, &msg);
                }
                Ok(())
            })?,
        )?;

        // quill.teleport(target, x, y, z)
        quill_table.set(
            "teleport",
            lua.create_function(|_, (target, x, y, z): (mlua::Value, f64, f64, f64)| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::virtual_queue::teleport_player(uuid, x, y, z, 0.0, 0.0);
                }
                Ok(())
            })?,
        )?;

        // quill.set_block(x, y, z, state_id)
        quill_table.set(
            "set_block",
            lua.create_function(|_, (x, y, z, state_id): (i32, i32, i32, u32)| {
                crate::virtual_queue::set_world_block(x, y, z, state_id);
                Ok(())
            })?,
        )?;

        // quill.fake_block(target_opt, x, y, z, state_id)
        quill_table.set(
            "fake_block",
            lua.create_function(|_, (target_val, x, y, z, state_id): (Option<mlua::Value>, i32, i32, i32, u32)| {
                let target = target_val.and_then(|v| parse_player_target(&v).map(|(u, _)| u));
                crate::virtual_queue::send_fake_block(target, x, y, z, state_id);
                Ok(())
            })?,
        )?;

        // quill.connect_server(target, server)
        quill_table.set(
            "connect_server",
            lua.create_function(|_, (target, server): (mlua::Value, String)| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::proxy::connect_to_server(uuid, &server);
                }
                Ok(())
            })?,
        )?;

        let plugin_storage_name = name_str.clone();
        // quill.storage_set(key, val)
        let s_name = plugin_storage_name.clone();
        quill_table.set(
            "storage_set",
            lua.create_function(move |_, (k, v): (String, String)| {
                crate::storage::storage_set(&s_name, &k, &v);
                Ok(())
            })?,
        )?;

        // quill.storage_get(key) -> string or nil
        let g_name = plugin_storage_name;
        quill_table.set(
            "storage_get",
            lua.create_function(move |_, k: String| {
                Ok(crate::storage::storage_get(&g_name, &k))
            })?,
        )?;

        // quill.has_permission(target, node) -> bool
        quill_table.set(
            "has_permission",
            lua.create_function(|_, (target, node): (mlua::Value, String)| {
                if let mlua::Value::Table(ref t) = target {
                    if let Ok(true) = t.get::<bool>("is_console") {
                        return Ok(true);
                    }
                }
                if let mlua::Value::String(ref s) = target {
                    if let Ok(str_val) = s.to_str() {
                        if str_val.eq_ignore_ascii_case("console") {
                            return Ok(true);
                        }
                    }
                }
                if let Some((uuid, _)) = parse_player_target(&target) {
                    Ok(crate::manager::has_permission(uuid, &node))
                } else {
                    Ok(false)
                }
            })?,
        )?;

        // quill.set_permission(target, node, value_opt)
        quill_table.set(
            "set_permission",
            lua.create_function(|_, (target, node, val_opt): (mlua::Value, String, Option<bool>)| {
                if let Some((uuid, name)) = parse_player_target(&target) {
                    crate::manager::set_user_permission(uuid, &name, &node, val_opt.unwrap_or(true));
                }
                Ok(())
            })?,
        )?;

        // quill.unset_permission(target, node)
        quill_table.set(
            "unset_permission",
            lua.create_function(|_, (target, node): (mlua::Value, String)| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::manager::unset_user_permission(uuid, &node);
                }
                Ok(())
            })?,
        )?;

        // quill.is_op(target) -> bool
        quill_table.set(
            "is_op",
            lua.create_function(|_, target: mlua::Value| {
                if let mlua::Value::Table(ref t) = target {
                    if let Ok(true) = t.get::<bool>("is_console") {
                        return Ok(true);
                    }
                }
                if let Some((uuid, _)) = parse_player_target(&target) {
                    Ok(crate::manager::is_player_op(uuid))
                } else {
                    Ok(false)
                }
            })?,
        )?;

        // quill.set_op(target, op_val)
        quill_table.set(
            "set_op",
            lua.create_function(|_, (target, op): (mlua::Value, bool)| {
                if let Some((uuid, name)) = parse_player_target(&target) {
                    crate::manager::set_player_op(uuid, &name, op);
                }
                Ok(())
            })?,
        )?;

        // quill.get_player_prefix(target) -> string or nil
        quill_table.set(
            "get_player_prefix",
            lua.create_function(|_, target: mlua::Value| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    Ok(crate::manager::get_player_prefix(uuid))
                } else {
                    Ok(None)
                }
            })?,
        )?;

        // quill.set_player_prefix(target, prefix_opt)
        quill_table.set(
            "set_player_prefix",
            lua.create_function(|_, (target, prefix): (mlua::Value, Option<String>)| {
                if let Some((uuid, name)) = parse_player_target(&target) {
                    crate::manager::set_player_prefix(uuid, &name, prefix);
                }
                Ok(())
            })?,
        )?;

        // quill.get_player_suffix(target) -> string or nil
        quill_table.set(
            "get_player_suffix",
            lua.create_function(|_, target: mlua::Value| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    Ok(crate::manager::get_player_suffix(uuid))
                } else {
                    Ok(None)
                }
            })?,
        )?;

        // quill.set_player_suffix(target, suffix_opt)
        quill_table.set(
            "set_player_suffix",
            lua.create_function(|_, (target, suffix): (mlua::Value, Option<String>)| {
                if let Some((uuid, name)) = parse_player_target(&target) {
                    crate::manager::set_player_suffix(uuid, &name, suffix);
                }
                Ok(())
            })?,
        )?;

        // quill.get_player_groups(target) -> table
        quill_table.set(
            "get_player_groups",
            lua.create_function(|lua, target: mlua::Value| {
                let groups = if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::manager::get_player_groups(uuid)
                } else {
                    Vec::new()
                };
                let t = lua.create_table()?;
                for (i, g) in groups.into_iter().enumerate() {
                    t.set(i + 1, g)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.get_players() -> table
        quill_table.set(
            "get_players",
            lua.create_function(|lua, ()| {
                let players = crate::manager::get_all_player_names();
                let t = lua.create_table()?;
                for (i, p) in players.into_iter().enumerate() {
                    t.set(i + 1, p)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.get_online_players() -> table
        quill_table.set(
            "get_online_players",
            lua.create_function(|lua, ()| {
                let players = crate::manager::get_online_player_names();
                let t = lua.create_table()?;
                for (i, p) in players.into_iter().enumerate() {
                    t.set(i + 1, p)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.get_known_permissions() -> table
        quill_table.set(
            "get_known_permissions",
            lua.create_function(|lua, ()| {
                let perms = crate::manager::get_known_permissions();
                let t = lua.create_table()?;
                for (i, p) in perms.into_iter().enumerate() {
                    t.set(i + 1, p)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.get_player_permissions(target) -> table
        quill_table.set(
            "get_player_permissions",
            lua.create_function(|lua, target: mlua::Value| {
                let perms = if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::manager::get_player_permissions(uuid)
                } else {
                    Vec::new()
                };
                let t = lua.create_table()?;
                for (i, p) in perms.into_iter().enumerate() {
                    t.set(i + 1, p)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.get_group_permissions(group) -> table
        quill_table.set(
            "get_group_permissions",
            lua.create_function(|lua, group: String| {
                let perms = crate::manager::get_group_permissions(&group);
                let t = lua.create_table()?;
                for (i, p) in perms.into_iter().enumerate() {
                    t.set(i + 1, p)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.add_player_group(target, group)
        quill_table.set(
            "add_player_group",
            lua.create_function(|_, (target, group): (mlua::Value, String)| {
                if let Some((uuid, name)) = parse_player_target(&target) {
                    crate::manager::add_player_group(uuid, &name, &group);
                }
                Ok(())
            })?,
        )?;

        // quill.remove_player_group(target, group)
        quill_table.set(
            "remove_player_group",
            lua.create_function(|_, (target, group): (mlua::Value, String)| {
                if let Some((uuid, _)) = parse_player_target(&target) {
                    crate::manager::remove_player_group(uuid, &group);
                }
                Ok(())
            })?,
        )?;

        // Group operations
        // quill.create_group(name, weight_opt)
        quill_table.set(
            "create_group",
            lua.create_function(|_, (name, weight): (String, Option<i32>)| {
                crate::manager::create_group(&name, weight.unwrap_or(0));
                Ok(())
            })?,
        )?;

        // quill.delete_group(name) -> bool
        quill_table.set(
            "delete_group",
            lua.create_function(|_, name: String| {
                Ok(crate::manager::delete_group(&name))
            })?,
        )?;

        // quill.get_groups() -> table
        quill_table.set(
            "get_groups",
            lua.create_function(|lua, _: ()| {
                let groups = crate::manager::get_all_groups();
                let t = lua.create_table()?;
                for (i, g) in groups.into_iter().enumerate() {
                    t.set(i + 1, g)?;
                }
                Ok(t)
            })?,
        )?;

        // quill.set_group_permission(group, node, value_opt)
        quill_table.set(
            "set_group_permission",
            lua.create_function(|_, (group, node, val_opt): (String, String, Option<bool>)| {
                crate::manager::set_group_permission(&group, &node, val_opt.unwrap_or(true));
                Ok(())
            })?,
        )?;

        // quill.unset_group_permission(group, node)
        quill_table.set(
            "unset_group_permission",
            lua.create_function(|_, (group, node): (String, String)| {
                crate::manager::unset_group_permission(&group, &node);
                Ok(())
            })?,
        )?;

        // quill.get_group_prefix(group) -> string or nil
        quill_table.set(
            "get_group_prefix",
            lua.create_function(|_, group: String| {
                Ok(crate::manager::get_group_prefix(&group))
            })?,
        )?;

        // quill.set_group_prefix(group, prefix_opt)
        quill_table.set(
            "set_group_prefix",
            lua.create_function(|_, (group, prefix): (String, Option<String>)| {
                crate::manager::set_group_prefix(&group, prefix);
                Ok(())
            })?,
        )?;

        // quill.get_group_suffix(group) -> string or nil
        quill_table.set(
            "get_group_suffix",
            lua.create_function(|_, group: String| {
                Ok(crate::manager::get_group_suffix(&group))
            })?,
        )?;

        // quill.set_group_suffix(group, suffix_opt)
        quill_table.set(
            "set_group_suffix",
            lua.create_function(|_, (group, suffix): (String, Option<String>)| {
                crate::manager::set_group_suffix(&group, suffix);
                Ok(())
            })?,
        )?;

        // quill.get_group_weight(group) -> int or nil
        quill_table.set(
            "get_group_weight",
            lua.create_function(|_, group: String| {
                Ok(crate::manager::get_group_weight(&group))
            })?,
        )?;

        // quill.set_group_weight(group, weight)
        quill_table.set(
            "set_group_weight",
            lua.create_function(|_, (group, weight): (String, i32)| {
                crate::manager::set_group_weight(&group, weight);
                Ok(())
            })?,
        )?;

        // quill.add_group_parent(group, parent)
        quill_table.set(
            "add_group_parent",
            lua.create_function(|_, (group, parent): (String, String)| {
                crate::manager::add_group_parent(&group, &parent);
                Ok(())
            })?,
        )?;

        // quill.remove_group_parent(group, parent)
        quill_table.set(
            "remove_group_parent",
            lua.create_function(|_, (group, parent): (String, String)| {
                crate::manager::remove_group_parent(&group, &parent);
                Ok(())
            })?,
        )?;

        // quill.save_permissions() -> bool
        quill_table.set(
            "save_permissions",
            lua.create_function(|_, _: ()| {
                Ok(crate::manager::save_permissions().is_ok())
            })?,
        )?;

        // quill.load_permissions() -> bool
        quill_table.set(
            "load_permissions",
            lua.create_function(|_, _: ()| {
                Ok(crate::manager::reload_permissions().is_ok())
            })?,
        )?;

        // quill.set_chat_format(format)
        quill_table.set(
            "set_chat_format",
            lua.create_function(|_, fmt: String| {
                crate::manager::set_chat_format(&fmt);
                Ok(())
            })?,
        )?;

        // quill.get_chat_format() -> string
        quill_table.set(
            "get_chat_format",
            lua.create_function(|_, _: ()| {
                Ok(crate::manager::get_chat_format())
            })?,
        )?;

        // quill.set_permission_handler(handler_fn)
        let hook_lua = lua_arc.clone();
        quill_table.set(
            "set_permission_handler",
            lua.create_function(move |lua, handler: Option<mlua::Function>| {
                if let Some(func) = handler {
                    let key = "__quill_custom_permission_handler";
                    let _ = lua.globals().set(key, func);
                    let h_lua = hook_lua.clone();
                    crate::manager::set_permission_hook(Some(Arc::new(move |uuid, node| {
                        let lua = h_lua.lock();
                        let Ok(func) = lua.globals().get::<mlua::Function>("__quill_custom_permission_handler") else { return None };
                        match func.call::<Option<bool>>((uuid.to_string(), node.to_string())) {
                            Ok(b) => b,
                            Err(e) => {
                                log::error!("[Lua] Permission handler error: {e}");
                                None
                            }
                        }
                    })));
                } else {
                    let _ = lua.globals().set("__quill_custom_permission_handler", mlua::Nil);
                    crate::manager::set_permission_hook(None);
                }
                Ok(())
            })?,
        )?;

        // quill.set_placeholders(target_or_text, [text]) -> string
        quill_table.set(
            "set_placeholders",
            lua.create_function(|_, (arg1, arg2): (mlua::Value, Option<mlua::Value>)| {
                let (player_ref_holder, text) = match arg2 {
                    Some(mlua::Value::String(s)) => {
                        let text = s.to_str().map(|b| b.to_string()).unwrap_or_default();
                        let p = parse_player_target(&arg1).map(|(u, n)| quill_api::types::PlayerRef::new(u, n));
                        (p, text)
                    }
                    Some(ref second) => {
                        let text = match &arg1 {
                            mlua::Value::String(s) => s.to_str().map(|b| b.to_string()).unwrap_or_default(),
                            _ => String::new(),
                        };
                        let p = parse_player_target(second).map(|(u, n)| quill_api::types::PlayerRef::new(u, n));
                        (p, text)
                    }
                    None => {
                        let text = match &arg1 {
                            mlua::Value::String(s) => s.to_str().map(|b| b.to_string()).unwrap_or_default(),
                            _ => String::new(),
                        };
                        (None, text)
                    }
                };

                let res = crate::placeholder::set_placeholders(player_ref_holder.as_ref(), &text);
                Ok(res)
            })?,
        )?;

        // quill.register_placeholder(identifier, handler_fn)
        let ph_lua = lua_arc.clone();
        quill_table.set(
            "register_placeholder",
            lua.create_function(move |lua, (identifier, handler): (String, mlua::Function)| {
                let id_lower = identifier.to_lowercase();
                if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_placeholders") {
                    let _ = reg.set(id_lower.clone(), handler);
                }
                let expansion = LuaPlaceholderExpansion {
                    identifier: id_lower,
                    lua: ph_lua.clone(),
                };
                crate::placeholder::register_expansion(Box::new(expansion));
                Ok(())
            })?,
        )?;

            lua.globals().set("quill", quill_table)?;

            // Execute initial script chunk
            lua.load(source).exec()?;
        }

        Ok(Self {
            name: name_str,
            lua: lua_arc,
        })
    }
}

impl Drop for LuaPluginInstance {
    fn drop(&mut self) {
        crate::manager::unregister_plugin_commands(&self.name);
    }
}

impl Plugin for LuaPluginInstance {
    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: self.name.clone(),
            version: "1.0.0".to_string(),
            description: Some("Lua script plugin".to_string()),
            authors: vec!["Lua Developer".to_string()],
            is_script: true,
        }
    }

    fn on_enable(&mut self) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_enable") {
            let _ = func.call::<()>(());
        }
    }

    fn on_disable(&mut self) {
        crate::manager::unregister_plugin_commands(&self.name);
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_disable") {
            let _ = func.call::<()>(());
        }
    }

    fn on_server_tick(&mut self, event: &ServerTickEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_server_tick") {
            let _ = func.call::<()>(event.tick as i64);
        }
    }

    fn on_block_break(&mut self, event: &mut BlockBreakEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_break") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.pos.x, event.pos.y, event.pos.z)) {
                if cancelled {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_block_place(&mut self, event: &mut BlockPlaceEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_place") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.pos.x, event.pos.y, event.pos.z)) {
                if cancelled {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_chat(&mut self, event: &mut PlayerChatEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_chat") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.player.name.clone(), event.message.clone())) {
                if cancelled {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_command(&mut self, event: &mut PlayerCommandPreprocessEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_command") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.command.clone())) {
                if cancelled {
                    event.cancelled = true;
                }
            }
        }
    }

    fn on_player_join(&mut self, event: &PlayerJoinEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_join") {
            let uuid_str = event.player.uuid.to_string();
            let _ = func.call::<()>((uuid_str, event.player.name.clone()));
        }
    }

    fn on_player_quit(&mut self, event: &PlayerQuitEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_quit") {
            let uuid_str = event.player.uuid.to_string();
            let _ = func.call::<()>((uuid_str, event.player.name.clone()));
        }
    }

    fn on_player_interact(&mut self, event: &mut PlayerInteractEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_interact") {
            if let Ok(ev_tbl) = lua.create_table() {
                let _ = ev_tbl.set("player_uuid", event.player.uuid.to_string());
                let _ = ev_tbl.set("player_name", event.player.name.clone());
                let _ = ev_tbl.set("action", event.action.as_str());
                let _ = ev_tbl.set("hand", if event.hand == 1 { "OFF_HAND" } else { "MAIN_HAND" });
                let _ = ev_tbl.set("item", event.item.clone());
                if let Some(target_block) = &event.target_block {
                    if let Ok(b_tbl) = lua.create_table() {
                        let _ = b_tbl.set("x", target_block.x);
                        let _ = b_tbl.set("y", target_block.y);
                        let _ = b_tbl.set("z", target_block.z);
                        let _ = ev_tbl.set("block", b_tbl);
                    }
                }
                if let Some(id) = event.target_entity_id {
                    let _ = ev_tbl.set("entity_id", id);
                }
                if let Ok(cancelled) = func.call::<bool>(ev_tbl) {
                    if cancelled {
                        event.cancelled = true;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quill_api::types::{BlockPos, PlayerRef};

    #[test]
    fn test_lua_plugin_lifecycle_and_cancel() {
        let script = r#"
            enabled_called = false

            function on_enable()
                enabled_called = true
                quill.storage_set("status", "running")
            end

            function on_block_break(player_uuid, x, y, z)
                if y < 64 then
                    return true -- cancel break
                end
                return false
            end
        "#;

        let mut plugin = LuaPluginInstance::from_source("LuaTest", script).expect("valid lua script");
        assert_eq!(plugin.metadata().name, "LuaTest");

        plugin.on_enable();
        let val = crate::storage::storage_get("LuaTest", "status");
        assert_eq!(val.as_deref(), Some("running"));

        let player = PlayerRef::new(12345, "Steve");

        // Allowed break at y=70
        let mut allow_ev = BlockBreakEvent {
            player: player.clone(),
            pos: BlockPos::new(10, 70, 10),
            cancelled: false,
        };
        plugin.on_block_break(&mut allow_ev);
        assert!(!allow_ev.cancelled);

        // Cancelled break at y=50
        let mut cancel_ev = BlockBreakEvent {
            player,
            pos: BlockPos::new(10, 50, 10),
            cancelled: false,
        };
        plugin.on_block_break(&mut cancel_ev);
        assert!(cancel_ev.cancelled);
    }

    #[test]
    fn test_lua_command_registration_and_tab_complete() {
        let script = r#"
            quill.register_command("warp", {
                description = "Warp to a location",
                usage = "/warp <target>",
                execute = function(sender, args)
                    if #args == 0 then
                        return "§cMissing warp name"
                    end
                    return "§aWarped to " .. args[1]
                end,
                tab_complete = function(sender, args)
                    return {"spawn", "shop", "pvp", "lobby"}
                end
            })
        "#;

        let plugin = LuaPluginInstance::from_source("WarpPlugin", script).expect("valid lua script");
        assert_eq!(plugin.metadata().name, "WarpPlugin");

        // Verify command registered in manager
        assert!(crate::manager::registered_command_names().contains(&"warp".to_string()));

        // Tab complete
        let sender = quill_api::command::CommandSender::Player(PlayerRef::new(1, "Steve"));
        let reg = crate::manager::commands_registry().read().unwrap();
        let cmd = reg.get("warp").expect("command registered");
        let completions = cmd.tab_complete(&sender, &["sp"]);
        assert_eq!(completions, vec!["spawn", "shop", "pvp", "lobby"]);

        // Execute command
        let mut replies = Vec::new();
        let handled = cmd.execute(&sender, &["shop"], &mut replies);
        assert!(handled);
        assert_eq!(replies, vec!["§aWarped to shop"]);
    }

    #[test]
    fn test_lua_player_interact() {
        let script = r#"
            last_action = ""
            last_item = ""

            function on_player_interact(event)
                last_action = event.action
                last_item = event.item or "none"
                if event.action == "RIGHT_CLICK_BLOCK" and event.item == "minecraft:stick" then
                    return true -- cancel interaction
                end
                return false
            end
        "#;

        let mut plugin = LuaPluginInstance::from_source("InteractPlugin", script).expect("valid lua script");
        let player = PlayerRef::new(100, "Alex");

        let mut allow_ev = PlayerInteractEvent {
            player: player.clone(),
            action: quill_api::event::InteractAction::RightClickAir,
            hand: 0,
            item: Some("minecraft:diamond_sword".into()),
            target_entity_id: None,
            target_block: None,
            cancelled: false,
        };
        plugin.on_player_interact(&mut allow_ev);
        assert!(!allow_ev.cancelled);

        let mut cancel_ev = PlayerInteractEvent {
            player,
            action: quill_api::event::InteractAction::RightClickBlock,
            hand: 0,
            item: Some("minecraft:stick".into()),
            target_entity_id: None,
            target_block: Some(quill_api::types::BlockPos::new(10, 64, 20)),
            cancelled: false,
        };
        plugin.on_player_interact(&mut cancel_ev);
        assert!(cancel_ev.cancelled);
    }

    #[test]
    fn test_lua_permissions() {
        let script = r#"
            quill.create_group("vip", 10)
            quill.set_group_permission("vip", "server.fly", true)
            quill.set_group_prefix("vip", "[VIP] ")

            quill.add_player_group("12345", "vip")
            quill.set_permission("12345", "custom.special", true)

            perm_fly = quill.has_permission("12345", "server.fly")
            perm_special = quill.has_permission("12345", "custom.special")
            perm_unknown = quill.has_permission("12345", "unknown.perm")
        "#;

        let _plugin = LuaPluginInstance::from_source("PermTestPlugin", script).expect("valid lua script");
        assert!(crate::manager::has_permission(12345, "server.fly"));
        assert!(crate::manager::has_permission(12345, "custom.special"));
        assert!(!crate::manager::has_permission(12345, "unknown.perm"));
        assert_eq!(crate::manager::get_player_prefix(12345), Some("[VIP] ".to_string()));
    }

    #[test]
    fn test_lua_placeholders() {
        let script = r#"
            quill.register_placeholder("custom", function(player, params)
                if params == "test" then
                    return "CustomWorks!"
                end
                return nil
            end)

            quill.set_player_prefix("9999", "[Admin] ")
            result = quill.set_placeholders("9999", "Prefix: %luckperms_prefix% - Tag: %custom_test%")
            quill.storage_set("ph_result", result)
        "#;

        let _plugin = LuaPluginInstance::from_source("PlaceholderPlugin", script).expect("valid lua script");
        assert_eq!(
            crate::storage::storage_get("PlaceholderPlugin", "ph_result").as_deref(),
            Some("Prefix: [Admin]  - Tag: CustomWorks!")
        );
    }
}
