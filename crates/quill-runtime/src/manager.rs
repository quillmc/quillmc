use quill_api::command::{Command, CommandSender};
use quill_api::event::*;
use quill_api::permission::{PermissionManager, PermissionProvider};
use quill_api::plugin::Plugin;
use quill_api::types::*;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

pub static PERMISSIONS_FILE: &str = "permissions.json";

pub fn permission_manager() -> &'static RwLock<PermissionManager> {
    static MGR: OnceLock<RwLock<PermissionManager>> = OnceLock::new();
    MGR.get_or_init(|| {
        let mgr = PermissionManager::new();
        if std::path::Path::new(PERMISSIONS_FILE).exists() {
            if let Err(e) = mgr.load_from_file(PERMISSIONS_FILE) {
                log::warn!("[Quill] Failed to load {PERMISSIONS_FILE}: {e}");
            } else {
                log::info!("[Quill] Loaded permissions from {PERMISSIONS_FILE}");
            }
        }
        RwLock::new(mgr)
    })
}

pub type PermissionHook = Arc<dyn Fn(u128, &str) -> Option<bool> + Send + Sync>;

static GLOBAL_PERMISSION_HOOK: OnceLock<RwLock<Option<PermissionHook>>> = OnceLock::new();
static ONLINE_PLAYERS: OnceLock<RwLock<HashMap<u128, String>>> = OnceLock::new();
static TRANSIENT_OPS: OnceLock<RwLock<HashSet<u128>>> = OnceLock::new();
static PLAYER_ENTITY_IDS: OnceLock<RwLock<HashMap<u128, i32>>> = OnceLock::new();
static PLAYER_SNEAKING: OnceLock<RwLock<HashMap<u128, bool>>> = OnceLock::new();

pub fn register_player_entity_id(uuid: u128, entity_id: i32) {
    let lock = PLAYER_ENTITY_IDS.get_or_init(|| RwLock::new(HashMap::new()));
    lock.write().unwrap().insert(uuid, entity_id);
}

pub fn get_player_entity_id(uuid: u128) -> Option<i32> {
    if let Some(lock) = PLAYER_ENTITY_IDS.get() {
        if let Ok(map) = lock.read() {
            return map.get(&uuid).copied();
        }
    }
    None
}

pub fn set_player_sneaking(uuid: u128, sneaking: bool) {
    let lock = PLAYER_SNEAKING.get_or_init(|| RwLock::new(HashMap::new()));
    lock.write().unwrap().insert(uuid, sneaking);
}

pub fn is_player_sneaking(uuid: u128) -> bool {
    if let Some(lock) = PLAYER_SNEAKING.get() {
        if let Ok(map) = lock.read() {
            return map.get(&uuid).copied().unwrap_or(false);
        }
    }
    false
}

pub fn set_permission_hook(hook: Option<PermissionHook>) {
    let lock = GLOBAL_PERMISSION_HOOK.get_or_init(|| RwLock::new(None));
    *lock.write().unwrap() = hook;
}

pub fn check_ops_json(uuid: u128) -> bool {
    let candidates = [
        std::path::PathBuf::from("ops.json"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("ops.json")))
            .unwrap_or_else(|| std::path::PathBuf::from("ops.json")),
    ];
    for path in &candidates {
        if !path.exists() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(json): Result<serde_json::Value, _> = serde_json::from_str(&content) else {
            continue;
        };
        let Some(arr) = json.as_array() else {
            continue;
        };
        for item in arr {
            if let Some(uuid_str) = item.get("uuid").and_then(|v| v.as_str()) {
                let clean = uuid_str.replace('-', "");
                if let Ok(entry_uuid) = u128::from_str_radix(&clean, 16) {
                    if entry_uuid == uuid {
                        let level = item.get("level").and_then(|v| v.as_u64()).unwrap_or(0);
                        if level >= 1 {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

pub fn check_ops_json_by_name(name: &str) -> Option<(u128, String)> {
    let candidates = [
        std::path::PathBuf::from("ops.json"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("ops.json")))
            .unwrap_or_else(|| std::path::PathBuf::from("ops.json")),
    ];
    for path in &candidates {
        if !path.exists() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(json): Result<serde_json::Value, _> = serde_json::from_str(&content) else {
            continue;
        };
        let Some(arr) = json.as_array() else {
            continue;
        };
        for item in arr {
            if let Some(entry_name) = item.get("name").and_then(|v| v.as_str()) {
                if entry_name.eq_ignore_ascii_case(name) {
                    let level = item.get("level").and_then(|v| v.as_u64()).unwrap_or(0);
                    if level >= 1 {
                        if let Some(uuid_str) = item.get("uuid").and_then(|v| v.as_str()) {
                            let clean = uuid_str.replace('-', "");
                            if let Ok(entry_uuid) = u128::from_str_radix(&clean, 16) {
                                return Some((entry_uuid, entry_name.to_string()));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn find_player_by_name(name: &str) -> Option<(u128, String)> {
    if let Some(lock) = ONLINE_PLAYERS.get() {
        if let Ok(players) = lock.read() {
            for (uuid, pname) in players.iter() {
                if pname.eq_ignore_ascii_case(name) {
                    return Some((*uuid, pname.clone()));
                }
            }
        }
    }
    if let Some(user) = find_user_by_name(name) {
        return Some((user.uuid, user.username));
    }
    if let Some((uuid, op_name)) = check_ops_json_by_name(name) {
        return Some((uuid, op_name));
    }
    None
}

pub fn find_player_name_by_uuid(uuid: u128) -> Option<String> {
    if let Some(lock) = ONLINE_PLAYERS.get() {
        if let Ok(players) = lock.read() {
            if let Some(name) = players.get(&uuid) {
                return Some(name.clone());
            }
        }
    }
    if let Some(user) = permission_manager().read().unwrap().get_user(uuid) {
        return Some(user.username);
    }
    None
}

pub fn get_online_player_names() -> Vec<String> {
    let mut names = Vec::new();
    if let Some(lock) = ONLINE_PLAYERS.get() {
        if let Ok(players) = lock.read() {
            for name in players.values() {
                names.push(name.clone());
            }
        }
    }
    names.sort();
    names
}

pub fn get_all_player_names() -> Vec<String> {
    let mut names = HashSet::new();
    if let Some(lock) = ONLINE_PLAYERS.get() {
        if let Ok(players) = lock.read() {
            for name in players.values() {
                names.insert(name.clone());
            }
        }
    }
    for user in permission_manager().read().unwrap().get_all_users() {
        names.insert(user.username.clone());
    }
    let candidates = [
        std::path::PathBuf::from("ops.json"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("ops.json")))
            .unwrap_or_else(|| std::path::PathBuf::from("ops.json")),
    ];
    for path in &candidates {
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(arr) = json.as_array() {
                        for item in arr {
                            if let Some(n) = item.get("name").and_then(|v| v.as_str()) {
                                names.insert(n.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    let mut res: Vec<String> = names.into_iter().collect();
    res.sort();
    res
}

pub fn get_known_permissions() -> Vec<String> {
    let mut perms = HashSet::new();

    // 1. Built-in common permissions
    perms.insert("luckperms.admin".to_string());
    perms.insert("quill.admin".to_string());
    perms.insert("quill.reload".to_string());
    perms.insert("quill.command.*".to_string());

    // 2. Command permissions from registry
    if let Ok(registry) = commands_registry().read() {
        for cmd in registry.values() {
            if let Some(p) = cmd.permission() {
                perms.insert(p.to_string());
            }
        }
    }

    // 3. Permissions from users & groups
    let mgr = permission_manager().read().unwrap();
    for user in mgr.get_all_users() {
        for p in &user.permissions {
            perms.insert(p.node.clone());
        }
    }
    for grp_name in mgr.get_all_group_names() {
        for p in mgr.get_group_permissions(&grp_name) {
            perms.insert(p);
        }
    }

    let mut res: Vec<String> = perms.into_iter().collect();
    res.sort();
    res
}

pub fn get_player_permissions(uuid: u128) -> Vec<String> {
    permission_manager().read().unwrap().get_user_permissions(uuid)
}

pub fn get_group_permissions(grp: &str) -> Vec<String> {
    permission_manager().read().unwrap().get_group_permissions(grp)
}

static CHAT_FORMAT: OnceLock<RwLock<String>> = OnceLock::new();

pub fn get_chat_format() -> String {
    let lock = CHAT_FORMAT.get_or_init(|| RwLock::new("{prefix}{name}{suffix} <dark_gray>» <white>{message}".to_string()));
    lock.read().unwrap().clone()
}

pub fn set_chat_format(fmt: &str) {
    let lock = CHAT_FORMAT.get_or_init(|| RwLock::new(fmt.to_string()));
    *lock.write().unwrap() = fmt.to_string();
}

pub fn has_permission(player_uuid: u128, node: &str) -> bool {
    if player_uuid == 0 {
        return true;
    }
    if let Some(lock) = GLOBAL_PERMISSION_HOOK.get() {
        if let Ok(guard) = lock.read() {
            if let Some(hook) = guard.as_ref() {
                if let Some(res) = hook(player_uuid, node) {
                    return res;
                }
            }
        }
    }

    if is_player_op(player_uuid) {
        let query = node.to_lowercase();
        if let Some(user) = permission_manager().read().unwrap().get_user(player_uuid) {
            for p in &user.permissions {
                if (p.node == query || p.matches(&query)) && !p.value {
                    return false;
                }
            }
        }
        return true;
    }

    permission_manager().read().unwrap().has_permission(player_uuid, node)
}

pub fn save_permissions() -> Result<(), std::io::Error> {
    permission_manager().read().unwrap().save_to_file(PERMISSIONS_FILE)
}

pub fn reload_permissions() -> Result<(), std::io::Error> {
    permission_manager().write().unwrap().load_from_file(PERMISSIONS_FILE)
}

pub fn load_permissions() -> Result<(), std::io::Error> {
    reload_permissions()
}

pub fn set_user_permission(uuid: u128, username: &str, node: &str, value: bool) {
    let mgr = permission_manager().write().unwrap();
    let mut user = mgr.get_or_create_user(uuid, username);
    user.add_permission(node, value);
    mgr.set_user(user);
    drop(mgr);
    let _ = save_permissions();
}

pub fn unset_user_permission(uuid: u128, node: &str) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut user) = mgr.get_user(uuid) {
        user.remove_permission(node);
        mgr.set_user(user);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn is_player_op(uuid: u128) -> bool {
    if uuid == 0 {
        return true;
    }
    if let Some(lock) = TRANSIENT_OPS.get() {
        if let Ok(guard) = lock.read() {
            if guard.contains(&uuid) {
                return true;
            }
        }
    }
    if permission_manager().read().unwrap().is_op(uuid) {
        return true;
    }
    check_ops_json(uuid)
}

pub fn set_player_op_transient(uuid: u128, username: &str, op: bool) {
    let lock = TRANSIENT_OPS.get_or_init(|| RwLock::new(HashSet::new()));
    if let Ok(mut guard) = lock.write() {
        if op {
            guard.insert(uuid);
        } else {
            guard.remove(&uuid);
        }
    }
    let mgr = permission_manager().write().unwrap();
    let mut user = mgr.get_or_create_user(uuid, username);
    user.is_op = op;
    mgr.set_user(user);
}

pub fn set_player_op(uuid: u128, username: &str, op: bool) {
    let mgr = permission_manager().write().unwrap();
    let mut user = mgr.get_or_create_user(uuid, username);
    user.is_op = op;
    mgr.set_user(user);
    drop(mgr);
    let _ = save_permissions();
}

pub fn get_player_prefix(uuid: u128) -> Option<String> {
    permission_manager().read().unwrap().get_prefix(uuid)
}

pub fn set_player_prefix(uuid: u128, username: &str, prefix: Option<String>) {
    let mgr = permission_manager().write().unwrap();
    let mut user = mgr.get_or_create_user(uuid, username);
    user.prefix = prefix;
    mgr.set_user(user);
    drop(mgr);
    let _ = save_permissions();
}

pub fn get_player_suffix(uuid: u128) -> Option<String> {
    permission_manager().read().unwrap().get_suffix(uuid)
}

pub fn set_player_suffix(uuid: u128, username: &str, suffix: Option<String>) {
    let mgr = permission_manager().write().unwrap();
    let mut user = mgr.get_or_create_user(uuid, username);
    user.suffix = suffix;
    mgr.set_user(user);
    drop(mgr);
    let _ = save_permissions();
}

pub fn get_player_groups(uuid: u128) -> Vec<String> {
    permission_manager()
        .read()
        .unwrap()
        .get_user(uuid)
        .map(|u| u.groups)
        .unwrap_or_else(|| vec!["default".to_string()])
}

pub fn find_user_by_name(username: &str) -> Option<quill_api::permission::PermissionUser> {
    permission_manager().read().unwrap().find_user_by_name(username)
}

pub fn add_player_group(uuid: u128, username: &str, group: &str) {
    let mgr = permission_manager().write().unwrap();
    let mut user = mgr.get_or_create_user(uuid, username);
    user.add_group(group);
    mgr.set_user(user);
    drop(mgr);
    let _ = save_permissions();
}

pub fn remove_player_group(uuid: u128, group: &str) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut user) = mgr.get_user(uuid) {
        user.remove_group(group);
        mgr.set_user(user);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn create_group(name: &str, weight: i32) {
    let mgr = permission_manager().write().unwrap();
    mgr.create_group(name, weight);
    drop(mgr);
    let _ = save_permissions();
}

pub fn delete_group(name: &str) -> bool {
    let mgr = permission_manager().write().unwrap();
    let ok = mgr.delete_group(name);
    drop(mgr);
    if ok {
        let _ = save_permissions();
    }
    ok
}

pub fn get_all_groups() -> Vec<String> {
    permission_manager().read().unwrap().get_all_group_names()
}

pub fn set_group_permission(group: &str, node: &str, value: bool) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.add_permission(node, value);
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn unset_group_permission(group: &str, node: &str) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.remove_permission(node);
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn set_group_prefix(group: &str, prefix: Option<String>) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.prefix = prefix;
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn get_group_prefix(group: &str) -> Option<String> {
    permission_manager().read().unwrap().get_group(group).and_then(|g| g.prefix)
}

pub fn set_group_suffix(group: &str, suffix: Option<String>) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.suffix = suffix;
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn get_group_suffix(group: &str) -> Option<String> {
    permission_manager().read().unwrap().get_group(group).and_then(|g| g.suffix)
}

pub fn set_group_weight(group: &str, weight: i32) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.weight = weight;
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn get_group_weight(group: &str) -> Option<i32> {
    permission_manager().read().unwrap().get_group(group).map(|g| g.weight)
}

pub fn add_group_parent(group: &str, parent: &str) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.add_parent(parent);
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

pub fn remove_group_parent(group: &str, parent: &str) {
    let mgr = permission_manager().write().unwrap();
    if let Some(mut grp) = mgr.get_group(group) {
        grp.remove_parent(parent);
        mgr.set_group(grp);
        drop(mgr);
        let _ = save_permissions();
    }
}

#[derive(Clone, Debug)]
pub struct PluginInfo {
    pub name: String,
    pub is_script: bool,
}

static CACHED_PLUGINS: OnceLock<RwLock<Vec<PluginInfo>>> = OnceLock::new();
static COMMANDS_REGISTRY: OnceLock<RwLock<HashMap<String, Arc<dyn Command>>>> = OnceLock::new();
static PLUGIN_COMMANDS: OnceLock<RwLock<HashMap<String, Vec<String>>>> = OnceLock::new();
static COMMANDS_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn mark_commands_changed() {
    COMMANDS_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn take_commands_changed() -> bool {
    COMMANDS_CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

fn plugin_commands_map() -> &'static RwLock<HashMap<String, Vec<String>>> {
    PLUGIN_COMMANDS.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn register_plugin_command(plugin_name: &str, cmd: Arc<dyn Command>) {
    let name = cmd.name().to_string();
    if let Ok(mut reg) = commands_registry().write() {
        reg.insert(name.clone(), cmd);
    }
    if let Ok(mut map) = plugin_commands_map().write() {
        let list = map.entry(plugin_name.to_string()).or_default();
        if !list.contains(&name) {
            list.push(name);
        }
    }
    mark_commands_changed();
}

pub fn unregister_plugin_commands(plugin_name: &str) {
    let names = if let Ok(mut map) = plugin_commands_map().write() {
        map.remove(plugin_name).unwrap_or_default()
    } else {
        Vec::new()
    };
    if !names.is_empty() {
        if let Ok(mut reg) = commands_registry().write() {
            for name in &names {
                reg.remove(name);
            }
        }
        mark_commands_changed();
    }
}

fn plugins_cache() -> &'static RwLock<Vec<PluginInfo>> {
    CACHED_PLUGINS.get_or_init(|| RwLock::new(Vec::new()))
}

pub fn commands_registry() -> &'static RwLock<HashMap<String, Arc<dyn Command>>> {
    COMMANDS_REGISTRY.get_or_init(|| {
        let mut map: HashMap<String, Arc<dyn Command>> = HashMap::new();
        map.insert("quill".into(), Arc::new(crate::builtin_commands::QuillCommand));
        map.insert("plugins".into(), Arc::new(crate::builtin_commands::PluginsCommand));
        map.insert("plugin".into(), Arc::new(crate::builtin_commands::PluginCommand));
        RwLock::new(map)
    })
}

pub fn cached_plugin_infos() -> Vec<PluginInfo> {
    plugins_cache()
        .read()
        .map(|l| l.clone())
        .unwrap_or_default()
}

pub fn cached_plugin_names() -> Vec<String> {
    cached_plugin_infos()
        .into_iter()
        .map(|p| p.name)
        .collect()
}

pub fn cached_plugin_count() -> usize {
    plugins_cache()
        .read()
        .map(|l| l.len())
        .unwrap_or(0)
}

pub fn registered_command_names_for(player_uuid: Option<u128>) -> Vec<String> {
    let Ok(registry) = commands_registry().read() else {
        return Vec::new();
    };
    let mut names: Vec<String> = registry
        .iter()
        .filter(|(_, cmd)| {
            if let Some(uuid) = player_uuid {
                if let Some(perm) = cmd.permission() {
                    return has_permission(uuid, perm);
                }
            }
            true
        })
        .map(|(k, _)| k.clone())
        .collect();
    names.sort();
    names
}

pub fn registered_command_names() -> Vec<String> {
    registered_command_names_for(None)
}

fn sync_plugin_cache(plugins: &[Box<dyn Plugin>]) {
    if let Ok(mut cache) = plugins_cache().write() {
        *cache = plugins
            .iter()
            .map(|p| {
                let meta = p.metadata();
                PluginInfo {
                    name: meta.name,
                    is_script: meta.is_script,
                }
            })
            .collect();
    }
}

pub struct PluginManager {
    plugins: Vec<Box<dyn Plugin>>,
    commands: HashMap<String, Arc<dyn Command>>,
    permission_provider: Option<Box<dyn PermissionProvider>>,
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginManager {
    pub fn new() -> Self {
        let commands = commands_registry()
            .read()
            .map(|r| r.clone())
            .unwrap_or_default();
        Self {
            plugins: Vec::new(),
            commands,
            permission_provider: None,
        }
    }

    pub fn register_plugin(&mut self, mut plugin: Box<dyn Plugin>) {
        let meta = plugin.metadata();
        while let Some(idx) = self.plugins.iter().position(|p| p.metadata().name.eq_ignore_ascii_case(&meta.name)) {
            let mut old = self.plugins.remove(idx);
            log::info!("Replacing existing Quill plugin: {}", meta.name);
            old.on_disable();
            unregister_plugin_commands(&meta.name);
        }
        log::info!("Enabling Quill plugin: {} v{}", meta.name, meta.version);
        plugin.on_enable();
        self.plugins.push(plugin);
        sync_plugin_cache(&self.plugins);
    }

    pub fn reload_plugin(&mut self, mut new_plugin: Box<dyn Plugin>) {
        let name = new_plugin.metadata().name;
        unregister_plugin_commands(&name);
        while let Some(idx) = self.plugins.iter().position(|p| p.metadata().name.eq_ignore_ascii_case(&name)) {
            let mut old = self.plugins.remove(idx);
            log::info!("Hot-reloading Quill plugin: {name}");
            old.on_disable();
        }
        new_plugin.on_enable();
        self.plugins.push(new_plugin);
        sync_plugin_cache(&self.plugins);
    }

    pub fn unload_plugin(&mut self, name: &str) -> bool {
        let clean = name
            .trim_end_matches(".script")
            .trim_end_matches(".lua")
            .trim_end_matches(".wasm");
        if let Some(idx) = self.plugins.iter().position(|p| {
            p.metadata().name.eq_ignore_ascii_case(clean)
        }) {
            let mut plugin = self.plugins.remove(idx);
            let plugin_name = plugin.metadata().name;
            log::info!("Unloading Quill plugin: {}", plugin_name);
            plugin.on_disable();
            unregister_plugin_commands(&plugin_name);
            sync_plugin_cache(&self.plugins);
            true
        } else {
            false
        }
    }

    pub fn disable_all(&mut self) {
        for plugin in self.plugins.iter_mut().rev() {
            let meta = plugin.metadata();
            log::info!("Disabling Quill plugin: {}", meta.name);
            plugin.on_disable();
            unregister_plugin_commands(&meta.name);
        }
        self.plugins.clear();
        sync_plugin_cache(&self.plugins);
    }

    pub fn plugin_count(&self) -> usize {
        self.plugins.len()
    }

    pub fn plugin_names(&self) -> Vec<String> {
        self.plugins.iter().map(|p| p.metadata().name).collect()
    }

    pub fn dispatch_server_init(&mut self, event: &ServerInitEvent) {
        for plugin in &mut self.plugins {
            plugin.on_server_init(event);
        }
    }

    pub fn dispatch_server_tick(&mut self, event: &ServerTickEvent) {
        for plugin in &mut self.plugins {
            plugin.on_server_tick(event);
        }
    }

    pub fn dispatch_player_login(&mut self, event: &mut PlayerLoginEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_login(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_join(&mut self, event: &PlayerJoinEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_join(event);
        }
    }

    pub fn dispatch_player_quit(&mut self, event: &PlayerQuitEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_quit(event);
        }
    }

    pub fn dispatch_player_chat(&mut self, event: &mut PlayerChatEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_chat(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_block_break(&mut self, event: &mut BlockBreakEvent) {
        for plugin in &mut self.plugins {
            plugin.on_block_break(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_block_place(&mut self, event: &mut BlockPlaceEvent) {
        for plugin in &mut self.plugins {
            plugin.on_block_place(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_move(&mut self, event: &mut PlayerMoveEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_move(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_packet_send(&mut self, event: &mut PacketSendEvent) {
        for plugin in &mut self.plugins {
            plugin.on_packet_send(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_packet_receive(&mut self, event: &mut PacketReceiveEvent) {
        for plugin in &mut self.plugins {
            plugin.on_packet_receive(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_inventory_click(&mut self, event: &mut InventoryClickEvent) {
        for plugin in &mut self.plugins {
            plugin.on_inventory_click(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_inventory_close(&mut self, event: &InventoryCloseEvent) {
        for plugin in &mut self.plugins {
            plugin.on_inventory_close(event);
        }
    }

    pub fn dispatch_player_interact(&mut self, event: &mut PlayerInteractEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_interact(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_entity_damage(&mut self, event: &mut EntityDamageEvent) {
        for plugin in &mut self.plugins {
            plugin.on_entity_damage(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_plugin_message(&mut self, event: &mut PluginMessageEvent) {
        for plugin in &mut self.plugins {
            plugin.on_plugin_message(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_teleport(&mut self, event: &mut PlayerTeleportEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_teleport(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_death(&mut self, event: &PlayerDeathEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_death(event);
        }
    }

    pub fn dispatch_player_respawn(&mut self, event: &mut PlayerRespawnEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_respawn(event);
        }
    }

    pub fn dispatch_player_drop_item(&mut self, event: &mut PlayerDropItemEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_drop_item(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_pickup_item(&mut self, event: &mut PlayerPickupItemEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_pickup_item(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_item_consume(&mut self, event: &mut PlayerItemConsumeEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_item_consume(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_game_mode_change(&mut self, event: &mut PlayerGameModeChangeEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_game_mode_change(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_toggle_sneak(&mut self, event: &mut PlayerToggleSneakEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_toggle_sneak(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_toggle_sprint(&mut self, event: &mut PlayerToggleSprintEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_toggle_sprint(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_toggle_flight(&mut self, event: &mut PlayerToggleFlightEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_toggle_flight(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_item_held(&mut self, event: &mut PlayerItemHeldEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_item_held(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_swap_hand_items(&mut self, event: &mut PlayerSwapHandItemsEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_swap_hand_items(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_advancement_done(&mut self, event: &PlayerAdvancementDoneEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_advancement_done(event);
        }
    }

    pub fn dispatch_player_kick(&mut self, event: &mut PlayerKickEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_kick(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_player_interact_entity(&mut self, event: &mut PlayerInteractEntityEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_interact_entity(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_block_damage(&mut self, event: &mut BlockDamageEvent) {
        for plugin in &mut self.plugins {
            plugin.on_block_damage(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_block_burn(&mut self, event: &mut BlockBurnEvent) {
        for plugin in &mut self.plugins {
            plugin.on_block_burn(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_block_ignite(&mut self, event: &mut BlockIgniteEvent) {
        for plugin in &mut self.plugins {
            plugin.on_block_ignite(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_block_explode(&mut self, event: &mut BlockExplodeEvent) {
        for plugin in &mut self.plugins {
            plugin.on_block_explode(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_sign_change(&mut self, event: &mut SignChangeEvent) {
        for plugin in &mut self.plugins {
            plugin.on_sign_change(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_entity_damage_by_entity(&mut self, event: &mut EntityDamageByEntityEvent) {
        for plugin in &mut self.plugins {
            plugin.on_entity_damage_by_entity(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_entity_death(&mut self, event: &EntityDeathEvent) {
        for plugin in &mut self.plugins {
            plugin.on_entity_death(event);
        }
    }

    pub fn dispatch_entity_spawn(&mut self, event: &mut EntitySpawnEvent) {
        for plugin in &mut self.plugins {
            plugin.on_entity_spawn(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_creature_spawn(&mut self, event: &mut CreatureSpawnEvent) {
        for plugin in &mut self.plugins {
            plugin.on_creature_spawn(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_item_spawn(&mut self, event: &mut ItemSpawnEvent) {
        for plugin in &mut self.plugins {
            plugin.on_item_spawn(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_entity_target(&mut self, event: &mut EntityTargetEvent) {
        for plugin in &mut self.plugins {
            plugin.on_entity_target(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_projectile_launch(&mut self, event: &mut ProjectileLaunchEvent) {
        for plugin in &mut self.plugins {
            plugin.on_projectile_launch(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_projectile_hit(&mut self, event: &mut ProjectileHitEvent) {
        for plugin in &mut self.plugins {
            plugin.on_projectile_hit(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_inventory_open(&mut self, event: &mut InventoryOpenEvent) {
        for plugin in &mut self.plugins {
            plugin.on_inventory_open(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_inventory_drag(&mut self, event: &mut InventoryDragEvent) {
        for plugin in &mut self.plugins {
            plugin.on_inventory_drag(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_craft_item(&mut self, event: &mut CraftItemEvent) {
        for plugin in &mut self.plugins {
            plugin.on_craft_item(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_world_load(&mut self, event: &WorldLoadEvent) {
        for plugin in &mut self.plugins {
            plugin.on_world_load(event);
        }
    }

    pub fn dispatch_chunk_load(&mut self, event: &ChunkLoadEvent) {
        for plugin in &mut self.plugins {
            plugin.on_chunk_load(event);
        }
    }

    pub fn dispatch_weather_change(&mut self, event: &mut WeatherChangeEvent) {
        for plugin in &mut self.plugins {
            plugin.on_weather_change(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_lightning_strike(&mut self, event: &mut LightningStrikeEvent) {
        for plugin in &mut self.plugins {
            plugin.on_lightning_strike(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_vehicle_enter(&mut self, event: &mut VehicleEnterEvent) {
        for plugin in &mut self.plugins {
            plugin.on_vehicle_enter(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_vehicle_exit(&mut self, event: &mut VehicleExitEvent) {
        for plugin in &mut self.plugins {
            plugin.on_vehicle_exit(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_server_command(&mut self, event: &mut ServerCommandEvent) {
        for plugin in &mut self.plugins {
            plugin.on_server_command(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn dispatch_server_list_ping(&mut self, event: &mut ServerListPingEvent) {
        for plugin in &mut self.plugins {
            plugin.on_server_list_ping(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn register_command(&mut self, cmd: Arc<dyn Command>) {
        let name = cmd.name().to_string();
        self.commands.insert(name.clone(), cmd.clone());
        if let Ok(mut reg) = commands_registry().write() {
            reg.insert(name, cmd);
        }
        mark_commands_changed();
    }

    pub fn tab_complete(
        &self,
        sender: &CommandSender,
        cmd_name: &str,
        args: &[&str],
    ) -> Vec<String> {
        if let Some(cmd) = self.commands.get(cmd_name) {
            cmd.tab_complete(sender, args)
        } else {
            Vec::new()
        }
    }

    pub fn set_permission_provider(&mut self, provider: Box<dyn PermissionProvider>) {
        self.permission_provider = Some(provider);
    }

    pub fn has_permission(&self, player: &PlayerRef, node: &str) -> bool {
        if let Some(provider) = &self.permission_provider {
            provider.has_permission(player, node)
        } else {
            false
        }
    }

    pub fn dispatch_player_command(&mut self, event: &mut PlayerCommandPreprocessEvent) {
        for plugin in &mut self.plugins {
            plugin.on_player_command(event);
            if event.cancelled {
                break;
            }
        }
    }

    pub fn execute_command(
        &self,
        sender: &CommandSender,
        command_line: &str,
        replies: &mut Vec<String>,
    ) -> bool {
        let parts: Vec<&str> = command_line
            .trim_start_matches('/')
            .split_whitespace()
            .collect();
        if parts.is_empty() {
            return false;
        }
        let cmd_name = parts[0];
        let args = &parts[1..];
        if let Some(cmd) = self.commands.get(cmd_name) {
            cmd.execute(sender, args, replies)
        } else {
            false
        }
    }
}

static GLOBAL_MANAGER: OnceLock<Mutex<PluginManager>> = OnceLock::new();

pub fn global_manager() -> &'static Mutex<PluginManager> {
    GLOBAL_MANAGER.get_or_init(|| Mutex::new(PluginManager::new()))
}

pub fn on_tick(tick: u64) {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let event = ServerTickEvent { tick };
            manager.dispatch_server_tick(&event);
        }
    }
}

pub fn on_server_init() {
    let _ = permission_manager();
    crate::wasm::loader::load_all_at_startup(std::path::Path::new(crate::wasm::DEFAULT_PLUGINS_DIR));
    let _ = crate::lua::loader::start_hot_reload_watcher("scripts", 500);
    if let Ok(mut manager) = global_manager().try_lock() {
        let event = ServerInitEvent;
        manager.dispatch_server_init(&event);
    }
}

pub fn on_player_login(uuid: u128, name: &str, cancelled: &mut bool, kick_message: &mut String) {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let player = PlayerRef::new(uuid, name.to_string());
            let mut event = PlayerLoginEvent::new(player);
            manager.dispatch_player_login(&mut event);
            if event.cancelled {
                *cancelled = true;
                if let Some(msg) = event.kick_message {
                    *kick_message = msg;
                }
            }
        }
    }
}

pub fn on_player_join(uuid: u128, name: &str) {
    {
        let lock = ONLINE_PLAYERS.get_or_init(|| RwLock::new(HashMap::new()));
        lock.write().unwrap().insert(uuid, name.to_string());
    }
    {
        let is_op = check_ops_json(uuid) || check_ops_json_by_name(name).is_some();
        let mgr = permission_manager().write().unwrap();
        let mut user = mgr.get_or_create_user(uuid, name);
        if is_op {
            user.is_op = true;
            mgr.set_user(user);
        }
    }
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let event = PlayerJoinEvent {
                player: quill_api::types::PlayerRef::new(uuid, name),
                join_message: None,
            };
            manager.dispatch_player_join(&event);
        }
    }
}

pub fn on_player_quit(uuid: u128, name: &str) {
    if let Some(lock) = ONLINE_PLAYERS.get() {
        lock.write().unwrap().remove(&uuid);
    }
    if let Some(lock) = PLAYER_ENTITY_IDS.get() {
        lock.write().unwrap().remove(&uuid);
    }
    if let Some(lock) = PLAYER_SNEAKING.get() {
        lock.write().unwrap().remove(&uuid);
    }
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let event = PlayerQuitEvent {
                player: quill_api::types::PlayerRef::new(uuid, name),
                quit_message: None,
            };
            manager.dispatch_player_quit(&event);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatDispatchResult {
    Cancelled,
    Formatted(String),
    Default,
}

pub fn on_player_chat(uuid: u128, name: &str, message: &str) -> ChatDispatchResult {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = PlayerChatEvent::new(
                quill_api::types::PlayerRef::new(uuid, name),
                message,
            );
            manager.dispatch_player_chat(&mut event);
            if event.cancelled {
                return ChatDispatchResult::Cancelled;
            }
            if let Some(fmt) = event.formatted {
                return ChatDispatchResult::Formatted(fmt);
            }
        }
    }
    ChatDispatchResult::Default
}

pub fn on_block_break(uuid: u128, name: &str, x: i32, y: i32, z: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = BlockBreakEvent {
                player: quill_api::types::PlayerRef::new(uuid, name),
                pos: quill_api::types::BlockPos::new(x, y, z),
                cancelled: false,
            };
            manager.dispatch_block_break(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn on_block_place(uuid: u128, name: &str, x: i32, y: i32, z: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = BlockPlaceEvent {
                player: quill_api::types::PlayerRef::new(uuid, name),
                pos: quill_api::types::BlockPos::new(x, y, z),
                cancelled: false,
            };
            manager.dispatch_block_place(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn has_permission_named(uuid: u128, _name: &str, node: &str) -> bool {
    has_permission(uuid, node)
}

pub fn on_player_command(
    uuid: u128,
    name: &str,
    command: &str,
    replies: &mut Vec<String>,
) -> bool {
    let player = PlayerRef::new(uuid, name);
    let mut event = PlayerCommandPreprocessEvent {
        player: player.clone(),
        command: command.to_string(),
        cancelled: false,
    };
    if let Ok(mut manager) = global_manager().try_lock() {
        manager.dispatch_player_command(&mut event);
    }
    if event.cancelled {
        return true;
    }

    let parts: Vec<&str> = command
        .trim_start_matches('/')
        .split_whitespace()
        .collect();
    if parts.is_empty() {
        return false;
    }
    let cmd_name = parts[0];
    let args = &parts[1..];

    let cmd = {
        let Ok(registry) = commands_registry().read() else {
            return false;
        };
        registry.get(cmd_name).cloned().or_else(|| {
            registry.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(cmd_name))
                .map(|(_, v)| v.clone())
        })
    };

    if let Some(cmd) = cmd {
        if let Some(perm) = cmd.permission() {
            if !has_permission(uuid, perm) {
                let msg = cmd.permission_message().unwrap_or(
                    "<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>» <red>Nincs jogosultságod a parancs használatához!</red>"
                );
                replies.push(msg.to_string());
                return true;
            }
        }

        let sender = CommandSender::Player(player);
        let mut local_replies = Vec::new();

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cmd.execute(&sender, args, &mut local_replies)
        }));

        match result {
            Ok(_handled) => {
                replies.extend(local_replies);
                true
            }
            Err(err) => {
                let msg = if let Some(s) = err.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = err.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "ismeretlen hiba".to_string()
                };
                log::error!("[Quill] Command '/{cmd_name}' panicked during execution: {msg}");
                replies.push(format!("<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>» <red>Hiba történt a parancs futtatásakor: {msg}</red>"));
                true
            }
        }
    } else {
        false
    }
}

pub fn on_console_command(
    command: &str,
    replies: &mut Vec<String>,
) -> bool {
    let clean = command.trim().trim_start_matches('/');
    let parts: Vec<&str> = clean.split_whitespace().collect();
    if parts.is_empty() {
        return false;
    }
    let cmd_name = parts[0];
    let args = &parts[1..];

    let cmd = {
        let Ok(registry) = commands_registry().read() else {
            return false;
        };
        registry.get(cmd_name).cloned().or_else(|| {
            registry.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(cmd_name))
                .map(|(_, v)| v.clone())
        })
    };

    if let Some(cmd) = cmd {
        let sender = CommandSender::Console;
        let mut local_replies = Vec::new();

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cmd.execute(&sender, args, &mut local_replies)
        }));

        match result {
            Ok(_handled) => {
                replies.extend(local_replies);
                true
            }
            Err(err) => {
                let msg = if let Some(s) = err.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = err.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "ismeretlen hiba".to_string()
                };
                log::error!("[Quill] Console command '/{cmd_name}' panicked during execution: {msg}");
                replies.push(format!("<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>» <red>Hiba történt a parancs futtatásakor: {msg}</red>"));
                true
            }
        }
    } else {
        false
    }
}

pub fn on_player_move(uuid: u128, name: &str, from: [f64; 3], to: [f64; 3]) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = PlayerMoveEvent {
                player: PlayerRef::new(uuid, name),
                from,
                to,
                cancelled: false,
            };
            manager.dispatch_player_move(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn filter_outbound_packet(uuid: u128, packet_id: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = PacketSendEvent {
                player_uuid: uuid,
                packet_id,
                cancelled: false,
            };
            manager.dispatch_packet_send(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn filter_inbound_packet(uuid: u128, packet_id: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = PacketReceiveEvent {
                player_uuid: uuid,
                packet_id,
                cancelled: false,
            };
            manager.dispatch_packet_receive(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn on_inventory_click(
    uuid: u128,
    name: &str,
    container_id: i32,
    slot: i16,
    button: i8,
    click_type: i32,
) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = InventoryClickEvent {
                player: PlayerRef::new(uuid, name),
                container_id,
                slot,
                button,
                click_type,
                cancelled: false,
            };
            manager.dispatch_inventory_click(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn on_inventory_close(uuid: u128, name: &str, container_id: i32) {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let event = InventoryCloseEvent {
                player: PlayerRef::new(uuid, name),
                container_id,
            };
            manager.dispatch_inventory_close(&event);
        }
    }
}

pub fn on_player_interact(
    uuid: u128,
    name: &str,
    action: InteractAction,
    hand: i32,
    item: Option<String>,
    target_entity: Option<i32>,
    block: Option<[i32; 3]>,
) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = PlayerInteractEvent {
                player: PlayerRef::new(uuid, name),
                action,
                hand,
                item,
                target_entity_id: target_entity,
                target_block: block.map(|b| quill_api::types::BlockPos::new(b[0], b[1], b[2])),
                cancelled: false,
            };
            manager.dispatch_player_interact(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn on_entity_attack(uuid: u128, name: &str, target_entity_id: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = EntityDamageEvent {
                target_entity_id,
                attacker_player: Some(PlayerRef::new(uuid, name)),
                damage: 1.0,
                cancelled: false,
            };
            manager.dispatch_entity_damage(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn on_plugin_message(uuid: u128, name: &str, channel: &str, data: &[u8]) -> bool {
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() > 0 {
            let mut event = PluginMessageEvent {
                player: PlayerRef::new(uuid, name),
                channel: channel.to_string(),
                data: data.to_vec(),
                cancelled: false,
            };
            manager.dispatch_plugin_message(&mut event);
            return event.cancelled;
        }
    }
    false
}

pub fn tab_complete(
    player_uuid: u128,
    player_name: &str,
    cmd_name: &str,
    args: &[String],
) -> Vec<String> {
    let cmd = {
        let Ok(registry) = commands_registry().read() else {
            return Vec::new();
        };
        registry.get(cmd_name).cloned()
    };
    if let Some(cmd) = cmd {
        if let Some(perm) = cmd.permission() {
            if !has_permission(player_uuid, perm) {
                return Vec::new();
            }
        }
        let sender = CommandSender::Player(PlayerRef::new(player_uuid, player_name));
        let str_args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        cmd.tab_complete(&sender, &str_args)
    } else {
        Vec::new()
    }
}

pub fn unload_plugin(name: &str) -> bool {
    log::info!("[Quill] /plugin unload: Kísérlet a(z) '{name}' eltávolítására...");
    if let Ok(mut mgr) = global_manager().lock() {
        let ok = mgr.unload_plugin(name);
        if ok {
            log::info!("[Quill] /plugin unload: '{name}' sikeresen leállítva.");
        } else {
            log::warn!("[Quill] /plugin unload: '{name}' nem található az aktív pluginok között.");
        }
        ok
    } else {
        log::error!("[Quill] /plugin unload: Nem sikerült elérni a plugin menedzsert.");
        false
    }
}

pub fn load_plugin(name: &str) -> Result<String, String> {
    log::info!("[Quill] /plugin load: Keresés erre: '{name}'...");
    let clean = name.trim_end_matches(".script");
    let stem = clean.trim_end_matches(".lua").trim_end_matches(".wasm");

    // Check scripts/ (both standalone files and directory scripts)
    let script_candidates = [
        std::path::PathBuf::from("scripts").join(clean),
        std::path::PathBuf::from("scripts").join(format!("{stem}.lua")),
        std::path::PathBuf::from("scripts").join(clean).join("init.lua"),
        std::path::PathBuf::from("scripts").join(clean).join("main.lua"),
        std::path::PathBuf::from("scripts").join(stem).join("init.lua"),
        std::path::PathBuf::from("scripts").join(stem).join("main.lua"),
    ];
    for p in &script_candidates {
        let (file_to_load, plugin_name) = if p.is_dir() {
            let init = p.join("init.lua");
            let main = p.join("main.lua");
            let target = if init.is_file() {
                Some(init)
            } else if main.is_file() {
                Some(main)
            } else {
                None
            };
            let dir_stem = p.file_name().and_then(|s| s.to_str()).unwrap_or(stem).to_string();
            (target, dir_stem)
        } else if p.is_file() {
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if fname == "init.lua" || fname == "main.lua" {
                let parent_stem = p.parent().and_then(|dir| dir.file_name()).and_then(|s| s.to_str()).unwrap_or(stem).to_string();
                (Some(p.clone()), parent_stem)
            } else {
                let file_stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(stem).to_string();
                (Some(p.clone()), file_stem)
            }
        } else {
            (None, stem.to_string())
        };

        if let Some(target_file) = file_to_load {
            log::info!("[Quill] /plugin load: Talált script: {}", target_file.display());
            let content = std::fs::read_to_string(&target_file)
                .map_err(|e| format!("Script olvasási hiba: {e}"))?;
            let inst = crate::lua::LuaPluginInstance::from_source_with_dir(&plugin_name, &content, target_file.parent())
                .map_err(|e| format!("Lua fordítási hiba: {e}"))?;
            if let Ok(mut mgr) = global_manager().lock() {
                mgr.reload_plugin(Box::new(inst));
                log::info!("[Quill] /plugin load: '{plugin_name}' sikeresen aktiválva!");
                return Ok(format!("{plugin_name}.script"));
            } else {
                return Err("Nem sikerült elérni a plugin menedzsert".into());
            }
        }
    }

    // Check plugins/
    let wasm_candidates = [
        std::path::PathBuf::from(crate::wasm::DEFAULT_PLUGINS_DIR).join(clean),
        std::path::PathBuf::from(crate::wasm::DEFAULT_PLUGINS_DIR).join(format!("{stem}.wasm")),
    ];
    for p in &wasm_candidates {
        if p.exists() && p.is_file() {
            log::info!("[Quill] /plugin load: Talált plugin: {}", p.display());
            let bytes = std::fs::read(p)
                .map_err(|e| format!("Plugin olvasási hiba: {e}"))?;
            let toml_path = p.with_extension("toml");
            let manifest = if toml_path.exists() {
                std::fs::read_to_string(&toml_path)
                    .ok()
                    .and_then(|c| crate::wasm::PluginManifest::from_toml(&c).ok())
                    .unwrap_or_else(|| crate::wasm::PluginManifest {
                        name: stem.to_string(),
                        version: "0.1.0".to_string(),
                        author: None,
                        description: None,
                        depends: Vec::new(),
                        soft_depends: Vec::new(),
                        commands: Vec::new(),
                    })
            } else {
                crate::wasm::PluginManifest {
                    name: stem.to_string(),
                    version: "0.1.0".to_string(),
                    author: None,
                    description: None,
                    depends: Vec::new(),
                    soft_depends: Vec::new(),
                    commands: Vec::new(),
                }
            };
            let inst = crate::wasm::WasmPluginInstance::load(manifest, &bytes)
                .map_err(|e| format!("WASM betöltési hiba: {e}"))?;
            let plugin_name = inst.metadata().name;
            if let Ok(mut mgr) = global_manager().lock() {
                mgr.reload_plugin(Box::new(inst));
                log::info!("[Quill] /plugin load: '{plugin_name}' sikeresen aktiválva!");
                return Ok(plugin_name);
            } else {
                return Err("Nem sikerült elérni a plugin menedzsert".into());
            }
        }
    }

    let err = format!("'{name}' nem található a scripts/ vagy plugins/ mappában.");
    log::warn!("[Quill] /plugin load: {err}");
    Err(err)
}

pub fn reload_all() -> (usize, usize) {
    log::info!("[Quill] /plugin reload: Összes script és plugin újratöltése...");
    let scripts = crate::lua::load_scripts_from_dir("scripts");
    let script_count = scripts.len();
    if let Ok(mut mgr) = global_manager().lock() {
        for s in scripts {
            mgr.reload_plugin(Box::new(s));
        }
    }
    crate::wasm::loader::load_all_at_startup(std::path::Path::new(crate::wasm::DEFAULT_PLUGINS_DIR));
    let total = cached_plugin_count();
    log::info!("[Quill] /plugin reload: Újratöltés kész ({total} aktív, ebből {script_count} script).");
    (script_count, total)
}
