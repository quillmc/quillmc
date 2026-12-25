//! Lua plugin execution environment using mlua.

use mlua::{Function, Lua};
use parking_lot::ReentrantMutex;
use quill_api::command::{Command, CommandArg, CommandArgValue, CommandSender};
use quill_api::event::{
    BlockBreakEvent, BlockPlaceEvent, PlayerChatEvent, PlayerCommandPreprocessEvent,
    PlayerInteractEvent, PlayerJoinEvent, PlayerQuitEvent, ServerTickEvent,
};
use quill_api::plugin::{Plugin, PluginMetadata};
use std::sync::Arc;

fn json_to_lua(lua: &Lua, value: &serde_json::Value) -> mlua::Result<mlua::Value> {
    Ok(match value {
        serde_json::Value::Null => mlua::Value::Nil,
        serde_json::Value::Bool(v) => mlua::Value::Boolean(*v),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                mlua::Value::Integer(i)
            } else {
                mlua::Value::Number(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => mlua::Value::String(lua.create_string(s)?),
        serde_json::Value::Array(items) => {
            let t = lua.create_table()?;
            for (i, item) in items.iter().enumerate() {
                t.set(i + 1, json_to_lua(lua, item)?)?;
            }
            mlua::Value::Table(t)
        }
        serde_json::Value::Object(map) => {
            let t = lua.create_table()?;
            for (k, v) in map {
                t.set(k.as_str(), json_to_lua(lua, v)?)?;
            }
            mlua::Value::Table(t)
        }
    })
}

fn lua_to_json(value: &mlua::Value) -> serde_json::Value {
    match value {
        mlua::Value::Nil => serde_json::Value::Null,
        mlua::Value::Boolean(v) => serde_json::Value::Bool(*v),
        mlua::Value::Integer(v) => serde_json::Value::from(*v),
        mlua::Value::Number(v) => serde_json::Number::from_f64(*v)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        mlua::Value::String(s) => {
            serde_json::Value::String(s.to_str().map(|v| v.to_string()).unwrap_or_default())
        }
        mlua::Value::Table(t) => {
            let mut array = Vec::new();
            let mut object = serde_json::Map::new();
            let mut all_indices = true;
            let mut expected = 1i64;
            let len = t.raw_len();
            if len > 0 {
                for i in 1..=len {
                    if let Ok(v) = t.get::<mlua::Value>(i as i64) {
                        array.push(lua_to_json(&v));
                    }
                }
                return serde_json::Value::Array(array);
            }
            for pair in t.pairs::<mlua::Value, mlua::Value>().flatten() {
                let (k, v) = pair;
                match k {
                    mlua::Value::Integer(i) if i == expected => {
                        expected += 1;
                        array.push(lua_to_json(&v));
                    }
                    _ => {
                        all_indices = false;
                        let key = match k {
                            mlua::Value::String(s) => {
                                s.to_str().map(|v| v.to_string()).unwrap_or_default()
                            }
                            other => format!("{other:?}"),
                        };
                        object.insert(key, lua_to_json(&v));
                    }
                }
            }
            if all_indices && !array.is_empty() {
                serde_json::Value::Array(array)
            } else {
                serde_json::Value::Object(object)
            }
        }
        _ => serde_json::Value::Null,
    }
}

pub struct LuaCommand {
    pub plugin_name: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub usage: String,
    pub permission: Option<String>,
    pub permission_message: Option<String>,
    pub args_spec: Vec<CommandArg>,
    pub lua: Arc<ReentrantMutex<Lua>>,
}

impl LuaCommand {
    fn run(
        &self,
        sender: &CommandSender,
        args: &[&str],
        parsed: &[CommandArgValue],
        replies: &mut Vec<String>,
    ) -> bool {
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
        let typed_table = match lua.create_table() {
            Ok(t) => {
                for (i, arg) in parsed.iter().enumerate() {
                    if let Ok(value) = serde_json::to_value(arg)
                        && let Ok(lua_value) = json_to_lua(&lua, &value)
                    {
                        let _ = t.set(i + 1, lua_value);
                    }
                }
                t
            }
            Err(_) => return false,
        };

        if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_commands")
            && let Ok(entry) = reg.get::<mlua::Value>(self.name.as_str())
        {
            let function = match entry {
                mlua::Value::Function(func) => Some(func),
                mlua::Value::Table(ref tbl) => tbl.get::<mlua::Function>("execute").ok(),
                _ => None,
            };
            if let Some(func) = function {
                match func.call::<mlua::Value>((sender_table, args_table, typed_table)) {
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
        false
    }
}

impl Command for LuaCommand {
    fn name(&self) -> &str {
        &self.name
    }
    fn plugin_name(&self) -> Option<&str> {
        Some(&self.plugin_name)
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
    fn aliases(&self) -> &[String] {
        &self.aliases
    }
    fn args(&self) -> &[CommandArg] {
        &self.args_spec
    }
    fn execute(&self, sender: &CommandSender, args: &[&str], replies: &mut Vec<String>) -> bool {
        self.run(sender, args, &[], replies)
    }
    fn execute_typed(
        &self,
        sender: &CommandSender,
        args: &[&str],
        parsed: &[CommandArgValue],
        replies: &mut Vec<String>,
    ) -> bool {
        self.run(sender, args, parsed, replies)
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

        if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_commands")
            && let Ok(tbl) = reg.get::<mlua::Table>(self.name.as_str())
            && let Ok(func) = tbl.get::<mlua::Function>("tab_complete")
            && let Ok(res_tbl) = func.call::<mlua::Table>((sender_table, args_table))
        {
            let mut completions = Vec::new();
            for s in res_tbl.sequence_values::<String>().flatten() {
                completions.push(s);
            }
            return completions;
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
        let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_placeholders") else {
            return None;
        };
        let Ok(func) = reg.get::<mlua::Function>(&*self.identifier) else {
            return None;
        };

        let player_val = match player {
            Some(p) => {
                let Ok(tbl) = lua.create_table() else {
                    return None;
                };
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
            if hex_str.len() == 32
                && let Ok(uuid) = u128::from_str_radix(&hex_str, 16)
            {
                let name = crate::manager::find_player_name_by_uuid(uuid)
                    .unwrap_or_else(|| str_val.to_string());
                return Some((uuid, name));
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
            if let Ok(uuid_val) = t.get::<mlua::Value>("uuid")
                && let Some((uuid, _)) = parse_player_target(&uuid_val)
            {
                let name: String = t.get("name").unwrap_or_else(|_| {
                    crate::manager::find_player_name_by_uuid(uuid)
                        .unwrap_or_else(|| format!("Player_{uuid}"))
                });
                return Some((uuid, name));
            }
            if let Ok(name) = t.get::<String>("name")
                && let Some((uuid, real_name)) = crate::manager::find_player_by_name(&name)
            {
                return Some((uuid, real_name));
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
        lua.set_hook(
            mlua::HookTriggers::new().every_nth_instruction(10_000),
            |_lua, _debug| {
                if crate::manager::plugin_call_deadline_exceeded() {
                    Err(mlua::Error::runtime("plugin execution timeout"))
                } else {
                    Ok(mlua::VmState::Continue)
                }
            },
        );

        // Configure package.path so require() resolves modules in scripts/<plugin_name>/
        if let Ok(pkg) = lua.globals().get::<mlua::Table>("package")
            && let Ok(cur_path) = pkg.get::<String>("path")
        {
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
                    let mut aliases = Vec::new();
                    let mut args_spec = Vec::new();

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
                        if let Ok(list) = t.get::<Vec<String>>("aliases") {
                            aliases = list;
                        }
                        if let Ok(list) = t.get::<mlua::Table>("args") {
                            for value in list.sequence_values::<mlua::Value>() {
                                let Ok(value) = value else { continue };
                                let name = match value {
                                    mlua::Value::String(s) => {
                                        s.to_str().ok().map(|s| s.to_string())
                                    }
                                    mlua::Value::Table(t) => t.get::<String>("type").ok(),
                                    _ => None,
                                };
                                if let Some(name) = name
                                    && let Some(arg) = CommandArg::from_name(&name)
                                {
                                    args_spec.push(arg);
                                }
                            }
                        }
                    }

                    if let Ok(reg) = lua.globals().get::<mlua::Table>("__quill_commands") {
                        let _ = reg.set(name.clone(), handler);
                    }

                    let cmd = Arc::new(LuaCommand {
                        plugin_name: reg_plugin_name.clone(),
                        name,
                        aliases,
                        description: desc,
                        usage,
                        permission: perm,
                        permission_message: perm_msg,
                        args_spec,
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
                        mlua::Value::String(s) => s
                            .to_str()
                            .map(|s| s.eq_ignore_ascii_case("console"))
                            .unwrap_or(false),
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
                lua.create_function(
                    |_, (target, title, subtitle): (mlua::Value, String, Option<String>)| {
                        if let Some((uuid, _)) = parse_player_target(&target) {
                            crate::virtual_queue::send_title(uuid, &title, subtitle.as_deref());
                        }
                        Ok(())
                    },
                )?,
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
                    if let mlua::Value::Table(ref t) = target
                        && let Ok(true) = t.get::<bool>("is_console")
                    {
                        return Ok(true);
                    }
                    if let mlua::Value::String(ref s) = target
                        && let Ok(str_val) = s.to_str()
                        && str_val.eq_ignore_ascii_case("console")
                    {
                        return Ok(true);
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
                lua.create_function(
                    |_, (target, node, val_opt): (mlua::Value, String, Option<bool>)| {
                        if let Some((uuid, name)) = parse_player_target(&target) {
                            crate::manager::set_user_permission(
                                uuid,
                                &name,
                                &node,
                                val_opt.unwrap_or(true),
                            );
                        }
                        Ok(())
                    },
                )?,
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
                    if let mlua::Value::Table(ref t) = target
                        && let Ok(true) = t.get::<bool>("is_console")
                    {
                        return Ok(true);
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
                lua.create_function(|_, name: String| Ok(crate::manager::delete_group(&name)))?,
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
                lua.create_function(
                    |_, (group, node, val_opt): (String, String, Option<bool>)| {
                        crate::manager::set_group_permission(
                            &group,
                            &node,
                            val_opt.unwrap_or(true),
                        );
                        Ok(())
                    },
                )?,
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
                lua.create_function(|_, _: ()| Ok(crate::manager::save_permissions().is_ok()))?,
            )?;

            // quill.load_permissions() -> bool
            quill_table.set(
                "load_permissions",
                lua.create_function(|_, _: ()| Ok(crate::manager::reload_permissions().is_ok()))?,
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
                lua.create_function(|_, _: ()| Ok(crate::manager::get_chat_format()))?,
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
                            let Ok(func) = lua
                                .globals()
                                .get::<mlua::Function>("__quill_custom_permission_handler")
                            else {
                                return None;
                            };
                            match func.call::<Option<bool>>((uuid.to_string(), node.to_string())) {
                                Ok(b) => b,
                                Err(e) => {
                                    log::error!("[Lua] Permission handler error: {e}");
                                    None
                                }
                            }
                        })));
                    } else {
                        let _ = lua
                            .globals()
                            .set("__quill_custom_permission_handler", mlua::Nil);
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
                            let p = parse_player_target(&arg1)
                                .map(|(u, n)| quill_api::types::PlayerRef::new(u, n));
                            (p, text)
                        }
                        Some(ref second) => {
                            let text = match &arg1 {
                                mlua::Value::String(s) => {
                                    s.to_str().map(|b| b.to_string()).unwrap_or_default()
                                }
                                _ => String::new(),
                            };
                            let p = parse_player_target(second)
                                .map(|(u, n)| quill_api::types::PlayerRef::new(u, n));
                            (p, text)
                        }
                        None => {
                            let text = match &arg1 {
                                mlua::Value::String(s) => {
                                    s.to_str().map(|b| b.to_string()).unwrap_or_default()
                                }
                                _ => String::new(),
                            };
                            (None, text)
                        }
                    };

                    let res =
                        crate::placeholder::set_placeholders(player_ref_holder.as_ref(), &text);
                    Ok(res)
                })?,
            )?;

            // quill.register_placeholder(identifier, handler_fn)
            let ph_lua = lua_arc.clone();
            quill_table.set(
                "register_placeholder",
                lua.create_function(
                    move |lua, (identifier, handler): (String, mlua::Function)| {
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
                    },
                )?,
            )?;

            quill_table.set(
                "shared_set",
                lua.create_function(|_, (key, val): (String, mlua::Value)| {
                    match val {
                        mlua::Value::String(s) => {
                            if let Ok(text) = s.to_str() {
                                crate::manager::shared_set_str(key, text.to_owned());
                            }
                        }
                        mlua::Value::Integer(i) => crate::manager::shared_set_i64(key, i),
                        mlua::Value::Number(n) => crate::manager::shared_set_f64(key, n),
                        mlua::Value::Boolean(b) => crate::manager::shared_set_bool(key, b),
                        mlua::Value::Nil => {
                            crate::manager::shared_delete(&key);
                        }
                        _ => {}
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "shared_get",
                lua.create_function(|lua, key: String| -> mlua::Result<mlua::Value> {
                    if let Ok(store) = crate::manager::shared_store().read()
                        && let Some(val) = store.get(&key)
                    {
                        return match val {
                            quill_api::event::SharedValue::Str(s) => {
                                Ok(mlua::Value::String(lua.create_string(s)?))
                            }
                            quill_api::event::SharedValue::Int(i) => Ok(mlua::Value::Integer(*i)),
                            quill_api::event::SharedValue::Float(f) => Ok(mlua::Value::Number(*f)),
                            quill_api::event::SharedValue::Bool(b) => Ok(mlua::Value::Boolean(*b)),
                        };
                    }
                    Ok(mlua::Value::Nil)
                })?,
            )?;

            quill_table.set(
                "shared_delete",
                lua.create_function(|_, key: String| Ok(crate::manager::shared_delete(&key)))?,
            )?;

            quill_table.set(
                "event_set",
                lua.create_function(|_, (key, val): (String, mlua::Value)| {
                    if let Ok(mut ctx) = crate::manager::active_event_context().lock() {
                        match val {
                            mlua::Value::String(s) => {
                                if let Ok(text) = s.to_str() {
                                    ctx.set_str(key, text.to_owned());
                                }
                            }
                            mlua::Value::Integer(i) => ctx.set_i64(key, i),
                            mlua::Value::Number(n) => ctx.set_f64(key, n),
                            mlua::Value::Boolean(b) => ctx.set_bool(key, b),
                            mlua::Value::Nil => {
                                ctx.remove(&key);
                            }
                            _ => {}
                        }
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "event_get",
                lua.create_function(|lua, key: String| -> mlua::Result<mlua::Value> {
                    if let Ok(ctx) = crate::manager::active_event_context().lock() {
                        if let Some(s) = ctx.get_str(&key) {
                            return Ok(mlua::Value::String(lua.create_string(s)?));
                        }
                        if let Some(i) = ctx.get_i64(&key) {
                            return Ok(mlua::Value::Integer(i));
                        }
                        if let Some(f) = ctx.get_f64(&key) {
                            return Ok(mlua::Value::Number(f));
                        }
                        if let Some(b) = ctx.get_bool(&key) {
                            return Ok(mlua::Value::Boolean(b));
                        }
                    }
                    Ok(mlua::Value::Nil)
                })?,
            )?;

            quill_table.set(
                "spawn_entity",
                lua.create_function(|_, (kind, x, y, z): (String, f64, f64, f64)| {
                    crate::virtual_queue::spawn_entity(&kind, x, y, z);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "drop_item",
                lua.create_function(|_, (x, y, z, item_id, count): (f64, f64, f64, i32, i32)| {
                    let item = quill_api::item::ItemStack::new(item_id, count);
                    crate::virtual_queue::drop_item(x, y, z, item);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "summon_entity",
                lua.create_function(
                    |_, (kind, x, y, z, nbt): (String, f64, f64, f64, Option<String>)| {
                        crate::virtual_queue::summon_entity(&kind, x, y, z, nbt.as_deref());
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "mob_navigate",
                lua.create_function(
                    |_,
                     (entity_id, x, y, z, reach, speed): (
                        i32,
                        f64,
                        f64,
                        f64,
                        Option<i32>,
                        Option<f64>,
                    )| {
                        crate::virtual_queue::mob_navigate(
                            entity_id,
                            x,
                            y,
                            z,
                            reach.unwrap_or(1),
                            speed.unwrap_or(1.0),
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "mob_follow",
                lua.create_function(|_, (entity_id, target, speed): (i32, i32, Option<f64>)| {
                    crate::virtual_queue::mob_follow(entity_id, target, speed.unwrap_or(1.0));
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "mob_stop",
                lua.create_function(|_, entity_id: i32| {
                    crate::virtual_queue::mob_stop(entity_id);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "mob_look_at",
                lua.create_function(|_, (entity_id, x, y, z): (i32, f64, f64, f64)| {
                    crate::virtual_queue::mob_look_at(entity_id, x, y, z);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "mob_attack",
                lua.create_function(|_, (entity_id, target): (i32, i32)| {
                    crate::virtual_queue::mob_attack(entity_id, target);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_entity_rotation",
                lua.create_function(|_, (entity_id, yaw, pitch): (i32, f32, f32)| {
                    crate::virtual_queue::set_entity_rotation(entity_id, yaw, pitch);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "merge_entity_nbt",
                lua.create_function(|_, (entity_id, nbt): (i32, String)| {
                    crate::virtual_queue::merge_entity_nbt(entity_id, &nbt);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_death_keep",
                lua.create_function(
                    |_, (uuid_str, keep_inventory, keep_level): (String, bool, Option<bool>)| {
                        let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                        crate::manager::set_death_keep(
                            uuid,
                            keep_inventory,
                            keep_level.unwrap_or(keep_inventory),
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_player_inventory_slot",
                lua.create_function(
                    |_, (uuid_str, slot, item_id, count): (String, i32, i32, Option<i32>)| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            let item = (item_id > 0).then(|| {
                                quill_api::item::ItemStack::new(item_id, count.unwrap_or(1).max(1))
                            });
                            crate::virtual_queue::set_player_inventory_slot(uuid, slot, item);
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "get_player_inventory",
                lua.create_function(|lua, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    let Some(inventory) = crate::manager::get_player_inventory(uuid) else {
                        return Ok(mlua::Value::Nil);
                    };
                    let list = lua.create_table()?;
                    for (i, slot) in inventory.iter().enumerate() {
                        if let Some(item) = slot {
                            let t = lua.create_table()?;
                            t.set("slot", i)?;
                            t.set("item_id", item.item_id)?;
                            t.set("count", item.count)?;
                            t.set("custom_name", item.custom_name.clone())?;
                            t.set("custom_model_data", item.custom_model_data)?;
                            list.set(i, t)?;
                        }
                    }
                    Ok(mlua::Value::Table(list))
                })?,
            )?;

            quill_table.set(
                "damage_entity",
                lua.create_function(|_, (entity_id, amount): (i32, f32)| {
                    crate::virtual_queue::damage_entity(entity_id, amount);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "add_potion_effect",
                lua.create_function(
                    |_, (uuid_str, effect, duration, amplifier): (String, String, i32, i32)| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            crate::virtual_queue::add_potion_effect(
                                uuid, &effect, duration, amplifier,
                            );
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "clear_potion_effects",
                lua.create_function(|_, uuid_str: String| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::clear_potion_effects(uuid);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "give_experience",
                lua.create_function(|_, (uuid_str, amount): (String, i32)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::give_experience(uuid, amount);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_food_level",
                lua.create_function(|_, (uuid_str, food_level): (String, i32)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::set_food_level(uuid, food_level);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "broadcast",
                lua.create_function(|_, message: String| {
                    crate::virtual_queue::broadcast_message(&message);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "run_command",
                lua.create_function(|_, command: String| {
                    crate::virtual_queue::run_console_command(&command);
                    Ok(())
                })?,
            )?;

            let sched_name = name_str.clone();
            quill_table.set(
                "schedule_later",
                lua.create_function(move |_, (callback, delay_ticks): (String, u64)| {
                    Ok(crate::manager::schedule_later(
                        &sched_name,
                        &callback,
                        delay_ticks,
                    ))
                })?,
            )?;

            let sched_name = name_str.clone();
            quill_table.set(
                "schedule_timer",
                lua.create_function(
                    move |_, (callback, delay_ticks, period_ticks): (String, u64, u64)| {
                        Ok(crate::manager::schedule_timer(
                            &sched_name,
                            &callback,
                            delay_ticks,
                            period_ticks,
                        ))
                    },
                )?,
            )?;

            quill_table.set(
                "cancel_task",
                lua.create_function(|_, task_id: u64| Ok(crate::manager::cancel_task(task_id)))?,
            )?;

            quill_table.set(
                "spawn_item_display",
                lua.create_function(
                    |_,
                     (entity_id, item_id, custom_model_data, x, y, z): (
                        i32,
                        i32,
                        i32,
                        f64,
                        f64,
                        f64,
                    )| {
                        let mut item = quill_api::item::ItemStack::new(item_id, 1);
                        if custom_model_data > 0 {
                            item.custom_model_data = Some(custom_model_data);
                        }
                        let uuid = (0x0000_1338_0000_0000_u128) | (entity_id as u32 as u128);
                        crate::virtual_queue::spawn_item_display(
                            None,
                            entity_id,
                            uuid,
                            x,
                            y,
                            z,
                            item,
                            [0.0, 0.0, 0.0],
                            [1.0, 1.0, 1.0],
                            [0.0, 0.0, 0.0, 1.0],
                            0,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "update_display_transform",
                lua.create_function(
                    |_,
                     (entity_id, tx, ty, tz, sx, sy, sz, qx, qy, qz, qw, interp_ticks): (
                        i32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        f32,
                        i32,
                    )| {
                        crate::virtual_queue::update_display_transform(
                            None,
                            entity_id,
                            [tx, ty, tz],
                            [sx, sy, sz],
                            [qx, qy, qz, qw],
                            interp_ticks,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_entity_equipment",
                lua.create_function(
                    |_, (entity_id, slot, item_id, custom_model_data): (i32, u8, i32, i32)| {
                        let item = if item_id > 0 {
                            let mut st = quill_api::item::ItemStack::new(item_id, 1);
                            if custom_model_data > 0 {
                                st.custom_model_data = Some(custom_model_data);
                            }
                            Some(st)
                        } else {
                            None
                        };
                        crate::virtual_queue::set_entity_equipment(None, entity_id, slot, item);
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_entity_invisible",
                lua.create_function(|_, (entity_id, invisible): (i32, bool)| {
                    crate::virtual_queue::set_entity_invisible(None, entity_id, invisible);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "get_block",
                lua.create_function(|_, (x, y, z): (i32, i32, i32)| {
                    Ok(crate::manager::get_block(x, y, z))
                })?,
            )?;

            quill_table.set(
                "get_held_item",
                lua.create_function(|_, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::get_player_held_item(uuid))
                })?,
            )?;

            quill_table.set(
                "register_shapeless_recipe",
                lua.create_function(
                    |_,
                     (id, result_id, count, cmd, name, ingredients): (
                        String,
                        i32,
                        i32,
                        i32,
                        Option<String>,
                        Vec<u32>,
                    )| {
                        crate::manager::register_shapeless_recipe(
                            &id,
                            result_id,
                            count,
                            (cmd > 0).then_some(cmd),
                            name.as_deref(),
                            ingredients,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "register_shaped_recipe",
                lua.create_function(
                    |_,
                     (id, result_id, count, cmd, name, pattern, key): (
                        String,
                        i32,
                        i32,
                        i32,
                        Option<String>,
                        Vec<String>,
                        std::collections::HashMap<String, u32>,
                    )| {
                        let key_pairs = key
                            .into_iter()
                            .filter_map(|(k, v)| k.chars().next().map(|ch| (ch, v)))
                            .collect();
                        crate::manager::register_shaped_recipe(
                            &id,
                            result_id,
                            count,
                            (cmd > 0).then_some(cmd),
                            name.as_deref(),
                            pattern,
                            key_pairs,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "fill_cuboid",
                lua.create_function(
                    |_,
                     (min_x, min_y, min_z, max_x, max_y, max_z, state_id): (
                        i32,
                        i32,
                        i32,
                        i32,
                        i32,
                        i32,
                        u32,
                    )| {
                        crate::virtual_queue::fill_cuboid(
                            [min_x, min_y, min_z],
                            [max_x, max_y, max_z],
                            state_id,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
            "set_sign_lines",
            lua.create_function(
                |_, (x, y, z, l0, l1, l2, l3): (i32, i32, i32, String, String, String, String)| {
                    crate::virtual_queue::set_sign_lines([x, y, z], [l0, l1, l2, l3]);
                    Ok(())
                },
            )?,
        )?;

            quill_table.set(
                "chunk_set_block",
                lua.create_function(|_, (x, y, z, state_id): (i32, i32, i32, u32)| {
                    crate::manager::chunk_gen_set_block(x, y, z, state_id);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "pack_add_file",
                lua.create_function(|_, (path, data): (String, mlua::String)| {
                    crate::pack_server::pack_add_file(&path, &data.as_bytes());
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "pack_serve",
                lua.create_function(|_, ()| Ok(crate::pack_server::pack_build_and_serve()))?,
            )?;

            quill_table.set(
                "get_block_container_size",
                lua.create_function(|_, (x, y, z): (i32, i32, i32)| {
                    Ok(crate::manager::get_block_container_size(x, y, z))
                })?,
            )?;

            quill_table.set(
                "get_block_container_slot",
                lua.create_function(|_, (x, y, z, slot): (i32, i32, i32, usize)| {
                    Ok(crate::manager::get_block_container_slot(x, y, z, slot))
                })?,
            )?;

            quill_table.set(
                "set_block_container_slot",
                lua.create_function(
                    |_, (x, y, z, slot, item_id, count): (i32, i32, i32, usize, i32, i32)| {
                        let item = (item_id > 0 && count > 0)
                            .then(|| quill_api::item::ItemStack::new(item_id, count));
                        crate::virtual_queue::set_block_container_slot([x, y, z], slot, item);
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
            "register_world",
            lua.create_function(
                |_, (name, dim_type, seed, generator): (String, String, u64, Option<String>)| {
                    crate::manager::register_world(&name, &dim_type, seed, generator.as_deref());
                    Ok(())
                },
            )?,
        )?;

            quill_table.set(
                "register_custom_item",
                lua.create_function(
                    |_,
                     (name, base_item, custom_model_data, custom_name): (
                        String,
                        String,
                        Option<i32>,
                        Option<String>,
                    )| {
                        crate::manager::register_custom_item(
                            &name,
                            &base_item,
                            custom_name.as_deref(),
                            custom_model_data,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_packet_data",
                lua.create_function(|_, data: mlua::String| {
                    crate::manager::set_packet_data_override(data.as_bytes().to_vec());
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "get_player_position",
                lua.create_function(|lua, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    match crate::manager::get_player_position(uuid) {
                        Some((x, y, z, yaw, pitch)) => {
                            let t = lua.create_table()?;
                            t.set("x", x)?;
                            t.set("y", y)?;
                            t.set("z", z)?;
                            t.set("yaw", yaw)?;
                            t.set("pitch", pitch)?;
                            Ok(mlua::Value::Table(t))
                        }
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "get_player_health",
                lua.create_function(|lua, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    match crate::manager::get_player_health(uuid) {
                        Some((health, food)) => {
                            let t = lua.create_table()?;
                            t.set("health", health)?;
                            t.set("food", food)?;
                            Ok(mlua::Value::Table(t))
                        }
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "get_offline_player_data",
                lua.create_function(|lua, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    match crate::manager::load_offline_player_data(uuid) {
                        Some(value) => json_to_lua(lua, &value),
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "write_offline_player_data",
                lua.create_function(|_, (uuid_str, snbt): (String, String)| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::write_offline_player_data(uuid, &snbt))
                })?,
            )?;

            quill_table.set(
                "find_known_uuid_by_name",
                lua.create_function(|_, name: String| {
                    Ok(crate::manager::find_known_uuid_by_name(&name).map(|u| u.to_string()))
                })?,
            )?;

            quill_table.set(
                "get_known_names",
                lua.create_function(|_, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::get_known_names(uuid))
                })?,
            )?;

            quill_table.set(
                "get_known_ips",
                lua.create_function(|_, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::get_known_ips(uuid))
                })?,
            )?;

            quill_table.set(
                "get_known_uuids_by_ip",
                lua.create_function(|_, ip: String| {
                    Ok(crate::manager::get_known_uuids_by_ip(&ip)
                        .into_iter()
                        .map(|u| u.to_string())
                        .collect::<Vec<_>>())
                })?,
            )?;

            quill_table.set(
                "get_known_uuids_by_name",
                lua.create_function(|_, name: String| {
                    Ok(crate::manager::get_known_uuids_by_name(&name)
                        .into_iter()
                        .map(|u| u.to_string())
                        .collect::<Vec<_>>())
                })?,
            )?;

            quill_table.set(
                "read_server_file",
                lua.create_function(|lua, path: String| {
                    match crate::manager::read_server_file(&path) {
                        Some(bytes) => Ok(mlua::Value::String(lua.create_string(&bytes)?)),
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "write_server_file",
                lua.create_function(|_, (path, data): (String, mlua::String)| {
                    Ok(crate::manager::write_server_file(&path, &data.as_bytes()))
                })?,
            )?;

            quill_table.set(
                "sqlite_query",
                lua.create_function(
                    |lua, (db, sql): (String, String)| -> mlua::Result<(bool, mlua::Value)> {
                        match crate::manager::sqlite_query(&db, &sql) {
                            Ok(value) => Ok((true, json_to_lua(lua, &value)?)),
                            Err(error) => {
                                Ok((false, mlua::Value::String(lua.create_string(&error)?)))
                            }
                        }
                    },
                )?,
            )?;

            quill_table.set(
                "tcp_connect",
                lua.create_function(|_, (host, port, timeout_ms): (String, i32, Option<u64>)| {
                    Ok(
                        crate::net::tcp_connect(&host, port as u16, timeout_ms.unwrap_or(5000))
                            .map(|id| id.to_string()),
                    )
                })?,
            )?;

            quill_table.set(
                "tcp_send",
                lua.create_function(|_, (id, data): (u64, mlua::String)| {
                    Ok(crate::net::tcp_send(id, &data.as_bytes()).map(|n| n as i32))
                })?,
            )?;

            quill_table.set(
                "tcp_recv",
                lua.create_function(
                    |lua, (id, max_len, timeout_ms): (u64, Option<usize>, Option<u64>)| {
                        match crate::net::tcp_recv(
                            id,
                            max_len.unwrap_or(4096),
                            timeout_ms.unwrap_or(5000),
                        ) {
                            Ok(bytes) => {
                                Ok((true, mlua::Value::String(lua.create_string(&bytes)?)))
                            }
                            Err(e) => Ok((false, mlua::Value::String(lua.create_string(&e)?))),
                        }
                    },
                )?,
            )?;

            quill_table.set(
                "tcp_close",
                lua.create_function(|_, id: u64| Ok(crate::net::tcp_close(id)))?,
            )?;

            quill_table.set(
                "tcp_listen",
                lua.create_function(|_, (host, port): (String, i32)| {
                    Ok(crate::net::tcp_listen(&host, port as u16).map(|id| id.to_string()))
                })?,
            )?;

            quill_table.set(
                "tcp_accept",
                lua.create_function(|_, (id, timeout_ms): (u64, Option<u64>)| {
                    Ok(crate::net::tcp_accept(id, timeout_ms.unwrap_or(5000))
                        .map(|id| id.to_string()))
                })?,
            )?;

            quill_table.set(
                "remove_entity",
                lua.create_function(|_, entity_id: i32| {
                    crate::virtual_queue::remove_entity(entity_id);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_block_entity_nbt",
                lua.create_function(|_, (x, y, z, nbt): (i32, i32, i32, String)| {
                    crate::virtual_queue::set_block_entity_nbt([x, y, z], &nbt);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "call",
                lua.create_function(
                    |lua,
                     (op, args): (String, Option<mlua::Value>)|
                     -> mlua::Result<(bool, mlua::Value)> {
                        let json_args = args
                            .as_ref()
                            .map(lua_to_json)
                            .unwrap_or(serde_json::Value::Null);
                        match crate::manager::api_call(&op, &json_args) {
                            Ok(value) => Ok((true, json_to_lua(lua, &value)?)),
                            Err(error) => {
                                Ok((false, mlua::Value::String(lua.create_string(&error)?)))
                            }
                        }
                    },
                )?,
            )?;

            let action_plugin_name = name_str.clone();
            quill_table.set(
                "action",
                lua.create_function(
                    move |lua, value: mlua::Value| -> mlua::Result<(bool, mlua::Value)> {
                        let json = lua_to_json(&value);
                        match serde_json::from_value::<quill_api::virtual_world::VirtualAction>(
                            json,
                        ) {
                            Ok(action) => {
                                crate::virtual_queue::push_action_from(&action_plugin_name, action);
                                Ok((true, mlua::Value::Nil))
                            }
                            Err(e) => Ok((
                                false,
                                mlua::Value::String(
                                    lua.create_string(format!("invalid action: {e}"))?,
                                ),
                            )),
                        }
                    },
                )?,
            )?;

            quill_table.set(
                "list_ops",
                lua.create_function(|lua, ()| {
                    let table = lua.create_table()?;
                    let ops = lua.create_table()?;
                    for (i, op) in crate::manager::api_op_names().iter().enumerate() {
                        ops.set(i + 1, *op)?;
                    }
                    table.set("ops", ops)?;
                    let actions = lua.create_table()?;
                    for (i, action) in quill_api::virtual_world::ACTION_NAMES.iter().enumerate() {
                        actions.set(i + 1, *action)?;
                    }
                    table.set("actions", actions)?;
                    Ok(table)
                })?,
            )?;

            quill_table.set(
                "get_entities",
                lua.create_function(|lua, ()| {
                    let list = lua.create_table()?;
                    for (i, entity) in crate::manager::list_entity_snapshots().iter().enumerate() {
                        let t = lua.create_table()?;
                        t.set("id", entity.id)?;
                        t.set("kind", entity.kind.as_str())?;
                        t.set("x", entity.x)?;
                        t.set("y", entity.y)?;
                        t.set("z", entity.z)?;
                        t.set("health", entity.health)?;
                        list.set(i + 1, t)?;
                    }
                    Ok(list)
                })?,
            )?;

            quill_table.set(
                "get_entity",
                lua.create_function(|lua, id: i32| {
                    match crate::manager::get_entity_snapshot(id) {
                        Some(entity) => {
                            let t = lua.create_table()?;
                            t.set("id", entity.id)?;
                            t.set("kind", entity.kind.as_str())?;
                            t.set("x", entity.x)?;
                            t.set("y", entity.y)?;
                            t.set("z", entity.z)?;
                            t.set("health", entity.health)?;
                            Ok(mlua::Value::Table(t))
                        }
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "register_custom_block",
                lua.create_function(|_, (name, state_id): (String, u32)| {
                    crate::manager::register_custom_block(&name, state_id);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "register_custom_entity",
                lua.create_function(|_, (name, base_entity): (String, String)| {
                    crate::manager::register_custom_entity(&name, &base_entity);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "pdc_set",
                lua.create_function(|_, (scope, key, value): (String, String, mlua::Value)| {
                    crate::manager::pdc_set(&scope, &key, lua_to_json(&value));
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "pdc_get",
                lua.create_function(|lua, (scope, key): (String, String)| {
                    match crate::manager::pdc_get(&scope, &key) {
                        Some(value) => json_to_lua(lua, &value),
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "pdc_delete",
                lua.create_function(|_, (scope, key): (String, String)| {
                    Ok(crate::manager::pdc_delete(&scope, &key))
                })?,
            )?;

            quill_table.set(
                "pdc_keys",
                lua.create_function(|_, scope: String| Ok(crate::manager::pdc_keys(&scope)))?,
            )?;

            quill_table.set(
                "create_custom_inventory",
                lua.create_function(|_, (id, size, title): (i32, usize, String)| {
                    crate::manager::create_custom_inventory(id, size, &title);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "remove_custom_inventory",
                lua.create_function(|_, id: i32| Ok(crate::manager::remove_custom_inventory(id)))?,
            )?;

            quill_table.set(
                "set_custom_inventory_interactive",
                lua.create_function(|_, (id, interactive): (i32, bool)| {
                    crate::manager::set_custom_inventory_interactive(id, interactive);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_custom_inventory_slot",
                lua.create_function(
                    |_,
                     (id, slot, item_id, count, custom_name, custom_model_data): (
                        i32,
                        usize,
                        i32,
                        i32,
                        Option<String>,
                        Option<i32>,
                    )| {
                        let item = (item_id > 0 && count > 0).then(|| {
                            let mut stack = quill_api::item::ItemStack::new(item_id, count);
                            stack.custom_name = custom_name;
                            stack.custom_model_data = custom_model_data;
                            stack
                        });
                        crate::manager::set_custom_inventory_slot(id, slot, item);
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "get_custom_inventory_slot",
                lua.create_function(|lua, (id, slot): (i32, usize)| {
                    match crate::manager::get_custom_inventory_slot(id, slot) {
                        Some(item) => {
                            let t = lua.create_table()?;
                            t.set("item_id", item.item_id)?;
                            t.set("count", item.count)?;
                            t.set("custom_name", item.custom_name.clone())?;
                            t.set("custom_model_data", item.custom_model_data)?;
                            Ok(mlua::Value::Table(t))
                        }
                        None => Ok(mlua::Value::Nil),
                    }
                })?,
            )?;

            quill_table.set(
                "open_custom_inventory",
                lua.create_function(|_, (uuid_str, id, menu_type): (String, i32, Option<i32>)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::manager::open_custom_inventory(uuid, id, menu_type.unwrap_or(0));
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "economy_balance",
                lua.create_function(|_, uuid_str: String| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::economy_balance(uuid))
                })?,
            )?;

            quill_table.set(
                "economy_set_balance",
                lua.create_function(|_, (uuid_str, amount): (String, f64)| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    crate::manager::economy_set_balance(uuid, amount);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "economy_deposit",
                lua.create_function(|_, (uuid_str, amount): (String, f64)| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::economy_deposit(uuid, amount))
                })?,
            )?;

            quill_table.set(
                "economy_withdraw",
                lua.create_function(|_, (uuid_str, amount): (String, f64)| {
                    let uuid = uuid_str.parse::<u128>().unwrap_or(0);
                    Ok(crate::manager::economy_withdraw(uuid, amount))
                })?,
            )?;

            let async_name = name_str.clone();
            quill_table.set(
                "schedule_async_later",
                lua.create_function(move |_, (callback, delay_ms): (String, u64)| {
                    crate::manager::schedule_async_later(&async_name, &callback, delay_ms);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_custom_block",
                lua.create_function(|_, (x, y, z, name): (i32, i32, i32, String)| {
                    crate::virtual_queue::set_custom_block(x, y, z, &name);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_custom_block_hardness",
                lua.create_function(|_, (name, hardness): (String, f32)| {
                    crate::manager::set_custom_block_hardness(&name, hardness);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_custom_block_drops",
                lua.create_function(
                    |_, (name, item_name, count): (String, String, Option<u32>)| {
                        crate::manager::set_custom_block_drops(
                            &name,
                            &item_name,
                            count.unwrap_or(1),
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_custom_entity_health",
                lua.create_function(|_, (name, health): (String, f32)| {
                    crate::manager::set_custom_entity_health(&name, health);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "list_worlds",
                lua.create_function(|_, ()| Ok(crate::manager::list_worlds()))?,
            )?;

            quill_table.set(
                "teleport_player_world",
                lua.create_function(
                    |_,
                     (uuid_str, world, x, y, z, yaw, pitch): (
                        String,
                        String,
                        f64,
                        f64,
                        f64,
                        Option<f32>,
                        Option<f32>,
                    )| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            crate::virtual_queue::teleport_player_world(
                                uuid,
                                &world,
                                x,
                                y,
                                z,
                                yaw.unwrap_or(0.0),
                                pitch.unwrap_or(0.0),
                            );
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "spawn_virtual_player",
                lua.create_function(
                    |_,
                     (target_uuid, entity_id, npc_uuid, name, x, y, z, yaw, pitch): (
                        Option<String>,
                        i32,
                        String,
                        String,
                        f64,
                        f64,
                        f64,
                        Option<f32>,
                        Option<f32>,
                    )| {
                        let target = target_uuid.and_then(|s| s.parse::<u128>().ok());
                        let uuid = npc_uuid.parse::<u128>().unwrap_or(entity_id as u128);
                        crate::virtual_queue::spawn_virtual_player(
                            target,
                            entity_id,
                            uuid,
                            &name,
                            x,
                            y,
                            z,
                            yaw.unwrap_or(0.0),
                            pitch.unwrap_or(0.0),
                        );
                        Ok(())
                    },
                )?,
            )?;

            let save_plugin = name_str.clone();
            quill_table.set(
                "save_file",
                lua.create_function(move |_, (filename, data): (String, mlua::String)| {
                    Ok(crate::manager::save_plugin_file(
                        &save_plugin,
                        &filename,
                        &data.as_bytes(),
                    ))
                })?,
            )?;

            let load_plugin = name_str.clone();
            quill_table.set(
                "load_file",
                lua.create_function(move |lua, filename: String| -> mlua::Result<mlua::Value> {
                    if let Some(bytes) = crate::manager::load_plugin_file(&load_plugin, &filename) {
                        return Ok(mlua::Value::String(lua.create_string(&bytes)?));
                    }
                    Ok(mlua::Value::Nil)
                })?,
            )?;

            quill_table.set(
                "save_schematic",
                lua.create_function(
                    |_,
                     (name, min_x, min_y, min_z, max_x, max_y, max_z): (
                        String,
                        i32,
                        i32,
                        i32,
                        i32,
                        i32,
                        i32,
                    )| {
                        crate::virtual_queue::save_schematic(
                            &name,
                            [min_x, min_y, min_z],
                            [max_x, max_y, max_z],
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "load_schematic",
                lua.create_function(|_, (name, path): (String, String)| {
                    Ok(crate::manager::load_schematic(&name, &path))
                })?,
            )?;

            quill_table.set(
                "paste_schematic",
                lua.create_function(
                    |_, (name, x, y, z, ignore_air): (String, i32, i32, i32, Option<bool>)| {
                        Ok(crate::manager::paste_schematic(
                            &name,
                            x,
                            y,
                            z,
                            ignore_air.unwrap_or(true),
                        ))
                    },
                )?,
            )?;

            let prio_name = name_str.clone();
            quill_table.set(
                "set_event_priority",
                lua.create_function(move |_, (event_name, prio): (String, String)| {
                    if let Some(p) = quill_api::event::EventPriority::parse(&prio) {
                        crate::manager::set_plugin_event_priority(&prio_name, &event_name, p);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_gamemode",
                lua.create_function(|_, (uuid_str, mode): (String, i32)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::set_player_gamemode(uuid, mode);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_flying",
                lua.create_function(|_, (uuid_str, flying): (String, bool)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::set_player_flying(uuid, flying);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "send_resource_pack",
                lua.create_function(
                    |_,
                     (uuid_str, url, hash, required, prompt): (
                        String,
                        String,
                        String,
                        Option<bool>,
                        Option<String>,
                    )| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            crate::virtual_queue::send_resource_pack(
                                uuid,
                                &url,
                                &hash,
                                required.unwrap_or(false),
                                prompt.as_deref(),
                            );
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "open_inventory",
                lua.create_function(
                    |_, (uuid_str, container_id, menu_type, title): (String, i32, i32, String)| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            crate::virtual_queue::open_inventory(
                                uuid,
                                container_id,
                                menu_type,
                                &title,
                            );
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_container_slot",
                lua.create_function(
                    |_,
                     (uuid_str, container_id, slot, item_id, count): (
                        String,
                        i32,
                        i16,
                        i32,
                        i32,
                    )| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            let item = (item_id > 0 && count > 0)
                                .then(|| quill_api::item::ItemStack::new(item_id, count));
                            crate::virtual_queue::set_container_slot(
                                uuid,
                                container_id,
                                slot,
                                item,
                            );
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "give_item",
                lua.create_function(
                    |_,
                     (uuid_str, item_id, count, custom_name, custom_model_data): (
                        String,
                        i32,
                        i32,
                        Option<String>,
                        Option<i32>,
                    )| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            let mut item = quill_api::item::ItemStack::new(item_id, count);
                            item.custom_name = custom_name;
                            item.custom_model_data = custom_model_data;
                            crate::virtual_queue::give_item(uuid, item);
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "give_item_named",
                lua.create_function(|_, (uuid_str, item_name, count): (String, String, i32)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::give_item_named(uuid, &item_name, count);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "give_item_with_data",
                lua.create_function(
                    |_,
                     (uuid_str, item_id, count, custom_name, custom_model_data, data): (
                        String,
                        i32,
                        i32,
                        Option<String>,
                        Option<i32>,
                        Option<mlua::Value>,
                    )| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            let mut item = quill_api::item::ItemStack::new(item_id, count);
                            item.custom_name = custom_name;
                            item.custom_model_data = custom_model_data;
                            item.custom_data = data.as_ref().map(lua_to_json);
                            crate::virtual_queue::give_item(uuid, item);
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "show_boss_bar",
                lua.create_function(
                    |_,
                     (target, bar_id, title, progress, color, overlay): (
                        Option<String>,
                        String,
                        String,
                        f32,
                        i32,
                        i32,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        let bar_id = bar_id.parse::<u128>().unwrap_or(0);
                        crate::virtual_queue::show_boss_bar(
                            target, bar_id, &title, progress, color, overlay,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "update_boss_bar",
                lua.create_function(
                    |_, (target, bar_id, progress): (Option<String>, String, f32)| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        let bar_id = bar_id.parse::<u128>().unwrap_or(0);
                        crate::virtual_queue::update_boss_bar(target, bar_id, progress);
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "remove_boss_bar",
                lua.create_function(|_, (target, bar_id): (Option<String>, String)| {
                    let target = target.and_then(|s| s.parse::<u128>().ok());
                    let bar_id = bar_id.parse::<u128>().unwrap_or(0);
                    crate::virtual_queue::remove_boss_bar(target, bar_id);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_scoreboard_objective",
                lua.create_function(
                    |_, (target, name, title, slot): (Option<String>, String, String, i32)| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::set_scoreboard_objective(target, &name, &title, slot);
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
            "set_scoreboard_score",
            lua.create_function(
                |_, (target, objective, owner, score): (Option<String>, String, String, i32)| {
                    let target = target.and_then(|s| s.parse::<u128>().ok());
                    crate::virtual_queue::set_scoreboard_score(target, &objective, &owner, score);
                    Ok(())
                },
            )?,
        )?;

            quill_table.set(
                "reset_scoreboard_score",
                lua.create_function(
                    |_, (target, objective, owner): (Option<String>, Option<String>, String)| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::reset_scoreboard_score(
                            target,
                            objective.as_deref(),
                            &owner,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_scoreboard_team",
                lua.create_function(
                    |_,
                     (target, name, prefix, suffix, color, players): (
                        Option<String>,
                        String,
                        Option<String>,
                        Option<String>,
                        Option<i32>,
                        Vec<String>,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::set_scoreboard_team(
                            target,
                            &name,
                            prefix.as_deref(),
                            suffix.as_deref(),
                            color,
                            players,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "draw_map",
                lua.create_function(
                    |_,
                     (target, map_id, start_x, start_y, width, height, colors): (
                        Option<String>,
                        i32,
                        u8,
                        u8,
                        u8,
                        u8,
                        mlua::String,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::draw_map(
                            target,
                            map_id,
                            start_x,
                            start_y,
                            width,
                            height,
                            colors.as_bytes().to_vec(),
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "send_toast",
                lua.create_function(
                    |_,
                     (target, title, description, icon_item_id, frame): (
                        Option<String>,
                        String,
                        String,
                        u32,
                        i32,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::send_toast(
                            target,
                            &title,
                            &description,
                            icon_item_id,
                            frame,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "play_sound",
                lua.create_function(
                    |_,
                     (target, sound, category, x, y, z, volume, pitch): (
                        Option<String>,
                        String,
                        i32,
                        f64,
                        f64,
                        f64,
                        f32,
                        f32,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::play_sound(
                            target, &sound, category, x, y, z, volume, pitch,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "spawn_particle",
                lua.create_function(
                    |_,
                     (target, particle_id, x, y, z, ox, oy, oz, count, speed): (
                        Option<String>,
                        i32,
                        f64,
                        f64,
                        f64,
                        f32,
                        f32,
                        f32,
                        i32,
                        f32,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::spawn_particle(
                            target,
                            particle_id,
                            x,
                            y,
                            z,
                            ox,
                            oy,
                            oz,
                            count,
                            speed,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "create_explosion",
                lua.create_function(|_, (x, y, z, power, fire): (f64, f64, f64, f32, bool)| {
                    crate::virtual_queue::create_explosion(x, y, z, power, fire);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_weather",
                lua.create_function(|_, (raining, thundering): (bool, Option<bool>)| {
                    crate::virtual_queue::set_weather(raining, thundering.unwrap_or(false));
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_time",
                lua.create_function(|_, time: i64| {
                    crate::virtual_queue::set_time(time);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "kick_player",
                lua.create_function(|_, (uuid_str, reason): (String, String)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::kick_player(uuid, &reason);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "set_player_health",
                lua.create_function(
                    |_, (uuid_str, health, food, saturation): (String, f32, i32, f32)| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            crate::virtual_queue::set_player_health(uuid, health, food, saturation);
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "set_player_velocity",
                lua.create_function(|_, (uuid_str, vx, vy, vz): (String, f64, f64, f64)| {
                    if let Ok(uuid) = uuid_str.parse::<u128>() {
                        crate::virtual_queue::set_player_velocity(uuid, vx, vy, vz);
                    }
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "send_plugin_message",
                lua.create_function(
                    |_, (uuid_str, channel, data): (String, String, mlua::String)| {
                        if let Ok(uuid) = uuid_str.parse::<u128>() {
                            crate::virtual_queue::push_action(
                                quill_api::virtual_world::VirtualAction::SendPluginMessage {
                                    player_uuid: uuid,
                                    channel,
                                    data: data.as_bytes().to_vec(),
                                },
                            );
                        }
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "spawn_text_display",
                lua.create_function(
                    |_,
                     (
                        target,
                        entity_id,
                        uuid,
                        x,
                        y,
                        z,
                        translation_y,
                        billboard,
                        text,
                        opacity,
                        see_through,
                        shadow,
                        background,
                    ): (
                        Option<String>,
                        i32,
                        String,
                        f64,
                        f64,
                        f64,
                        f32,
                        u8,
                        String,
                        i8,
                        bool,
                        bool,
                        i32,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        let uuid = uuid.parse::<u128>().unwrap_or(entity_id as u128);
                        crate::virtual_queue::spawn_text_display(
                            target,
                            entity_id,
                            uuid,
                            x,
                            y,
                            z,
                            translation_y,
                            billboard,
                            &text,
                            opacity,
                            see_through,
                            shadow,
                            background,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "update_text_display",
                lua.create_function(
                    |_,
                     (
                        target,
                        entity_id,
                        translation_y,
                        text,
                        opacity,
                        see_through,
                        shadow,
                        background,
                    ): (
                        Option<String>,
                        i32,
                        Option<f32>,
                        Option<String>,
                        Option<i8>,
                        Option<bool>,
                        Option<bool>,
                        Option<i32>,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::update_text_display(
                            target,
                            entity_id,
                            translation_y,
                            text.as_deref(),
                            opacity,
                            see_through,
                            shadow,
                            background,
                        );
                        Ok(())
                    },
                )?,
            )?;

            quill_table.set(
                "destroy_virtual_entity",
                lua.create_function(|_, (target, entity_ids): (Option<String>, Vec<i32>)| {
                    let target = target.and_then(|s| s.parse::<u128>().ok());
                    crate::virtual_queue::destroy_virtual_entity(target, entity_ids);
                    Ok(())
                })?,
            )?;

            quill_table.set(
                "teleport_virtual_entity",
                lua.create_function(
                    |_,
                     (target, entity_id, x, y, z, yaw, pitch): (
                        Option<String>,
                        i32,
                        f64,
                        f64,
                        f64,
                        f32,
                        f32,
                    )| {
                        let target = target.and_then(|s| s.parse::<u128>().ok());
                        crate::virtual_queue::teleport_virtual_entity(
                            target, entity_id, x, y, z, yaw, pitch,
                        );
                        Ok(())
                    },
                )?,
            )?;

            let db_plugin = name_str.clone();
            quill_table.set(
                "db_upsert",
                lua.create_function(move |_, (table, key, value): (String, String, String)| {
                    crate::database::db_upsert(&db_plugin, &table, &key, &value);
                    Ok(())
                })?,
            )?;

            let db_plugin = name_str.clone();
            quill_table.set(
                "db_get",
                lua.create_function(move |_, (table, key): (String, String)| {
                    Ok(crate::database::db_get(&db_plugin, &table, &key))
                })?,
            )?;

            let db_plugin = name_str.clone();
            quill_table.set(
                "db_delete",
                lua.create_function(move |_, (table, key): (String, String)| {
                    Ok(crate::database::db_delete(&db_plugin, &table, &key))
                })?,
            )?;

            let db_plugin = name_str.clone();
            quill_table.set(
                "db_select_all",
                lua.create_function(move |lua, table: String| {
                    let rows = crate::database::db_select_all(&db_plugin, &table);
                    let t = lua.create_table()?;
                    for (k, v) in rows {
                        t.set(k, v)?;
                    }
                    Ok(t)
                })?,
            )?;

            let db_plugin = name_str.clone();
            quill_table.set(
                "db_execute_sql",
                lua.create_function(move |_, sql: String| {
                    Ok(crate::database::db_execute_sql(&db_plugin, &sql))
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

    fn event_priority(&self, event_name: &str) -> quill_api::event::EventPriority {
        crate::manager::get_plugin_event_priority(&self.name, event_name)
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
            if let Ok(cancelled) = func.call::<bool>((
                uuid_str,
                event.pos.x,
                event.pos.y,
                event.pos.z,
                event.block_state_id,
            )) && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_block_place(&mut self, event: &mut BlockPlaceEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_place") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) =
                func.call::<bool>((uuid_str, event.pos.x, event.pos.y, event.pos.z))
                && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_chat(&mut self, event: &mut PlayerChatEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_chat") {
            let uuid_str = event.player.uuid.to_string();
            let msg = event
                .formatted
                .as_deref()
                .unwrap_or(&event.message)
                .to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.player.name.clone(), msg))
                && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_command(&mut self, event: &mut PlayerCommandPreprocessEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_command") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.command.clone()))
                && cancelled
            {
                event.cancelled = true;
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
        if let Ok(func) = lua.globals().get::<Function>("on_player_interact")
            && let Ok(ev_tbl) = lua.create_table()
        {
            let _ = ev_tbl.set("player_uuid", event.player.uuid.to_string());
            let _ = ev_tbl.set("player_name", event.player.name.clone());
            let _ = ev_tbl.set("action", event.action.as_str());
            let _ = ev_tbl.set(
                "hand",
                if event.hand == 1 {
                    "OFF_HAND"
                } else {
                    "MAIN_HAND"
                },
            );
            let _ = ev_tbl.set("item", event.item.clone());
            if let Some(target_block) = &event.target_block
                && let Ok(b_tbl) = lua.create_table()
            {
                let _ = b_tbl.set("x", target_block.x);
                let _ = b_tbl.set("y", target_block.y);
                let _ = b_tbl.set("z", target_block.z);
                let _ = ev_tbl.set("block", b_tbl);
            }
            if let Some(id) = event.target_entity_id {
                let _ = ev_tbl.set("entity_id", id);
            }
            if let Ok(cancelled) = func.call::<bool>(ev_tbl)
                && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_bucket_empty(&mut self, event: &mut quill_api::event::PlayerBucketEmptyEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_bucket_empty") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) =
                func.call::<bool>((uuid_str, event.pos.x, event.pos.y, event.pos.z))
                && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_bucket_fill(&mut self, event: &mut quill_api::event::PlayerBucketFillEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_bucket_fill") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) =
                func.call::<bool>((uuid_str, event.pos.x, event.pos.y, event.pos.z))
                && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_shear_entity(&mut self, event: &mut quill_api::event::PlayerShearEntityEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_shear_entity") {
            let uuid_str = event.player.uuid.to_string();
            if let Ok(cancelled) = func.call::<bool>((uuid_str, event.entity_id, event.off_hand))
                && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_player_death(&mut self, event: &quill_api::event::PlayerDeathEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_death") {
            let _ = func.call::<()>((event.player.uuid.to_string(), event.player.name.clone()));
        }
    }

    fn on_player_respawn(&mut self, event: &mut quill_api::event::PlayerRespawnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_respawn") {
            let _ = func.call::<()>((event.player.uuid.to_string(), event.player.name.clone()));
        }
    }

    fn on_player_teleport(&mut self, event: &mut quill_api::event::PlayerTeleportEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_teleport")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.player.name.clone(),
                event.to.x,
                event.to.y,
                event.to.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_damage(&mut self, event: &mut quill_api::event::EntityDamageEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_damage")
            && let Ok(cancelled) = func.call::<bool>((event.target_entity_id, event.damage))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_server_shutdown(&mut self, _event: &quill_api::event::ServerShutdownEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_server_shutdown") {
            let _ = func.call::<()>(());
        }
    }

    fn on_world_save(&mut self, event: &quill_api::event::WorldSaveEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_world_save") {
            let _ = func.call::<()>(event.world_name.as_str());
        }
    }

    fn on_chunk_load(&mut self, event: &quill_api::event::ChunkLoadEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_chunk_load") {
            let _ = func.call::<()>((
                event.world_name.as_str(),
                event.chunk_x,
                event.chunk_z,
                event.is_new_chunk,
            ));
        }
    }

    fn on_chunk_unload(&mut self, event: &mut quill_api::event::ChunkUnloadEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_chunk_unload")
            && let Ok(cancelled) =
                func.call::<bool>((event.world_name.as_str(), event.chunk_x, event.chunk_z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_spawn(&mut self, event: &mut quill_api::event::EntitySpawnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_spawn")
            && let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                event.entity_type.as_str(),
                event.location.world.as_deref().unwrap_or(""),
                event.location.x,
                event.location.y,
                event.location.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_death(&mut self, event: &quill_api::event::EntityDeathEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_death") {
            let _ = func.call::<()>((event.entity_id, event.dropped_exp));
        }
    }

    fn on_entity_explode(&mut self, event: &mut quill_api::event::EntityExplodeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_explode")
            && let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                event.location.world.as_deref().unwrap_or(""),
                event.location.x,
                event.location.y,
                event.location.z,
                event.radius,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_projectile_launch(&mut self, event: &mut quill_api::event::ProjectileLaunchEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_projectile_launch")
            && let Ok(cancelled) =
                func.call::<bool>((event.entity_id, event.shooter_entity_id.unwrap_or(-1)))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_projectile_hit(&mut self, event: &mut quill_api::event::ProjectileHitEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_projectile_hit")
            && let Ok(cancelled) =
                func.call::<bool>((event.entity_id, event.hit_entity_id.unwrap_or(-1)))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_sign_change(&mut self, event: &mut quill_api::event::SignChangeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_sign_change")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.pos.x,
                event.pos.y,
                event.pos.z,
                event.is_front,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_craft_item(&mut self, event: &mut quill_api::event::CraftItemEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_craft_item")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.recipe_id.as_deref().unwrap_or(""),
                event.result.item_id,
                event.result.count,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_furnace_smelt(&mut self, event: &mut quill_api::event::FurnaceSmeltEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_furnace_smelt")
            && let Ok(cancelled) = func.call::<bool>((
                event.pos.x,
                event.pos.y,
                event.pos.z,
                event.source.item_id,
                event.result.item_id,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_redstone(&mut self, event: &quill_api::event::BlockRedstoneEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_redstone") {
            let _ = func.call::<()>((
                event.pos.x,
                event.pos.y,
                event.pos.z,
                event.old_current,
                event.new_current,
            ));
        }
    }

    fn on_block_piston_extend(&mut self, event: &mut quill_api::event::BlockPistonExtendEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_piston_extend")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_piston_retract(&mut self, event: &mut quill_api::event::BlockPistonRetractEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_piston_retract")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_food_level_change(&mut self, event: &mut quill_api::event::FoodLevelChangeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_food_level_change")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.food_level))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_exp_change(&mut self, event: &mut quill_api::event::PlayerExpChangeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_exp_change")
            && let Ok(amount) = func.call::<i32>((event.player.uuid.to_string(), event.amount))
        {
            event.amount = amount;
        }
    }

    fn on_entity_potion_effect(&mut self, event: &mut quill_api::event::EntityPotionEffectEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_potion_effect")
            && let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                event.effect_id,
                event.duration_ticks,
                event.amplifier,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_advancement_done(&mut self, event: &quill_api::event::PlayerAdvancementDoneEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_advancement_done") {
            let _ = func.call::<()>((event.player.uuid.to_string(), event.advancement_id.as_str()));
        }
    }

    fn on_player_portal(&mut self, event: &mut quill_api::event::PlayerPortalEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_portal")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.from_dimension.as_str(),
                event.to_dimension.as_str(),
                event.cause.as_str(),
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_weather_change(&mut self, event: &mut quill_api::event::WeatherChangeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_weather_change")
            && let Ok(cancelled) =
                func.call::<bool>((event.world_name.as_str(), event.to_weather_state))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_thunder_change(&mut self, event: &mut quill_api::event::ThunderChangeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_thunder_change")
            && let Ok(cancelled) =
                func.call::<bool>((event.world_name.as_str(), event.to_thunder_state))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_lightning_strike(&mut self, event: &mut quill_api::event::LightningStrikeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_lightning_strike")
            && let Ok(cancelled) = func.call::<bool>((
                event.world_name.as_str(),
                event.pos.x,
                event.pos.y,
                event.pos.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_burn(&mut self, event: &mut quill_api::event::BlockBurnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_burn")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_ignite(&mut self, event: &mut quill_api::event::BlockIgniteEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_ignite")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_grow(&mut self, event: &mut quill_api::event::BlockGrowEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_grow")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_damage(&mut self, event: &mut quill_api::event::BlockDamageEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_damage")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.pos.x,
                event.pos.y,
                event.pos.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_animation(&mut self, event: &mut quill_api::event::PlayerAnimationEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_animation")
            && let Ok(cancelled) = func.call::<bool>(event.player.uuid.to_string())
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_bed_enter(&mut self, event: &mut quill_api::event::PlayerBedEnterEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_bed_enter")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.bed.x,
                event.bed.y,
                event.bed.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_bed_leave(&mut self, event: &quill_api::event::PlayerBedLeaveEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_bed_leave") {
            let _ = func.call::<()>((
                event.player.uuid.to_string(),
                event.bed.x,
                event.bed.y,
                event.bed.z,
            ));
        }
    }

    fn on_player_interact_entity(
        &mut self,
        event: &mut quill_api::event::PlayerInteractEntityEvent,
    ) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_interact_entity")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.target_entity_id,
                event.hand,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_kick(&mut self, event: &mut quill_api::event::PlayerKickEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_kick")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.reason.as_str()))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_creature_spawn(&mut self, event: &mut quill_api::event::CreatureSpawnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_creature_spawn")
            && let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                event.entity_type.as_str(),
                event.location.x,
                event.location.y,
                event.location.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_item_spawn(&mut self, event: &mut quill_api::event::ItemSpawnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_item_spawn")
            && let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                event.item.item_id,
                event.item.count,
                event.location.x,
                event.location.y,
                event.location.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_target(&mut self, event: &mut quill_api::event::EntityTargetEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_target")
            && let Ok(cancelled) =
                func.call::<bool>((event.entity_id, event.target_entity_id.unwrap_or(-1)))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_shoot_bow(&mut self, event: &mut quill_api::event::EntityShootBowEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_shoot_bow")
            && let Ok(cancelled) =
                func.call::<bool>((event.entity_id, event.projectile_entity_id, event.force))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_vehicle_enter(&mut self, event: &mut quill_api::event::VehicleEnterEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_vehicle_enter")
            && let Ok(cancelled) =
                func.call::<bool>((event.vehicle_entity_id, event.entered_entity_id))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_vehicle_exit(&mut self, event: &mut quill_api::event::VehicleExitEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_vehicle_exit")
            && let Ok(cancelled) =
                func.call::<bool>((event.vehicle_entity_id, event.exited_entity_id))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_vehicle_move(&mut self, event: &quill_api::event::VehicleMoveEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_vehicle_move") {
            let _ = func.call::<()>((event.vehicle_entity_id, event.to.x, event.to.y, event.to.z));
        }
    }

    fn on_enchant_item(&mut self, event: &mut quill_api::event::EnchantItemEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_enchant_item")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.item.item_id,
                event.exp_level_cost,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_inventory_open(&mut self, event: &mut quill_api::event::InventoryOpenEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_inventory_open")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.container_id))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_portal_create(&mut self, event: &mut quill_api::event::PortalCreateEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_portal_create")
            && let Ok(cancelled) = func.call::<bool>(event.world_name.as_str())
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_broadcast_message(&mut self, event: &mut quill_api::event::BroadcastMessageEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_broadcast_message")
            && let Ok(cancelled) = func.call::<bool>(event.message.as_str())
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_server_list_ping(&mut self, event: &mut quill_api::event::ServerListPingEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_server_list_ping")
            && let Ok(motd) =
                func.call::<String>((event.motd.as_str(), event.online_players, event.max_players))
        {
            event.motd = motd;
        }
    }

    fn on_world_unload(&mut self, event: &mut quill_api::event::WorldUnloadEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_world_unload")
            && let Ok(cancelled) = func.call::<bool>(event.world_name.as_str())
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_server_init(&mut self, _event: &quill_api::event::ServerInitEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_server_init") {
            let _ = func.call::<()>(());
        }
    }

    fn on_world_load(&mut self, event: &quill_api::event::WorldLoadEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_world_load") {
            let _ = func.call::<()>(event.world_name.as_str());
        }
    }

    fn on_player_login(&mut self, event: &mut quill_api::event::PlayerLoginEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_login")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.player.name.clone(),
                event.address.clone(),
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_move(&mut self, event: &mut quill_api::event::PlayerMoveEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_move")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.from[0],
                event.from[1],
                event.from[2],
                event.to[0],
                event.to[1],
                event.to[2],
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_drop_item(&mut self, event: &mut quill_api::event::PlayerDropItemEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_drop_item")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.item.item_id,
                event.item.count,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_pickup_item(&mut self, event: &mut quill_api::event::PlayerPickupItemEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_pickup_item")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.item.item_id,
                event.item.count,
                event.remaining,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_item_consume(&mut self, event: &mut quill_api::event::PlayerItemConsumeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_item_consume")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.item.item_id,
                event.item.count,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_game_mode_change(
        &mut self,
        event: &mut quill_api::event::PlayerGameModeChangeEvent,
    ) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_game_mode_change")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.new_game_mode as i32))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_item_held(&mut self, event: &mut quill_api::event::PlayerItemHeldEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_item_held")
            && let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.previous_slot,
                event.new_slot,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_swap_hand_items(
        &mut self,
        event: &mut quill_api::event::PlayerSwapHandItemsEvent,
    ) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_swap_hand_items")
            && let Ok(cancelled) = func.call::<bool>(event.player.uuid.to_string())
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_toggle_flight(&mut self, event: &mut quill_api::event::PlayerToggleFlightEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_toggle_flight")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.is_flying))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_toggle_sneak(&mut self, event: &mut quill_api::event::PlayerToggleSneakEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_toggle_sneak")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.is_sneaking))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_toggle_sprint(&mut self, event: &mut quill_api::event::PlayerToggleSprintEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_toggle_sprint")
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.is_sprinting))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_inventory_click(&mut self, event: &mut quill_api::event::InventoryClickEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_inventory_click") {
            let cursor = event
                .cursor
                .as_ref()
                .and_then(|item| serde_json::to_value(item).ok())
                .and_then(|value| json_to_lua(&lua, &value).ok())
                .unwrap_or(mlua::Value::Nil);
            let current_item = event
                .current_item
                .as_ref()
                .and_then(|item| serde_json::to_value(item).ok())
                .and_then(|value| json_to_lua(&lua, &value).ok())
                .unwrap_or(mlua::Value::Nil);
            if let Ok(result) = func.call::<mlua::Value>((
                event.player.uuid.to_string(),
                event.container_id,
                event.slot,
                event.button,
                event.click_type,
                cursor,
                current_item,
            )) {
                match result {
                    mlua::Value::Boolean(cancelled) => {
                        if cancelled {
                            event.cancelled = true;
                        }
                    }
                    mlua::Value::Table(tbl) => {
                        if let Ok(cancelled) = tbl.get::<bool>("cancelled") {
                            event.cancelled = cancelled;
                        }
                        if tbl.contains_key("cursor").unwrap_or(false)
                            && let Ok(value) = tbl.get::<mlua::Value>("cursor")
                        {
                            let json = lua_to_json(&value);
                            event.cursor = if json.is_null() {
                                None
                            } else {
                                serde_json::from_value(json).ok()
                            };
                        }
                        if tbl.contains_key("current_item").unwrap_or(false)
                            && let Ok(value) = tbl.get::<mlua::Value>("current_item")
                        {
                            let json = lua_to_json(&value);
                            event.current_item = if json.is_null() {
                                None
                            } else {
                                serde_json::from_value(json).ok()
                            };
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn on_inventory_close(&mut self, event: &quill_api::event::InventoryCloseEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_inventory_close") {
            let _ = func.call::<()>((event.player.uuid.to_string(), event.container_id));
        }
    }

    fn on_inventory_drag(&mut self, event: &mut quill_api::event::InventoryDragEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_inventory_drag") {
            let slots = lua.create_table();
            let slots = match slots {
                Ok(table) => {
                    for (i, slot) in event.slots.iter().enumerate() {
                        let _ = table.set(i + 1, *slot);
                    }
                    table
                }
                Err(_) => return,
            };
            let cursor = event
                .cursor
                .as_ref()
                .and_then(|item| serde_json::to_value(item).ok())
                .and_then(|value| json_to_lua(&lua, &value).ok())
                .unwrap_or(mlua::Value::Nil);
            if let Ok(result) = func.call::<mlua::Value>((
                event.player.uuid.to_string(),
                event.container_id,
                slots,
                cursor,
            )) {
                match result {
                    mlua::Value::Boolean(cancelled) => {
                        if cancelled {
                            event.cancelled = true;
                        }
                    }
                    mlua::Value::Table(tbl) => {
                        if let Ok(cancelled) = tbl.get::<bool>("cancelled") {
                            event.cancelled = cancelled;
                        }
                        if tbl.contains_key("cursor").unwrap_or(false)
                            && let Ok(value) = tbl.get::<mlua::Value>("cursor")
                        {
                            let json = lua_to_json(&value);
                            event.cursor = if json.is_null() {
                                None
                            } else {
                                serde_json::from_value(json).ok()
                            };
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn on_block_spread(&mut self, event: &mut quill_api::event::BlockSpreadEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_spread")
            && let Ok(cancelled) = func.call::<bool>((
                event.from.x,
                event.from.y,
                event.from.z,
                event.to.x,
                event.to.y,
                event.to.z,
                event.kind.as_str(),
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_harvest_block(&mut self, event: &mut quill_api::event::PlayerHarvestBlockEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_harvest_block") {
            let item = event
                .item
                .as_ref()
                .and_then(|item| serde_json::to_value(item).ok())
                .and_then(|value| json_to_lua(&lua, &value).ok())
                .unwrap_or(mlua::Value::Nil);
            if let Ok(cancelled) = func.call::<bool>((
                event.player.uuid.to_string(),
                event.pos.x,
                event.pos.y,
                event.pos.z,
                event.block_state_id,
                item,
            )) && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_change_block(&mut self, event: &mut quill_api::event::EntityChangeBlockEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_change_block") {
            let player = event
                .player
                .as_ref()
                .map(|player| player.uuid.to_string())
                .unwrap_or_default();
            if let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                player,
                event.pos.x,
                event.pos.y,
                event.pos.z,
                event.from_block.as_str(),
                event.to_block.as_str(),
            )) && cancelled
            {
                event.cancelled = true;
            }
        }
    }

    fn on_entity_regain_health(&mut self, event: &mut quill_api::event::EntityRegainHealthEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_regain_health")
            && let Ok(cancelled) = func.call::<bool>((event.entity_id, event.amount))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_plugin_message(&mut self, event: &mut quill_api::event::PluginMessageEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_plugin_message")
            && let Ok(data) = lua.create_string(&event.data)
            && let Ok(cancelled) =
                func.call::<bool>((event.player.uuid.to_string(), event.channel.as_str(), data))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_packet_send(&mut self, event: &mut quill_api::event::PacketSendEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_packet_send")
            && let Ok(data) = lua.create_string(&event.data)
            && let Ok(cancelled) =
                func.call::<bool>((event.player_uuid.to_string(), event.packet_id, data))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_packet_receive(&mut self, event: &mut quill_api::event::PacketReceiveEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_packet_receive")
            && let Ok(data) = lua.create_string(&event.data)
            && let Ok(cancelled) =
                func.call::<bool>((event.player_uuid.to_string(), event.packet_id, data))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_explode(&mut self, event: &mut quill_api::event::BlockExplodeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_explode")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_from_to(&mut self, event: &mut quill_api::event::BlockFromToEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_from_to")
            && let Ok(cancelled) = func.call::<bool>((
                event.from.x,
                event.from.y,
                event.from.z,
                event.to.x,
                event.to.y,
                event.to.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_damage_by_entity(
        &mut self,
        event: &mut quill_api::event::EntityDamageByEntityEvent,
    ) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_damage_by_entity")
            && let Ok(cancelled) = func.call::<bool>((
                event.target_entity_id,
                event.damager_entity_id,
                event.damage,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_entity_damage_by_block(
        &mut self,
        event: &mut quill_api::event::EntityDamageByBlockEvent,
    ) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_entity_damage_by_block")
            && let Ok(cancelled) = func.call::<bool>((event.target_entity_id, event.damage))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_prepare_item_craft(&mut self, event: &quill_api::event::PrepareItemCraftEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_prepare_item_craft") {
            let (item_id, count) = event
                .result
                .as_ref()
                .map(|r| (r.item_id, r.count))
                .unwrap_or((0, 0));
            let _ = func.call::<()>((event.player.uuid.to_string(), item_id, count));
        }
    }

    fn on_server_command(&mut self, event: &mut quill_api::event::ServerCommandEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_server_command")
            && let Ok(cancelled) =
                func.call::<bool>((event.sender.as_str(), event.command.as_str()))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_fade(&mut self, event: &mut quill_api::event::BlockFadeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_fade")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_block_form(&mut self, event: &mut quill_api::event::BlockFormEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_block_form")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_time_skip(&mut self, event: &mut quill_api::event::TimeSkipEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_time_skip")
            && let Ok(cancelled) = func.call::<bool>((event.world_name.as_str(), event.skip_amount))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_player_level_change(&mut self, event: &quill_api::event::PlayerLevelChangeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_player_level_change") {
            let _ = func.call::<()>((
                event.player.uuid.to_string(),
                event.old_level,
                event.new_level,
            ));
        }
    }

    fn on_item_despawn(&mut self, event: &mut quill_api::event::ItemDespawnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_item_despawn")
            && let Ok(cancelled) = func.call::<bool>((
                event.entity_id,
                event.location.x,
                event.location.y,
                event.location.z,
            ))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_brew(&mut self, event: &mut quill_api::event::BrewEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_brew")
            && let Ok(cancelled) = func.call::<bool>((event.pos.x, event.pos.y, event.pos.z))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_furnace_burn(&mut self, event: &mut quill_api::event::FurnaceBurnEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_furnace_burn")
            && let Ok(cancelled) =
                func.call::<bool>((event.pos.x, event.pos.y, event.pos.z, event.fuel.item_id))
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_explosion_prime(&mut self, event: &mut quill_api::event::ExplosionPrimeEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_explosion_prime")
            && let Ok(cancelled) = func.call::<bool>(event.radius)
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_vehicle_damage(&mut self, event: &mut quill_api::event::VehicleDamageEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_vehicle_damage")
            && let Ok(cancelled) = func.call::<bool>(event.damage)
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_vehicle_destroy(&mut self, event: &mut quill_api::event::VehicleDestroyEvent) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_vehicle_destroy")
            && let Ok(cancelled) = func.call::<bool>(())
            && cancelled
        {
            event.cancelled = true;
        }
    }

    fn on_scheduled_task(&mut self, callback: &str) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>(callback) {
            let _ = func.call::<()>(());
        }
    }

    fn on_chunk_generate(
        &mut self,
        world_name: &str,
        chunk_x: i32,
        chunk_z: i32,
        _buffer: &mut quill_api::world::ChunkBuffer,
    ) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_chunk_generate") {
            let _ = func.call::<()>((world_name, chunk_x, chunk_z));
        }
    }

    fn on_mob_ai_tick(
        &mut self,
        entity_id: i32,
        kind: &str,
        x: f64,
        y: f64,
        z: f64,
    ) -> Option<[f64; 3]> {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_mob_ai_tick")
            && let Ok((tx, ty, tz)) = func.call::<(f64, f64, f64)>((entity_id, kind, x, y, z))
        {
            return Some([tx, ty, tz]);
        }
        None
    }

    fn on_custom_block_tick(&mut self, name: &str, world: &str, pos: [i32; 3]) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_custom_block_tick") {
            let _ = func.call::<()>((name, world, pos[0], pos[1], pos[2]));
        }
    }

    fn on_custom_entity_tick(&mut self, entity_id: i32, name: &str, pos: [f64; 3], health: f32) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_custom_entity_tick") {
            let _ = func.call::<()>((entity_id, name, pos[0], pos[1], pos[2], health));
        }
    }

    fn on_raw_event(&mut self, name: &str, payload: &str) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_event") {
            let value: serde_json::Value =
                serde_json::from_str(payload).unwrap_or(serde_json::Value::Null);
            if let Ok(table) = json_to_lua(&lua, &value) {
                let _ = func.call::<()>((name, table));
            }
        }
    }

    fn on_service_call(&mut self, service: &str, payload: &str) {
        let lua = self.lua.lock();
        if let Ok(func) = lua.globals().get::<Function>("on_service_call") {
            let value: serde_json::Value =
                serde_json::from_str(payload).unwrap_or(serde_json::Value::Null);
            if let Ok(table) = json_to_lua(&lua, &value) {
                let _ = func.call::<()>((service, table));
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

        let mut plugin =
            LuaPluginInstance::from_source("LuaTest", script).expect("valid lua script");
        assert_eq!(plugin.metadata().name, "LuaTest");

        plugin.on_enable();
        let val = crate::storage::storage_get("LuaTest", "status");
        assert_eq!(val.as_deref(), Some("running"));

        let player = PlayerRef::new(12345, "Steve");

        // Allowed break at y=70
        let mut allow_ev = BlockBreakEvent {
            player: player.clone(),
            pos: BlockPos::new(10, 70, 10),
            block_state_id: 1,
            cancelled: false,
        };
        plugin.on_block_break(&mut allow_ev);
        assert!(!allow_ev.cancelled);

        // Cancelled break at y=50
        let mut cancel_ev = BlockBreakEvent {
            player,
            pos: BlockPos::new(10, 50, 10),
            block_state_id: 1,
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

        let plugin =
            LuaPluginInstance::from_source("WarpPlugin", script).expect("valid lua script");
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
    fn lua_typed_command_args_and_inventory_mutation() {
        let script = r#"
            quill.register_command("tp", {
                args = {"player", "pos"},
                execute = function(sender, args, typed)
                    last_target = typed[1].name
                    last_pos = typed[2].x .. "," .. typed[2].y .. "," .. typed[2].z
                    return "ok"
                end,
            })

            function on_inventory_click(uuid, container, slot, button, click_type, cursor, current_item)
                return { cancelled = false, cursor = { item_id = 7, count = 2 } }
            end

            function on_block_spread(fx, fy, fz, tx, ty, tz, kind)
                return kind == "fluid"
            end
        "#;
        let mut plugin = LuaPluginInstance::from_source("TypedPlugin", script).expect("valid lua");
        let sender = quill_api::command::CommandSender::Player(PlayerRef::new(1, "Steve"));
        let parsed = vec![
            quill_api::command::CommandArgValue::Player {
                uuid: "1".to_string(),
                name: "Alex".to_string(),
            },
            quill_api::command::CommandArgValue::BlockPos(BlockPos::new(1, 64, 2)),
        ];
        let reg = crate::manager::commands_registry().read().unwrap();
        let cmd = reg.get("tp").expect("command registered");
        let mut replies = Vec::new();
        assert!(cmd.execute_typed(&sender, &["Alex", "1", "64", "2"], &parsed, &mut replies));
        assert_eq!(replies, vec!["ok"]);
        drop(reg);
        let _ = &mut plugin;

        let mut click = quill_api::event::InventoryClickEvent {
            player: PlayerRef::new(1, "Steve"),
            container_id: 0,
            slot: 1,
            button: 0,
            click_type: 0,
            cursor: None,
            current_item: None,
            cancelled: false,
        };
        plugin.on_inventory_click(&mut click);
        assert_eq!(
            click.cursor.as_ref().map(|i| (i.item_id, i.count)),
            Some((7, 2))
        );
        let mut spread = quill_api::event::BlockSpreadEvent {
            from: BlockPos::new(1, 64, 1),
            to: BlockPos::new(1, 64, 2),
            kind: "fluid".to_string(),
            cancelled: false,
        };
        plugin.on_block_spread(&mut spread);
        assert!(spread.cancelled);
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

        let mut plugin =
            LuaPluginInstance::from_source("InteractPlugin", script).expect("valid lua script");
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

        let _plugin =
            LuaPluginInstance::from_source("PermTestPlugin", script).expect("valid lua script");
        assert!(crate::manager::has_permission(12345, "server.fly"));
        assert!(crate::manager::has_permission(12345, "custom.special"));
        assert!(!crate::manager::has_permission(12345, "unknown.perm"));
        assert_eq!(
            crate::manager::get_player_prefix(12345),
            Some("[VIP] ".to_string())
        );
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

        let _plugin =
            LuaPluginInstance::from_source("PlaceholderPlugin", script).expect("valid lua script");
        assert_eq!(
            crate::storage::storage_get("PlaceholderPlugin", "ph_result").as_deref(),
            Some("Prefix: [Admin]  - Tag: CustomWorks!")
        );
    }

    #[test]
    fn test_lua_missing_events_dispatch() {
        let script = r#"
            function on_player_move(uuid, fx, fy, fz, tx, ty, tz)
                return tx > 100
            end

            function on_inventory_click(uuid, container_id, slot, button)
                return slot == 5 and button == 2
            end

            function on_packet_send(uuid, packet_id, data)
                return packet_id == 7 and data == "abc"
            end
        "#;

        let mut plugin =
            LuaPluginInstance::from_source("EventGapPlugin", script).expect("valid lua script");
        let player = PlayerRef::new(300, "Steve");

        let mut move_ev = quill_api::event::PlayerMoveEvent {
            player: player.clone(),
            from: [0.0, 64.0, 0.0],
            to: [101.0, 64.0, 0.0],
            cancelled: false,
        };
        plugin.on_player_move(&mut move_ev);
        assert!(move_ev.cancelled);

        let mut click_ev = quill_api::event::InventoryClickEvent {
            player,
            container_id: 1,
            slot: 5,
            button: 2,
            click_type: 0,
            cursor: None,
            current_item: None,
            cancelled: false,
        };
        plugin.on_inventory_click(&mut click_ev);
        assert!(click_ev.cancelled);

        let mut packet_ev = quill_api::event::PacketSendEvent {
            player_uuid: 300,
            packet_id: 7,
            data: b"abc".to_vec(),
            cancelled: false,
        };
        plugin.on_packet_send(&mut packet_ev);
        assert!(packet_ev.cancelled);
    }
}
