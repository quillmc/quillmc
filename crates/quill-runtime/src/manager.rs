use quill_api::command::{Command, CommandArg, CommandArgValue, CommandSender};
use quill_api::event::*;
use quill_api::permission::{PermissionManager, PermissionProvider};
use quill_api::plugin::Plugin;
use quill_api::types::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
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
static SHARED_STORE: OnceLock<RwLock<HashMap<String, SharedValue>>> = OnceLock::new();
static ACTIVE_EVENT: OnceLock<Mutex<EventContext>> = OnceLock::new();
static PLUGIN_PRIORITIES: OnceLock<RwLock<HashMap<(String, String), EventPriority>>> =
    OnceLock::new();
static LOADED_WORLDS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static PACKET_DATA_OVERRIDE: OnceLock<Mutex<Option<Vec<u8>>>> = OnceLock::new();
static PLUGIN_CALL_DEADLINE_MS: AtomicU64 = AtomicU64::new(0);

pub const PLUGIN_CALL_TIMEOUT_MS: u64 = 50;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn begin_plugin_call() {
    PLUGIN_CALL_DEADLINE_MS.store(
        now_ms().saturating_add(PLUGIN_CALL_TIMEOUT_MS),
        Ordering::Relaxed,
    );
    crate::virtual_queue::push_current_plugin("");
}

pub fn begin_plugin_call_for(name: &str) {
    PLUGIN_CALL_DEADLINE_MS.store(
        now_ms().saturating_add(PLUGIN_CALL_TIMEOUT_MS),
        Ordering::Relaxed,
    );
    crate::virtual_queue::push_current_plugin(name);
}

pub fn end_plugin_call() {
    crate::virtual_queue::pop_current_plugin();
    PLUGIN_CALL_DEADLINE_MS.store(0, Ordering::Relaxed);
}

pub fn plugin_call_deadline_exceeded() -> bool {
    let deadline = PLUGIN_CALL_DEADLINE_MS.load(Ordering::Relaxed);
    deadline != 0 && now_ms() > deadline
}

fn loaded_worlds() -> &'static Mutex<HashSet<String>> {
    LOADED_WORLDS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub fn shared_store() -> &'static RwLock<HashMap<String, SharedValue>> {
    SHARED_STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn shared_set_str(key: impl Into<String>, value: impl Into<String>) {
    if let Ok(mut store) = shared_store().write() {
        store.insert(key.into(), SharedValue::Str(value.into()));
    }
}

pub fn shared_get_str(key: &str) -> Option<String> {
    if let Ok(store) = shared_store().read()
        && let Some(SharedValue::Str(s)) = store.get(key)
    {
        return Some(s.clone());
    }
    None
}

pub fn shared_set_i64(key: impl Into<String>, value: i64) {
    if let Ok(mut store) = shared_store().write() {
        store.insert(key.into(), SharedValue::Int(value));
    }
}

pub fn shared_get_i64(key: &str) -> Option<i64> {
    if let Ok(store) = shared_store().read()
        && let Some(SharedValue::Int(v)) = store.get(key)
    {
        return Some(*v);
    }
    None
}

pub fn shared_set_f64(key: impl Into<String>, value: f64) {
    if let Ok(mut store) = shared_store().write() {
        store.insert(key.into(), SharedValue::Float(value));
    }
}

pub fn shared_get_f64(key: &str) -> Option<f64> {
    if let Ok(store) = shared_store().read()
        && let Some(SharedValue::Float(v)) = store.get(key)
    {
        return Some(*v);
    }
    None
}

pub fn shared_set_bool(key: impl Into<String>, value: bool) {
    if let Ok(mut store) = shared_store().write() {
        store.insert(key.into(), SharedValue::Bool(value));
    }
}

pub fn shared_get_bool(key: &str) -> Option<bool> {
    if let Ok(store) = shared_store().read()
        && let Some(SharedValue::Bool(v)) = store.get(key)
    {
        return Some(*v);
    }
    None
}

pub fn shared_delete(key: &str) -> bool {
    if let Ok(mut store) = shared_store().write() {
        return store.remove(key).is_some();
    }
    false
}

pub fn active_event_context() -> &'static Mutex<EventContext> {
    ACTIVE_EVENT.get_or_init(|| Mutex::new(EventContext::new()))
}

pub fn set_plugin_event_priority(plugin: &str, event: &str, priority: EventPriority) {
    let lock = PLUGIN_PRIORITIES.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut map) = lock.write() {
        map.insert((plugin.to_ascii_lowercase(), event.to_string()), priority);
    }
}

pub fn get_plugin_event_priority(plugin: &str, event: &str) -> EventPriority {
    if let Some(lock) = PLUGIN_PRIORITIES.get()
        && let Ok(map) = lock.read()
        && let Some(&p) = map.get(&(plugin.to_ascii_lowercase(), event.to_string()))
    {
        return p;
    }
    EventPriority::Normal
}

pub fn register_player_entity_id(uuid: u128, entity_id: i32) {
    let lock = PLAYER_ENTITY_IDS.get_or_init(|| RwLock::new(HashMap::new()));
    lock.write().unwrap().insert(uuid, entity_id);
}

pub fn get_player_entity_id(uuid: u128) -> Option<i32> {
    if let Some(lock) = PLAYER_ENTITY_IDS.get()
        && let Ok(map) = lock.read()
    {
        return map.get(&uuid).copied();
    }
    None
}

pub fn set_player_sneaking(uuid: u128, sneaking: bool) {
    let lock = PLAYER_SNEAKING.get_or_init(|| RwLock::new(HashMap::new()));
    lock.write().unwrap().insert(uuid, sneaking);
}

pub fn is_player_sneaking(uuid: u128) -> bool {
    if let Some(lock) = PLAYER_SNEAKING.get()
        && let Ok(map) = lock.read()
    {
        return map.get(&uuid).copied().unwrap_or(false);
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
                if let Ok(entry_uuid) = u128::from_str_radix(&clean, 16)
                    && entry_uuid == uuid
                {
                    let level = item.get("level").and_then(|v| v.as_u64()).unwrap_or(0);
                    if level >= 1 {
                        return true;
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
            if let Some(entry_name) = item.get("name").and_then(|v| v.as_str())
                && entry_name.eq_ignore_ascii_case(name)
            {
                let level = item.get("level").and_then(|v| v.as_u64()).unwrap_or(0);
                if level >= 1
                    && let Some(uuid_str) = item.get("uuid").and_then(|v| v.as_str())
                {
                    let clean = uuid_str.replace('-', "");
                    if let Ok(entry_uuid) = u128::from_str_radix(&clean, 16) {
                        return Some((entry_uuid, entry_name.to_string()));
                    }
                }
            }
        }
    }
    None
}

pub fn find_player_by_name(name: &str) -> Option<(u128, String)> {
    if let Some(lock) = ONLINE_PLAYERS.get()
        && let Ok(players) = lock.read()
    {
        for (uuid, pname) in players.iter() {
            if pname.eq_ignore_ascii_case(name) {
                return Some((*uuid, pname.clone()));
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
    if let Some(lock) = ONLINE_PLAYERS.get()
        && let Ok(players) = lock.read()
        && let Some(name) = players.get(&uuid)
    {
        return Some(name.clone());
    }
    if let Some(user) = permission_manager().read().unwrap().get_user(uuid) {
        return Some(user.username);
    }
    None
}

pub fn get_online_player_names() -> Vec<String> {
    let mut names = Vec::new();
    if let Some(lock) = ONLINE_PLAYERS.get()
        && let Ok(players) = lock.read()
    {
        for name in players.values() {
            names.push(name.clone());
        }
    }
    names.sort();
    names
}

pub fn get_all_player_names() -> Vec<String> {
    let mut names = HashSet::new();
    if let Some(lock) = ONLINE_PLAYERS.get()
        && let Ok(players) = lock.read()
    {
        for name in players.values() {
            names.insert(name.clone());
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
        if path.exists()
            && let Ok(content) = std::fs::read_to_string(path)
            && let Ok(json) = serde_json::from_str::<serde_json::Value>(&content)
            && let Some(arr) = json.as_array()
        {
            for item in arr {
                if let Some(n) = item.get("name").and_then(|v| v.as_str()) {
                    names.insert(n.to_string());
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
    permission_manager()
        .read()
        .unwrap()
        .get_user_permissions(uuid)
}

pub fn get_group_permissions(grp: &str) -> Vec<String> {
    permission_manager()
        .read()
        .unwrap()
        .get_group_permissions(grp)
}

static CHAT_FORMAT: OnceLock<RwLock<String>> = OnceLock::new();

pub fn get_chat_format() -> String {
    let lock = CHAT_FORMAT.get_or_init(|| {
        RwLock::new("{prefix}{name}{suffix} <dark_gray>» <white>{message}".to_string())
    });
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
    if let Some(lock) = GLOBAL_PERMISSION_HOOK.get()
        && let Ok(guard) = lock.read()
        && let Some(hook) = guard.as_ref()
        && let Some(res) = hook(player_uuid, node)
    {
        return res;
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

    permission_manager()
        .read()
        .unwrap()
        .has_permission(player_uuid, node)
}

pub fn save_permissions() -> Result<(), std::io::Error> {
    permission_manager()
        .read()
        .unwrap()
        .save_to_file(PERMISSIONS_FILE)
}

pub fn reload_permissions() -> Result<(), std::io::Error> {
    permission_manager()
        .write()
        .unwrap()
        .load_from_file(PERMISSIONS_FILE)
}

pub fn load_permissions() -> Result<(), std::io::Error> {
    reload_permissions()
}

pub fn set_user_permission(uuid: u128, username: &str, node: &str, value: bool) {
    let mgr = permission_manager().read().unwrap();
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
    if let Some(lock) = TRANSIENT_OPS.get()
        && let Ok(guard) = lock.read()
        && guard.contains(&uuid)
    {
        return true;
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
    let mgr = permission_manager().read().unwrap();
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
    permission_manager()
        .read()
        .unwrap()
        .find_user_by_name(username)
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
    permission_manager()
        .read()
        .unwrap()
        .get_group(group)
        .and_then(|g| g.prefix)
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
    permission_manager()
        .read()
        .unwrap()
        .get_group(group)
        .and_then(|g| g.suffix)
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
    permission_manager()
        .read()
        .unwrap()
        .get_group(group)
        .map(|g| g.weight)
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
    let mut names = vec![cmd.name().to_string()];
    for alias in cmd.aliases() {
        let alias = alias.trim().trim_start_matches('/');
        if !alias.is_empty() && !names.iter().any(|name| name == alias) {
            names.push(alias.to_string());
        }
    }
    if let Ok(mut reg) = commands_registry().write() {
        for name in &names {
            reg.insert(name.clone(), cmd.clone());
        }
    }
    if let Ok(mut map) = plugin_commands_map().write() {
        let list = map.entry(plugin_name.to_string()).or_default();
        for name in names {
            if !list.contains(&name) {
                list.push(name);
            }
        }
    }
    mark_commands_changed();
}

pub fn register_command_alias(plugin_name: &str, command_name: &str, alias: &str) -> bool {
    let alias = alias.trim().trim_start_matches('/');
    if alias.is_empty() {
        return false;
    }
    let Some(cmd) = commands_registry()
        .read()
        .ok()
        .and_then(|registry| registry.get(command_name).cloned())
    else {
        return false;
    };
    if let Ok(mut registry) = commands_registry().write() {
        registry.insert(alias.to_string(), cmd);
    }
    if let Ok(mut map) = plugin_commands_map().write() {
        let list = map.entry(plugin_name.to_string()).or_default();
        if !list.iter().any(|name| name == alias) {
            list.push(alias.to_string());
        }
    }
    mark_commands_changed();
    true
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
        map.insert(
            "quill".into(),
            Arc::new(crate::builtin_commands::QuillCommand),
        );
        map.insert(
            "plugins".into(),
            Arc::new(crate::builtin_commands::PluginsCommand),
        );
        map.insert(
            "plugin".into(),
            Arc::new(crate::builtin_commands::PluginCommand),
        );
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
    cached_plugin_infos().into_iter().map(|p| p.name).collect()
}

pub fn cached_plugin_count() -> usize {
    plugins_cache().read().map(|l| l.len()).unwrap_or(0)
}

pub fn registered_command_names_for(player_uuid: Option<u128>) -> Vec<String> {
    let Ok(registry) = commands_registry().read() else {
        return Vec::new();
    };
    let mut names: Vec<String> = registry
        .iter()
        .filter(|(_, cmd)| {
            if let Some(uuid) = player_uuid
                && let Some(perm) = cmd.permission()
            {
                return has_permission(uuid, perm);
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
        while let Some(idx) = self
            .plugins
            .iter()
            .position(|p| p.metadata().name.eq_ignore_ascii_case(&meta.name))
        {
            let mut old = self.plugins.remove(idx);
            log::info!("Replacing existing Quill plugin: {}", meta.name);
            begin_plugin_call_for(&meta.name);
            old.on_disable();
            end_plugin_call();
            unregister_plugin_commands(&meta.name);
        }
        log::info!("Enabling Quill plugin: {} v{}", meta.name, meta.version);
        begin_plugin_call_for(&meta.name);
        plugin.on_enable();
        end_plugin_call();
        self.plugins.push(plugin);
        sync_plugin_cache(&self.plugins);
        dispatch_raw_locked(
            self,
            "PluginEnable",
            &serde_json::json!({ "name": meta.name }).to_string(),
        );
    }

    pub fn reload_plugin(&mut self, mut new_plugin: Box<dyn Plugin>) {
        let name = new_plugin.metadata().name;
        unregister_plugin_commands(&name);
        while let Some(idx) = self
            .plugins
            .iter()
            .position(|p| p.metadata().name.eq_ignore_ascii_case(&name))
        {
            let mut old = self.plugins.remove(idx);
            log::info!("Hot-reloading Quill plugin: {name}");
            begin_plugin_call_for(&name);
            old.on_disable();
            end_plugin_call();
        }
        begin_plugin_call_for(&name);
        new_plugin.on_enable();
        end_plugin_call();
        self.plugins.push(new_plugin);
        sync_plugin_cache(&self.plugins);
        dispatch_raw_locked(
            self,
            "PluginEnable",
            &serde_json::json!({ "name": name }).to_string(),
        );
    }

    pub fn unload_plugin(&mut self, name: &str) -> bool {
        let clean = name
            .trim_end_matches(".script")
            .trim_end_matches(".lua")
            .trim_end_matches(".wasm");
        if let Some(idx) = self
            .plugins
            .iter()
            .position(|p| p.metadata().name.eq_ignore_ascii_case(clean))
        {
            let mut plugin = self.plugins.remove(idx);
            let plugin_name = plugin.metadata().name;
            log::info!("Unloading Quill plugin: {}", plugin_name);
            begin_plugin_call_for(&plugin_name);
            plugin.on_disable();
            end_plugin_call();
            unregister_plugin_commands(&plugin_name);
            sync_plugin_cache(&self.plugins);
            dispatch_raw_locked(
                self,
                "PluginDisable",
                &serde_json::json!({ "name": plugin_name }).to_string(),
            );
            true
        } else {
            false
        }
    }

    pub fn disable_all(&mut self) {
        for plugin in self.plugins.iter_mut().rev() {
            let meta = plugin.metadata();
            log::info!("Disabling Quill plugin: {}", meta.name);
            begin_plugin_call_for(&meta.name);
            plugin.on_disable();
            end_plugin_call();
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

    fn sorted_plugin_indices(&self, event_name: &str) -> Vec<(usize, EventPriority)> {
        let mut order: Vec<(usize, EventPriority)> = self
            .plugins
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let name = p.metadata().name;
                let global = get_plugin_event_priority(&name, event_name);
                let priority = if global != EventPriority::Normal {
                    global
                } else {
                    p.event_priority(event_name)
                };
                (i, priority)
            })
            .collect();
        order.sort_by_key(|&(i, p)| (p, i));
        order
    }

    fn dispatch_ordered(&mut self, event_name: &str, mut call: impl FnMut(&mut dyn Plugin)) {
        for (idx, priority) in self.sorted_plugin_indices(event_name) {
            let plugin_name = self.plugins[idx].metadata().name.clone();
            if priority.is_monitor() {
                let snapshot = active_event_context().lock().ok().map(|g| g.clone());
                begin_plugin_call_for(&plugin_name);
                call(self.plugins[idx].as_mut());
                end_plugin_call();
                if let (Some(snap), Ok(mut ctx)) = (snapshot, active_event_context().lock()) {
                    *ctx = snap;
                }
            } else {
                begin_plugin_call_for(&plugin_name);
                call(self.plugins[idx].as_mut());
                end_plugin_call();
            }
        }
    }

    fn dispatch_ordered_stoppable<E: Event + Cancellable + Clone>(
        &mut self,
        event: &mut E,
        mut call: impl FnMut(&mut dyn Plugin, &mut E),
    ) {
        let order = self.sorted_plugin_indices(event.name());
        for (idx, priority) in order {
            let plugin_name = self.plugins[idx].metadata().name.clone();
            if !priority.is_monitor() && event.is_cancelled() {
                continue;
            }
            if priority.is_monitor() {
                let mut observed = event.clone();
                begin_plugin_call_for(&plugin_name);
                call(self.plugins[idx].as_mut(), &mut observed);
                end_plugin_call();
            } else {
                begin_plugin_call_for(&plugin_name);
                call(self.plugins[idx].as_mut(), event);
                end_plugin_call();
            }
        }
    }

    fn dispatch_cancellable<E: Event + Cancellable + Clone>(
        &mut self,
        event: &mut E,
        mut seed_ctx: impl FnMut(&E, &mut EventContext),
        mut sync_from_ctx: impl FnMut(&mut E, &EventContext, &EventContext),
        mut call: impl FnMut(&mut dyn Plugin, &mut E),
    ) {
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
            seed_ctx(event, &mut ctx);
        }
        for (idx, priority) in self.sorted_plugin_indices(event.name()) {
            let plugin_name = self.plugins[idx].metadata().name.clone();
            if !priority.is_monitor() && event.is_cancelled() {
                continue;
            }
            if priority.is_monitor() {
                let snapshot = active_event_context().lock().ok().map(|g| g.clone());
                let mut observed = event.clone();
                begin_plugin_call_for(&plugin_name);
                call(self.plugins[idx].as_mut(), &mut observed);
                end_plugin_call();
                if let (Some(snap), Ok(mut ctx)) = (snapshot, active_event_context().lock()) {
                    *ctx = snap;
                }
            } else {
                let prev_ctx = active_event_context()
                    .lock()
                    .ok()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                begin_plugin_call_for(&plugin_name);
                call(self.plugins[idx].as_mut(), event);
                end_plugin_call();
                if let Ok(mut ctx) = active_event_context().lock() {
                    sync_from_ctx(event, &prev_ctx, &ctx);
                    if ctx.get_bool("cancelled") != prev_ctx.get_bool("cancelled")
                        && let Some(c) = ctx.get_bool("cancelled")
                    {
                        event.set_cancelled(c);
                    }
                    seed_ctx(event, &mut ctx);
                }
            }
        }
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
        }
    }

    pub fn dispatch_server_init(&mut self, event: &ServerInitEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_server_init(event));
    }

    pub fn dispatch_server_tick(&mut self, event: &ServerTickEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_server_tick(event));
    }

    pub fn dispatch_player_login(&mut self, event: &mut PlayerLoginEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                if let Some(msg) = &e.kick_message {
                    ctx.set_str("kick_message", msg.clone());
                }
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_str("kick_message") != prev.get_str("kick_message")
                    && let Some(msg) = ctx.get_str("kick_message")
                {
                    e.kick_message = Some(msg.to_string());
                }
            },
            |p, e| p.on_player_login(e),
        );
    }

    pub fn dispatch_player_join(&mut self, event: &PlayerJoinEvent) {
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
            ctx.set_str("player_name", event.player.name.clone());
            if let Some(msg) = &event.join_message {
                ctx.set_str("join_message", msg.clone());
            }
        }
        self.dispatch_ordered(event.name(), |p| p.on_player_join(event));
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
        }
    }

    pub fn dispatch_player_quit(&mut self, event: &PlayerQuitEvent) {
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
            ctx.set_str("player_name", event.player.name.clone());
            if let Some(msg) = &event.quit_message {
                ctx.set_str("quit_message", msg.clone());
            }
        }
        self.dispatch_ordered(event.name(), |p| p.on_player_quit(event));
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
        }
    }

    pub fn dispatch_player_chat(&mut self, event: &mut PlayerChatEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_str("message", e.message.clone());
                if let Some(fmt) = &e.formatted {
                    ctx.set_str("formatted", fmt.clone());
                }
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_str("message") != prev.get_str("message")
                    && let Some(msg) = ctx.get_str("message")
                {
                    e.message = msg.to_string();
                }
                if ctx.get_str("formatted") != prev.get_str("formatted")
                    && let Some(fmt) = ctx.get_str("formatted")
                {
                    e.formatted = Some(fmt.to_string());
                }
            },
            |p, e| p.on_player_chat(e),
        );
    }

    pub fn dispatch_block_break(&mut self, event: &mut BlockBreakEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_i64("x", i64::from(e.pos.x));
                ctx.set_i64("y", i64::from(e.pos.y));
                ctx.set_i64("z", i64::from(e.pos.z));
                ctx.set_i64("block_state_id", i64::from(e.block_state_id));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_block_break(e),
        );
    }

    pub fn dispatch_block_place(&mut self, event: &mut BlockPlaceEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_i64("x", i64::from(e.pos.x));
                ctx.set_i64("y", i64::from(e.pos.y));
                ctx.set_i64("z", i64::from(e.pos.z));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_block_place(e),
        );
    }

    pub fn dispatch_player_move(&mut self, event: &mut PlayerMoveEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_f64("to_x", e.to[0]);
                ctx.set_f64("to_y", e.to[1]);
                ctx.set_f64("to_z", e.to[2]);
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_f64("to_x") != prev.get_f64("to_x")
                    && let Some(x) = ctx.get_f64("to_x")
                {
                    e.to[0] = x;
                }
                if ctx.get_f64("to_y") != prev.get_f64("to_y")
                    && let Some(y) = ctx.get_f64("to_y")
                {
                    e.to[1] = y;
                }
                if ctx.get_f64("to_z") != prev.get_f64("to_z")
                    && let Some(z) = ctx.get_f64("to_z")
                {
                    e.to[2] = z;
                }
            },
            |p, e| p.on_player_move(e),
        );
    }

    pub fn dispatch_packet_send(&mut self, event: &mut PacketSendEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_packet_send(e));
    }

    pub fn dispatch_packet_receive(&mut self, event: &mut PacketReceiveEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_packet_receive(e),
        );
    }

    pub fn dispatch_inventory_click(&mut self, event: &mut InventoryClickEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_i64("container_id", i64::from(e.container_id));
                ctx.set_i64("slot", i64::from(e.slot));
                ctx.set_i64("button", i64::from(e.button));
                ctx.set_i64("click_type", i64::from(e.click_type));
                ctx.set_str("cursor", item_json(e.cursor.as_ref()));
                ctx.set_str("current_item", item_json(e.current_item.as_ref()));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_str("cursor") != prev.get_str("cursor") {
                    e.cursor = ctx.get_str("cursor").and_then(item_from_json);
                }
                if ctx.get_str("current_item") != prev.get_str("current_item") {
                    e.current_item = ctx.get_str("current_item").and_then(item_from_json);
                }
            },
            |p, e| p.on_inventory_click(e),
        );
    }

    pub fn dispatch_inventory_close(&mut self, event: &InventoryCloseEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_inventory_close(event));
    }

    pub fn dispatch_player_interact(&mut self, event: &mut PlayerInteractEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_player_interact(e),
        );
    }

    pub fn dispatch_player_bucket_empty(&mut self, event: &mut PlayerBucketEmptyEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_str("fluid", e.fluid.clone());
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_str("fluid") != prev.get_str("fluid")
                    && let Some(fluid) = ctx.get_str("fluid")
                {
                    e.fluid = fluid.to_string();
                }
            },
            |p, e| p.on_player_bucket_empty(e),
        );
    }

    pub fn dispatch_player_bucket_fill(&mut self, event: &mut PlayerBucketFillEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_str("item", e.item.clone());
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_player_bucket_fill(e),
        );
    }

    pub fn dispatch_player_shear_entity(&mut self, event: &mut PlayerShearEntityEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_i64("entity_id", i64::from(e.entity_id));
                ctx.set_bool("off_hand", e.off_hand);
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_player_shear_entity(e),
        );
    }

    pub fn dispatch_entity_damage(&mut self, event: &mut EntityDamageEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_i64("entity_id", i64::from(e.target_entity_id));
                ctx.set_f64("damage", f64::from(e.damage));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_f64("damage") != prev.get_f64("damage")
                    && let Some(d) = ctx.get_f64("damage")
                {
                    e.damage = d.max(0.0) as f32;
                }
            },
            |p, e| p.on_entity_damage(e),
        );
    }

    pub fn dispatch_plugin_message(&mut self, event: &mut PluginMessageEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_plugin_message(e),
        );
    }

    pub fn dispatch_player_teleport(&mut self, event: &mut PlayerTeleportEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_f64("to_x", e.to.x);
                ctx.set_f64("to_y", e.to.y);
                ctx.set_f64("to_z", e.to.z);
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_f64("to_x") != prev.get_f64("to_x")
                    && let Some(x) = ctx.get_f64("to_x")
                {
                    e.to.x = x;
                }
                if ctx.get_f64("to_y") != prev.get_f64("to_y")
                    && let Some(y) = ctx.get_f64("to_y")
                {
                    e.to.y = y;
                }
                if ctx.get_f64("to_z") != prev.get_f64("to_z")
                    && let Some(z) = ctx.get_f64("to_z")
                {
                    e.to.z = z;
                }
            },
            |p, e| p.on_player_teleport(e),
        );
    }

    pub fn dispatch_player_death(&mut self, event: &PlayerDeathEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_player_death(event));
    }

    pub fn dispatch_player_respawn(&mut self, event: &mut PlayerRespawnEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_player_respawn(event));
    }

    pub fn dispatch_player_drop_item(&mut self, event: &mut PlayerDropItemEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_drop_item(e));
    }

    pub fn dispatch_player_pickup_item(&mut self, event: &mut PlayerPickupItemEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_pickup_item(e));
    }

    pub fn dispatch_player_item_consume(&mut self, event: &mut PlayerItemConsumeEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_item_consume(e));
    }

    pub fn dispatch_player_game_mode_change(&mut self, event: &mut PlayerGameModeChangeEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_game_mode_change(e));
    }

    pub fn dispatch_player_toggle_sneak(&mut self, event: &mut PlayerToggleSneakEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_toggle_sneak(e));
    }

    pub fn dispatch_player_toggle_sprint(&mut self, event: &mut PlayerToggleSprintEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_toggle_sprint(e));
    }

    pub fn dispatch_player_toggle_flight(&mut self, event: &mut PlayerToggleFlightEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_toggle_flight(e));
    }

    pub fn dispatch_player_item_held(&mut self, event: &mut PlayerItemHeldEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_item_held(e));
    }

    pub fn dispatch_player_swap_hand_items(&mut self, event: &mut PlayerSwapHandItemsEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_swap_hand_items(e));
    }

    pub fn dispatch_player_advancement_done(&mut self, event: &PlayerAdvancementDoneEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_player_advancement_done(event));
    }

    pub fn dispatch_player_kick(&mut self, event: &mut PlayerKickEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_kick(e));
    }

    pub fn dispatch_player_interact_entity(&mut self, event: &mut PlayerInteractEntityEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_interact_entity(e));
    }

    pub fn dispatch_block_damage(&mut self, event: &mut BlockDamageEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_block_damage(e));
    }

    pub fn dispatch_block_burn(&mut self, event: &mut BlockBurnEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_block_burn(e));
    }

    pub fn dispatch_block_ignite(&mut self, event: &mut BlockIgniteEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_block_ignite(e));
    }

    pub fn dispatch_block_explode(&mut self, event: &mut BlockExplodeEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_block_explode(e));
    }

    pub fn dispatch_sign_change(&mut self, event: &mut SignChangeEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("line_0", e.lines[0].clone());
                ctx.set_str("line_1", e.lines[1].clone());
                ctx.set_str("line_2", e.lines[2].clone());
                ctx.set_str("line_3", e.lines[3].clone());
            },
            |e, ctx, prev| {
                for (i, key) in ["line_0", "line_1", "line_2", "line_3"].iter().enumerate() {
                    if ctx.get_str(key) != prev.get_str(key)
                        && let Some(val) = ctx.get_str(key)
                    {
                        e.lines[i] = val.to_string();
                    }
                }
            },
            |p, e| p.on_sign_change(e),
        );
    }

    pub fn dispatch_entity_damage_by_entity(&mut self, event: &mut EntityDamageByEntityEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_entity_damage_by_entity(e));
    }

    pub fn dispatch_entity_death(&mut self, event: &EntityDeathEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_entity_death(event));
    }

    pub fn dispatch_entity_spawn(&mut self, event: &mut EntitySpawnEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_entity_spawn(e));
    }

    pub fn dispatch_creature_spawn(&mut self, event: &mut CreatureSpawnEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_creature_spawn(e));
    }

    pub fn dispatch_item_spawn(&mut self, event: &mut ItemSpawnEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_item_spawn(e));
    }

    pub fn dispatch_entity_target(&mut self, event: &mut EntityTargetEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_entity_target(e));
    }

    pub fn dispatch_projectile_launch(&mut self, event: &mut ProjectileLaunchEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_projectile_launch(e));
    }

    pub fn dispatch_projectile_hit(&mut self, event: &mut ProjectileHitEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_projectile_hit(e));
    }

    pub fn dispatch_inventory_open(&mut self, event: &mut InventoryOpenEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_inventory_open(e));
    }

    pub fn dispatch_inventory_drag(&mut self, event: &mut InventoryDragEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_i64("container_id", i64::from(e.container_id));
                let slots: Vec<String> = e.slots.iter().map(|slot| slot.to_string()).collect();
                ctx.set_str("slots", slots.join(","));
                ctx.set_str("cursor", item_json(e.cursor.as_ref()));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_str("cursor") != prev.get_str("cursor") {
                    e.cursor = ctx.get_str("cursor").and_then(item_from_json);
                }
            },
            |p, e| p.on_inventory_drag(e),
        );
    }

    pub fn dispatch_craft_item(&mut self, event: &mut CraftItemEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_craft_item(e));
    }

    pub fn dispatch_world_load(&mut self, event: &WorldLoadEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_world_load(event));
    }

    pub fn dispatch_chunk_load(&mut self, event: &ChunkLoadEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_chunk_load(event));
    }

    pub fn dispatch_weather_change(&mut self, event: &mut WeatherChangeEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_weather_change(e),
        );
    }

    pub fn dispatch_server_shutdown(&mut self, event: &ServerShutdownEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_server_shutdown(event));
    }

    pub fn dispatch_world_save(&mut self, event: &WorldSaveEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_world_save(event));
    }

    pub fn dispatch_chunk_unload(&mut self, event: &mut ChunkUnloadEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_chunk_unload(e));
    }

    pub fn dispatch_entity_explode(&mut self, event: &mut EntityExplodeEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_entity_explode(e),
        );
    }

    pub fn dispatch_furnace_smelt(&mut self, event: &mut FurnaceSmeltEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_furnace_smelt(e));
    }

    pub fn dispatch_block_redstone(&mut self, event: &BlockRedstoneEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_block_redstone(event));
    }

    pub fn dispatch_block_piston_extend(&mut self, event: &mut BlockPistonExtendEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_block_piston_extend(e),
        );
    }

    pub fn dispatch_block_piston_retract(&mut self, event: &mut BlockPistonRetractEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_block_piston_retract(e),
        );
    }

    pub fn dispatch_food_level_change(&mut self, event: &mut FoodLevelChangeEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_food_level_change(e),
        );
    }

    pub fn dispatch_player_exp_change(&mut self, event: &mut PlayerExpChangeEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_player_exp_change(event));
    }

    pub fn dispatch_entity_potion_effect(&mut self, event: &mut EntityPotionEffectEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_entity_potion_effect(e),
        );
    }

    pub fn dispatch_player_portal(&mut self, event: &mut PlayerPortalEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_player_portal(e));
    }

    pub fn dispatch_block_grow(&mut self, event: &mut BlockGrowEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_block_grow(e));
    }

    pub fn dispatch_block_spread(&mut self, event: &mut BlockSpreadEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_i64("from_x", i64::from(e.from.x));
                ctx.set_i64("from_y", i64::from(e.from.y));
                ctx.set_i64("from_z", i64::from(e.from.z));
                ctx.set_i64("to_x", i64::from(e.to.x));
                ctx.set_i64("to_y", i64::from(e.to.y));
                ctx.set_i64("to_z", i64::from(e.to.z));
                ctx.set_str("kind", e.kind.clone());
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_block_spread(e),
        );
    }

    pub fn dispatch_player_harvest_block(&mut self, event: &mut PlayerHarvestBlockEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_str("player_name", e.player.name.clone());
                ctx.set_i64("x", i64::from(e.pos.x));
                ctx.set_i64("y", i64::from(e.pos.y));
                ctx.set_i64("z", i64::from(e.pos.z));
                ctx.set_i64("block_state_id", i64::from(e.block_state_id));
                ctx.set_str("item", item_json(e.item.as_ref()));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_str("item") != prev.get_str("item") {
                    e.item = ctx.get_str("item").and_then(item_from_json);
                }
            },
            |p, e| p.on_player_harvest_block(e),
        );
    }

    pub fn dispatch_entity_change_block(&mut self, event: &mut EntityChangeBlockEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_i64("entity_id", i64::from(e.entity_id));
                ctx.set_str(
                    "player_name",
                    e.player
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                );
                ctx.set_i64("x", i64::from(e.pos.x));
                ctx.set_i64("y", i64::from(e.pos.y));
                ctx.set_i64("z", i64::from(e.pos.z));
                ctx.set_str("from_block", e.from_block.clone());
                ctx.set_str("to_block", e.to_block.clone());
                ctx.set_bool("cancelled", e.cancelled);
            },
            |_, _, _| {},
            |p, e| p.on_entity_change_block(e),
        );
    }

    pub fn dispatch_entity_regain_health(&mut self, event: &mut EntityRegainHealthEvent) {
        self.dispatch_cancellable(
            event,
            |e, ctx| {
                ctx.set_i64("entity_id", i64::from(e.entity_id));
                ctx.set_f64("amount", f64::from(e.amount));
                ctx.set_bool("cancelled", e.cancelled);
            },
            |e, prev, ctx| {
                if ctx.get_f64("amount") != prev.get_f64("amount")
                    && let Some(amount) = ctx.get_f64("amount")
                {
                    e.amount = amount.max(0.0) as f32;
                }
            },
            |p, e| p.on_entity_regain_health(e),
        );
    }

    pub fn dispatch_block_from_to(&mut self, event: &mut BlockFromToEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_block_from_to(e));
    }

    pub fn dispatch_broadcast_message(&mut self, event: &mut BroadcastMessageEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_broadcast_message(e),
        );
    }

    pub fn dispatch_enchant_item(&mut self, event: &mut EnchantItemEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_enchant_item(e));
    }

    pub fn dispatch_entity_damage_by_block(&mut self, event: &mut EntityDamageByBlockEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_entity_damage_by_block(e),
        );
    }

    pub fn dispatch_entity_shoot_bow(&mut self, event: &mut EntityShootBowEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_entity_shoot_bow(e),
        );
    }

    pub fn dispatch_player_animation(&mut self, event: &mut PlayerAnimationEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_player_animation(e),
        );
    }

    pub fn dispatch_player_bed_enter(&mut self, event: &mut PlayerBedEnterEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_player_bed_enter(e),
        );
    }

    pub fn dispatch_player_bed_leave(&mut self, event: &PlayerBedLeaveEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_player_bed_leave(event));
    }

    pub fn dispatch_portal_create(&mut self, event: &mut PortalCreateEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_portal_create(e));
    }

    pub fn dispatch_prepare_item_craft(&mut self, event: &mut PrepareItemCraftEvent) {
        if let Ok(mut ctx) = active_event_context().lock() {
            ctx.clear();
            if let Some(res) = &event.result {
                ctx.set_i64("result_item_id", i64::from(res.item_id));
                ctx.set_i64("result_count", i64::from(res.count));
                if let Some(cmd) = res.custom_model_data {
                    ctx.set_i64("result_custom_model_data", i64::from(cmd));
                }
                if let Some(name) = &res.custom_name {
                    ctx.set_str("result_name", name.clone());
                }
            }
        }
        let prev = active_event_context()
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_default();
        self.dispatch_ordered(event.name(), |p| p.on_prepare_item_craft(event));
        if let Ok(ctx) = active_event_context().lock()
            && (ctx.get_i64("result_item_id") != prev.get_i64("result_item_id")
                || ctx.get_i64("result_count") != prev.get_i64("result_count")
                || ctx.get_i64("result_custom_model_data")
                    != prev.get_i64("result_custom_model_data")
                || ctx.get_str("result_name") != prev.get_str("result_name"))
            && let Some(id) = ctx.get_i64("result_item_id")
        {
            if id <= 0 {
                event.result = None;
            } else {
                let count = ctx.get_i64("result_count").unwrap_or(1).max(1) as i32;
                let mut st = quill_api::item::ItemStack::new(id as i32, count);
                if let Some(cmd) = ctx.get_i64("result_custom_model_data") {
                    st.custom_model_data = Some(cmd as i32);
                }
                if let Some(name) = ctx.get_str("result_name") {
                    st.custom_name = Some(name.to_string());
                }
                event.result = Some(st);
            }
        }
    }

    pub fn dispatch_thunder_change(&mut self, event: &mut ThunderChangeEvent) {
        self.dispatch_cancellable(
            event,
            |_, _| {},
            |_, _, _| {},
            |p, e| p.on_thunder_change(e),
        );
    }

    pub fn dispatch_vehicle_move(&mut self, event: &VehicleMoveEvent) {
        self.dispatch_ordered(event.name(), |p| p.on_vehicle_move(event));
    }

    pub fn dispatch_world_unload(&mut self, event: &mut WorldUnloadEvent) {
        self.dispatch_cancellable(event, |_, _| {}, |_, _, _| {}, |p, e| p.on_world_unload(e));
    }

    pub fn dispatch_lightning_strike(&mut self, event: &mut LightningStrikeEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_lightning_strike(e));
    }

    pub fn dispatch_vehicle_enter(&mut self, event: &mut VehicleEnterEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_vehicle_enter(e));
    }

    pub fn dispatch_vehicle_exit(&mut self, event: &mut VehicleExitEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_vehicle_exit(e));
    }

    pub fn dispatch_server_command(&mut self, event: &mut ServerCommandEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_server_command(e));
    }

    pub fn dispatch_server_list_ping(&mut self, event: &mut ServerListPingEvent) {
        self.dispatch_ordered_stoppable(event, |p, e| p.on_server_list_ping(e));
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
        self.dispatch_ordered_stoppable(event, |p, e| p.on_player_command(e));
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

struct ScheduledTask {
    id: u64,
    run_at_tick: u64,
    interval: Option<u64>,
    plugin_name: String,
    callback: String,
}

#[derive(Default)]
struct SchedulerState {
    next_id: u64,
    current_tick: u64,
    tasks: Vec<ScheduledTask>,
}

static SCHEDULER: OnceLock<Mutex<SchedulerState>> = OnceLock::new();

fn scheduler() -> &'static Mutex<SchedulerState> {
    SCHEDULER.get_or_init(|| Mutex::new(SchedulerState::default()))
}

pub fn schedule_later(plugin_name: &str, callback: &str, delay_ticks: u64) -> u64 {
    if let Ok(mut sched) = scheduler().lock() {
        sched.next_id += 1;
        let id = sched.next_id;
        let run_at_tick = sched.current_tick.saturating_add(delay_ticks.max(1));
        sched.tasks.push(ScheduledTask {
            id,
            run_at_tick,
            interval: None,
            plugin_name: plugin_name.to_string(),
            callback: callback.to_string(),
        });
        return id;
    }
    0
}

pub fn schedule_timer(
    plugin_name: &str,
    callback: &str,
    delay_ticks: u64,
    period_ticks: u64,
) -> u64 {
    if let Ok(mut sched) = scheduler().lock() {
        sched.next_id += 1;
        let id = sched.next_id;
        let run_at_tick = sched.current_tick.saturating_add(delay_ticks.max(1));
        sched.tasks.push(ScheduledTask {
            id,
            run_at_tick,
            interval: Some(period_ticks.max(1)),
            plugin_name: plugin_name.to_string(),
            callback: callback.to_string(),
        });
        return id;
    }
    0
}

pub fn cancel_task(task_id: u64) -> bool {
    if let Ok(mut sched) = scheduler().lock() {
        let before = sched.tasks.len();
        sched.tasks.retain(|t| t.id != task_id);
        return sched.tasks.len() != before;
    }
    false
}

pub fn on_tick(tick: u64) {
    ensure_plugins_loaded();
    let due: Vec<(String, String)> = if let Ok(mut sched) = scheduler().lock() {
        sched.current_tick = tick;
        let mut due = Vec::new();
        let mut keep = Vec::with_capacity(sched.tasks.len());
        for mut task in std::mem::take(&mut sched.tasks) {
            if task.run_at_tick <= tick {
                due.push((task.plugin_name.clone(), task.callback.clone()));
                if let Some(period) = task.interval {
                    task.run_at_tick = tick.saturating_add(period);
                    keep.push(task);
                }
            } else {
                keep.push(task);
            }
        }
        sched.tasks = keep;
        due
    } else {
        Vec::new()
    };
    let async_due: Vec<(String, String)> = async_callbacks()
        .lock()
        .map(|mut queue| std::mem::take(&mut *queue))
        .unwrap_or_default();

    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let event = ServerTickEvent { tick };
        manager.dispatch_server_tick(&event);
        for (plugin_name, callback) in due {
            for plugin in &mut manager.plugins {
                if plugin_name.is_empty() || plugin.metadata().name == plugin_name {
                    begin_plugin_call_for(&plugin.metadata().name);
                    plugin.on_scheduled_task(&callback);
                    end_plugin_call();
                }
            }
        }
        for (plugin_name, callback) in async_due {
            for plugin in &mut manager.plugins {
                if plugin_name.is_empty() || plugin.metadata().name == plugin_name {
                    begin_plugin_call_for(&plugin.metadata().name);
                    plugin.on_scheduled_task(&callback);
                    end_plugin_call();
                }
            }
        }
        process_inter_plugin_requests(&mut manager);
    }
}

static PLUGINS_INITIALIZED: OnceLock<()> = OnceLock::new();

fn ensure_plugins_loaded() {
    PLUGINS_INITIALIZED.get_or_init(|| {
        let _ = permission_manager();
        crate::wasm::loader::load_all_at_startup(std::path::Path::new(
            crate::wasm::DEFAULT_PLUGINS_DIR,
        ));
        let scripts = crate::lua::loader::load_scripts_from_dir("scripts");
        if let Ok(mut manager) = global_manager().lock() {
            for script in scripts {
                manager.reload_plugin(Box::new(script));
            }
        }
        let _ = crate::lua::loader::start_hot_reload_watcher("scripts", 500);
        load_custom_block_positions();
        load_pdc();
        load_player_history();
        if let Ok(mut manager) = global_manager().try_lock() {
            let event = ServerInitEvent;
            manager.dispatch_server_init(&event);
        }
    });
}

pub fn on_server_init() {
    ensure_plugins_loaded();
}

pub fn on_player_login(
    uuid: u128,
    name: &str,
    address: &str,
    cancelled: &mut bool,
    kick_message: &mut String,
) {
    ensure_plugins_loaded();
    record_player_history(uuid, name, address);
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let player = PlayerRef::new(uuid, name.to_string());
        let mut event = PlayerLoginEvent::new(player);
        event.address = address.to_string();
        manager.dispatch_player_login(&mut event);
        if event.cancelled {
            *cancelled = true;
            if let Some(msg) = event.kick_message {
                *kick_message = msg;
            }
        }
    }
}

pub fn on_player_join(uuid: u128, name: &str) {
    ensure_plugins_loaded();
    record_player_history(uuid, name, "");
    {
        let lock = ONLINE_PLAYERS.get_or_init(|| RwLock::new(HashMap::new()));
        lock.write().unwrap().insert(uuid, name.to_string());
    }
    {
        let is_op = check_ops_json(uuid) || check_ops_json_by_name(name).is_some();
        let mgr = permission_manager().read().unwrap();
        let mut user = mgr.get_or_create_user(uuid, name);
        if is_op {
            user.is_op = true;
            mgr.set_user(user);
        }
    }
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let event = PlayerJoinEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            join_message: None,
        };
        manager.dispatch_player_join(&event);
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
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let event = PlayerQuitEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            quit_message: None,
        };
        manager.dispatch_player_quit(&event);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatDispatchResult {
    Cancelled,
    Formatted(String),
    Default,
}

pub fn on_player_chat(uuid: u128, name: &str, message: &str) -> ChatDispatchResult {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = PlayerChatEvent::new(quill_api::types::PlayerRef::new(uuid, name), message);
        manager.dispatch_player_chat(&mut event);
        if event.cancelled {
            return ChatDispatchResult::Cancelled;
        }
        if let Some(fmt) = event.formatted {
            let player = quill_api::types::PlayerRef::new(uuid, name);
            return ChatDispatchResult::Formatted(crate::placeholder::set_placeholders(
                Some(&player),
                &fmt,
            ));
        }
    }
    ChatDispatchResult::Default
}

pub fn on_block_break(uuid: u128, name: &str, x: i32, y: i32, z: i32, block_state_id: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = BlockBreakEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            pos: quill_api::types::BlockPos::new(x, y, z),
            block_state_id,
            cancelled: false,
        };
        manager.dispatch_block_break(&mut event);
        return event.cancelled;
    }
    false
}

pub fn on_player_bucket_empty(uuid: u128, name: &str, x: i32, y: i32, z: i32, fluid: &str) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = PlayerBucketEmptyEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            pos: quill_api::types::BlockPos::new(x, y, z),
            fluid: fluid.to_string(),
            cancelled: false,
        };
        manager.dispatch_player_bucket_empty(&mut event);
        return event.cancelled;
    }
    false
}

pub fn on_player_bucket_fill(uuid: u128, name: &str, x: i32, y: i32, z: i32, item: &str) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = PlayerBucketFillEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            pos: quill_api::types::BlockPos::new(x, y, z),
            item: item.to_string(),
            cancelled: false,
        };
        manager.dispatch_player_bucket_fill(&mut event);
        return event.cancelled;
    }
    false
}

pub fn on_player_shear_entity(uuid: u128, name: &str, entity_id: i32, off_hand: bool) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = PlayerShearEntityEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            entity_id,
            off_hand,
            cancelled: false,
        };
        manager.dispatch_player_shear_entity(&mut event);
        return event.cancelled;
    }
    false
}

pub fn on_block_place(uuid: u128, name: &str, x: i32, y: i32, z: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = BlockPlaceEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            pos: quill_api::types::BlockPos::new(x, y, z),
            cancelled: false,
        };
        manager.dispatch_block_place(&mut event);
        return event.cancelled;
    }
    false
}

pub fn has_permission_named(uuid: u128, _name: &str, node: &str) -> bool {
    has_permission(uuid, node)
}

fn parse_uuid_arg(text: &str) -> Option<u128> {
    if let Ok(uuid) = text.parse::<u128>() {
        return Some(uuid);
    }
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    if hex.len() == 32 {
        return u128::from_str_radix(&hex, 16).ok();
    }
    None
}

fn online_players_snapshot() -> Vec<(u128, String)> {
    ONLINE_PLAYERS
        .get()
        .and_then(|lock| {
            lock.read()
                .ok()
                .map(|map| map.iter().map(|(u, n)| (*u, n.clone())).collect())
        })
        .unwrap_or_default()
}

fn resolve_player_arg(sender: &CommandSender, raw: &str) -> Result<CommandArgValue, String> {
    if raw == "@s" || raw == "@p" {
        return match sender {
            CommandSender::Player(player) => Ok(CommandArgValue::Player {
                uuid: player.uuid.to_string(),
                name: player.name.clone(),
            }),
            CommandSender::Console => Err(format!("{raw} needs a player")),
        };
    }
    let players = online_players_snapshot();
    if let Some((uuid, name)) = players
        .iter()
        .find(|(_, name)| name.eq_ignore_ascii_case(raw))
    {
        return Ok(CommandArgValue::Player {
            uuid: uuid.to_string(),
            name: name.clone(),
        });
    }
    if let Some(uuid) = parse_uuid_arg(raw)
        && let Some((uuid, name)) = players.iter().find(|(u, _)| *u == uuid)
    {
        return Ok(CommandArgValue::Player {
            uuid: uuid.to_string(),
            name: name.clone(),
        });
    }
    Err(format!("unknown player: {raw}"))
}

fn resolve_entity_arg(sender: &CommandSender, raw: &str) -> Result<CommandArgValue, String> {
    if raw == "@s" || raw == "@p" {
        if let CommandSender::Player(player) = sender {
            if let Some(id) = get_player_entity_id(player.uuid) {
                let kind = get_entity_snapshot(id)
                    .map(|e| e.kind)
                    .unwrap_or_else(|| "minecraft:player".to_string());
                return Ok(CommandArgValue::Entity { id, kind });
            }
            return Err(format!("player {raw} has no entity"));
        }
        return Err(format!("{raw} needs a player"));
    }
    if let Ok(id) = raw.parse::<i32>() {
        return match get_entity_snapshot(id) {
            Some(entity) => Ok(CommandArgValue::Entity {
                id,
                kind: entity.kind,
            }),
            None => Err(format!("unknown entity: {raw}")),
        };
    }
    let player = resolve_player_arg(sender, raw)?;
    let uuid = player
        .player_uuid()
        .ok_or_else(|| format!("unknown entity: {raw}"))?;
    let id = get_player_entity_id(uuid).ok_or_else(|| format!("player {raw} has no entity"))?;
    let kind = get_entity_snapshot(id)
        .map(|e| e.kind)
        .unwrap_or_else(|| "minecraft:player".to_string());
    Ok(CommandArgValue::Entity { id, kind })
}

fn parse_coordinate(token: &str, base: Option<f64>, axis: &str) -> Result<i32, String> {
    let value = if let Some(rest) = token.strip_prefix('~') {
        let base = base.ok_or_else(|| format!("relative {axis} needs a player"))?;
        let offset: f64 = if rest.is_empty() {
            0.0
        } else {
            rest.parse()
                .map_err(|_| format!("invalid {axis} coordinate: {token}"))?
        };
        base + offset
    } else {
        token
            .parse::<f64>()
            .map_err(|_| format!("invalid {axis} coordinate: {token}"))?
    };
    if !value.is_finite() {
        return Err(format!("invalid {axis} coordinate: {token}"));
    }
    Ok(value.floor() as i32)
}

fn parse_command_args(
    sender: &CommandSender,
    spec: &[CommandArg],
    raw: &[&str],
) -> Result<Vec<CommandArgValue>, String> {
    let mut parsed = Vec::with_capacity(spec.len());
    let mut at = 0;
    let base = match sender {
        CommandSender::Player(player) => {
            get_player_position(player.uuid).map(|(x, y, z, _, _)| [x, y, z])
        }
        CommandSender::Console => None,
    };
    for kind in spec {
        let index = parsed.len() + 1;
        match kind {
            CommandArg::BlockPos => {
                if at + 3 > raw.len() {
                    return Err(format!("missing coordinate for argument {index}"));
                }
                let x = parse_coordinate(raw[at], base.map(|b| b[0]), "x")?;
                let y = parse_coordinate(raw[at + 1], base.map(|b| b[1]), "y")?;
                let z = parse_coordinate(raw[at + 2], base.map(|b| b[2]), "z")?;
                at += 3;
                parsed.push(CommandArgValue::BlockPos(quill_api::types::BlockPos::new(
                    x, y, z,
                )));
            }
            _ => {
                let token = *raw
                    .get(at)
                    .ok_or_else(|| format!("missing argument {index}"))?;
                at += 1;
                parsed.push(match kind {
                    CommandArg::String => CommandArgValue::String(token.to_string()),
                    CommandArg::Integer => CommandArgValue::Integer(
                        token
                            .parse()
                            .map_err(|_| format!("invalid integer argument: {token}"))?,
                    ),
                    CommandArg::Float => CommandArgValue::Float(
                        token
                            .parse()
                            .map_err(|_| format!("invalid number argument: {token}"))?,
                    ),
                    CommandArg::Bool => match token.to_ascii_lowercase().as_str() {
                        "true" => CommandArgValue::Bool(true),
                        "false" => CommandArgValue::Bool(false),
                        _ => return Err(format!("invalid boolean argument: {token}")),
                    },
                    CommandArg::Player => resolve_player_arg(sender, token)?,
                    CommandArg::Entity => resolve_entity_arg(sender, token)?,
                    CommandArg::BlockPos => unreachable!(),
                });
            }
        }
    }
    if at < raw.len() {
        return Err(format!("too many arguments: {}", raw[at..].join(" ")));
    }
    Ok(parsed)
}

fn command_tab_suggestions(
    sender: &CommandSender,
    spec: &[CommandArg],
    args: &[String],
) -> Vec<String> {
    if args.is_empty() {
        return Vec::new();
    }
    let token_index = args.len() - 1;
    let mut at = 0;
    let mut kind = None;
    for candidate in spec {
        let width = if matches!(candidate, CommandArg::BlockPos) {
            3
        } else {
            1
        };
        if token_index < at + width {
            kind = Some(*candidate);
            break;
        }
        at += width;
    }
    let prefix = args.last().map(String::as_str).unwrap_or("");
    let mut out = Vec::new();
    match kind {
        Some(CommandArg::Player) => {
            for (_, name) in online_players_snapshot() {
                if name
                    .to_ascii_lowercase()
                    .starts_with(&prefix.to_ascii_lowercase())
                {
                    out.push(name);
                }
            }
        }
        Some(CommandArg::Entity) => {
            for (_, name) in online_players_snapshot() {
                if name
                    .to_ascii_lowercase()
                    .starts_with(&prefix.to_ascii_lowercase())
                {
                    out.push(name);
                }
            }
            for entity in list_entity_snapshots() {
                let id = entity.id.to_string();
                if id.starts_with(prefix) {
                    out.push(id);
                }
            }
        }
        Some(CommandArg::Bool) => {
            for value in ["true", "false"] {
                if value.starts_with(&prefix.to_ascii_lowercase()) {
                    out.push(value.to_string());
                }
            }
        }
        Some(_) => {}
        None => {}
    }
    let _ = sender;
    out.sort();
    out.dedup();
    out
}

pub fn on_player_command(uuid: u128, name: &str, command: &str, replies: &mut Vec<String>) -> bool {
    ensure_plugins_loaded();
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

    let parts: Vec<&str> = command.trim_start_matches('/').split_whitespace().collect();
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
            registry
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(cmd_name))
                .map(|(_, v)| v.clone())
        })
    };

    if let Some(cmd) = cmd {
        if let Some(perm) = cmd.permission()
            && !has_permission(uuid, perm)
        {
            let msg = cmd.permission_message().unwrap_or(
                    "<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>» <red>Nincs jogosultságod a parancs használatához!</red>"
                );
            replies.push(msg.to_string());
            return true;
        }

        let sender = CommandSender::Player(player);
        let parsed = match parse_command_args(&sender, cmd.args(), args) {
            Ok(parsed) => parsed,
            Err(error) => {
                replies.push(format!("<red>{error}</red>"));
                return true;
            }
        };
        let mut local_replies = Vec::new();

        match cmd.plugin_name() {
            Some(plugin_name) => begin_plugin_call_for(plugin_name),
            None => begin_plugin_call(),
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cmd.execute_typed(&sender, args, &parsed, &mut local_replies)
        }));
        end_plugin_call();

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

pub fn on_console_command(command: &str, replies: &mut Vec<String>) -> bool {
    ensure_plugins_loaded();
    let mut server_event = ServerCommandEvent {
        sender: "CONSOLE".to_string(),
        command: command.to_string(),
        cancelled: false,
    };
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        manager.dispatch_server_command(&mut server_event);
        if server_event.cancelled {
            return true;
        }
    }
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
            registry
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(cmd_name))
                .map(|(_, v)| v.clone())
        })
    };

    if let Some(cmd) = cmd {
        let sender = CommandSender::Console;
        let parsed = match parse_command_args(&sender, cmd.args(), args) {
            Ok(parsed) => parsed,
            Err(error) => {
                replies.push(format!("<red>{error}</red>"));
                return true;
            }
        };
        let mut local_replies = Vec::new();

        match cmd.plugin_name() {
            Some(plugin_name) => begin_plugin_call_for(plugin_name),
            None => begin_plugin_call(),
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            cmd.execute_typed(&sender, args, &parsed, &mut local_replies)
        }));
        end_plugin_call();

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
                log::error!(
                    "[Quill] Console command '/{cmd_name}' panicked during execution: {msg}"
                );
                replies.push(format!("<b><gradient:#F66D2B:#FF8945>QUILL</gradient></b> <dark_gray>» <red>Hiba történt a parancs futtatásakor: {msg}</red>"));
                true
            }
        }
    } else {
        false
    }
}

pub fn on_player_move(uuid: u128, name: &str, from: [f64; 3], to: [f64; 3]) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = PlayerMoveEvent {
            player: PlayerRef::new(uuid, name),
            from,
            to,
            cancelled: false,
        };
        manager.dispatch_player_move(&mut event);
        return event.cancelled;
    }
    false
}

pub fn filter_outbound_packet(uuid: u128, packet_id: i32, data: &mut Vec<u8>) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        if let Ok(mut guard) = PACKET_DATA_OVERRIDE.get_or_init(|| Mutex::new(None)).lock() {
            *guard = None;
        }
        let mut event = PacketSendEvent {
            player_uuid: uuid,
            packet_id,
            data: data.clone(),
            cancelled: false,
        };
        manager.dispatch_packet_send(&mut event);
        if let Some(bytes) = PACKET_DATA_OVERRIDE
            .get()
            .and_then(|lock| lock.lock().ok().and_then(|mut g| g.take()))
        {
            event.data = bytes;
        }
        if event.data != *data {
            *data = event.data;
        }
        return event.cancelled;
    }
    false
}

pub fn filter_inbound_packet(uuid: u128, packet_id: i32, data: &mut Vec<u8>) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        if let Ok(mut guard) = PACKET_DATA_OVERRIDE.get_or_init(|| Mutex::new(None)).lock() {
            *guard = None;
        }
        let mut event = PacketReceiveEvent {
            player_uuid: uuid,
            packet_id,
            data: data.clone(),
            cancelled: false,
        };
        manager.dispatch_packet_receive(&mut event);
        if let Some(bytes) = PACKET_DATA_OVERRIDE
            .get()
            .and_then(|lock| lock.lock().ok().and_then(|mut g| g.take()))
        {
            event.data = bytes;
        }
        if event.data != *data {
            *data = event.data;
        }
        return event.cancelled;
    }
    false
}

pub fn set_packet_data_override(bytes: Vec<u8>) {
    if let Ok(mut guard) = PACKET_DATA_OVERRIDE.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(bytes);
    }
}

#[derive(Clone, Debug, Default)]
pub struct InventoryClickResult {
    pub cancelled: bool,
    pub cursor: Option<Option<quill_api::item::ItemStack>>,
    pub current_item: Option<Option<quill_api::item::ItemStack>>,
}

pub fn on_inventory_click(
    uuid: u128,
    name: &str,
    container_id: i32,
    slot: i16,
    button: i8,
    click_type: i32,
    cursor: Option<quill_api::item::ItemStack>,
    current_item: Option<quill_api::item::ItemStack>,
) -> InventoryClickResult {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = InventoryClickEvent {
            player: PlayerRef::new(uuid, name),
            container_id,
            slot,
            button,
            click_type,
            cursor: cursor.clone(),
            current_item: current_item.clone(),
            cancelled: false,
        };
        manager.dispatch_inventory_click(&mut event);
        if custom_inventory_blocks_click(container_id) {
            return InventoryClickResult {
                cancelled: true,
                ..Default::default()
            };
        }
        return InventoryClickResult {
            cancelled: event.cancelled,
            cursor: (event.cursor != cursor).then(|| event.cursor.clone()),
            current_item: (event.current_item != current_item).then(|| event.current_item.clone()),
        };
    }
    InventoryClickResult::default()
}

pub fn on_inventory_close(uuid: u128, name: &str, container_id: i32) {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let event = InventoryCloseEvent {
            player: PlayerRef::new(uuid, name),
            container_id,
        };
        manager.dispatch_inventory_close(&event);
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
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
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
    false
}

pub fn on_entity_attack(uuid: u128, name: &str, target_entity_id: i32) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = EntityDamageEvent {
            target_entity_id,
            attacker_player: Some(PlayerRef::new(uuid, name)),
            damage: 1.0,
            cancelled: false,
        };
        manager.dispatch_entity_damage(&mut event);
        return event.cancelled;
    }
    false
}

pub fn on_plugin_message(uuid: u128, name: &str, channel: &str, data: &[u8]) -> bool {
    if let Ok(mut manager) = global_manager().try_lock()
        && manager.plugin_count() > 0
    {
        let mut event = PluginMessageEvent {
            player: PlayerRef::new(uuid, name),
            channel: channel.to_string(),
            data: data.to_vec(),
            cancelled: false,
        };
        manager.dispatch_plugin_message(&mut event);
        return event.cancelled;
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
        if let Some(perm) = cmd.permission()
            && !has_permission(player_uuid, perm)
        {
            return Vec::new();
        }
        let sender = CommandSender::Player(PlayerRef::new(player_uuid, player_name));
        let str_args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let mut completions = cmd.tab_complete(&sender, &str_args);
        for suggestion in command_tab_suggestions(&sender, cmd.args(), args) {
            if !completions.contains(&suggestion) {
                completions.push(suggestion);
            }
        }
        completions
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
        std::path::PathBuf::from("scripts")
            .join(clean)
            .join("init.lua"),
        std::path::PathBuf::from("scripts")
            .join(clean)
            .join("main.lua"),
        std::path::PathBuf::from("scripts")
            .join(stem)
            .join("init.lua"),
        std::path::PathBuf::from("scripts")
            .join(stem)
            .join("main.lua"),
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
            let dir_stem = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(stem)
                .to_string();
            (target, dir_stem)
        } else if p.is_file() {
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if fname == "init.lua" || fname == "main.lua" {
                let parent_stem = p
                    .parent()
                    .and_then(|dir| dir.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or(stem)
                    .to_string();
                (Some(p.clone()), parent_stem)
            } else {
                let file_stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(stem)
                    .to_string();
                (Some(p.clone()), file_stem)
            }
        } else {
            (None, stem.to_string())
        };

        if let Some(target_file) = file_to_load {
            log::info!(
                "[Quill] /plugin load: Talált script: {}",
                target_file.display()
            );
            let content = std::fs::read_to_string(&target_file)
                .map_err(|e| format!("Script olvasási hiba: {e}"))?;
            let inst = crate::lua::LuaPluginInstance::from_source_with_dir(
                &plugin_name,
                &content,
                target_file.parent(),
            )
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
            let bytes = std::fs::read(p).map_err(|e| format!("Plugin olvasási hiba: {e}"))?;
            let toml_path = p.with_extension("toml");
            let manifest = if toml_path.exists() {
                std::fs::read_to_string(&toml_path)
                    .ok()
                    .and_then(|c| {
                        let m = crate::wasm::PluginManifest::from_toml(&c).ok()?;
                        if let Some(caps) = crate::wasm::manifest::parse_capabilities(&c) {
                            crate::virtual_queue::set_plugin_capabilities(&m.name, caps);
                        }
                        Some(m)
                    })
                    .unwrap_or_else(|| crate::wasm::PluginManifest {
                        name: stem.to_string(),
                        version: "0.1.0".to_string(),
                        author: None,
                        description: None,
                        depends: Vec::new(),
                        soft_depends: Vec::new(),
                        commands: Vec::new(),
                        command_args: Default::default(),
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
                    command_args: Default::default(),
                }
            };
            if let Ok(manager) = global_manager().lock() {
                for dep in &manifest.depends {
                    if !manager
                        .plugins
                        .iter()
                        .any(|plugin| plugin.metadata().name.eq_ignore_ascii_case(dep))
                    {
                        return Err(format!("Missing required dependency: '{dep}'"));
                    }
                }
            }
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
    crate::wasm::loader::load_all_at_startup(std::path::Path::new(
        crate::wasm::DEFAULT_PLUGINS_DIR,
    ));
    let total = cached_plugin_count();
    log::info!(
        "[Quill] /plugin reload: Újratöltés kész ({total} aktív, ebből {script_count} script)."
    );
    (script_count, total)
}

pub fn on_player_death(uuid: u128, name: &str) -> (bool, bool) {
    let (keep_inventory, keep_level) = death_keep(uuid);
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = PlayerDeathEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            death_message: None,
            keep_inventory,
            keep_level,
            drops: Vec::new(),
            dropped_exp: 0,
        };
        mgr.dispatch_player_death(&ev);
    }
    (keep_inventory, keep_level)
}

static DEATH_KEEP: OnceLock<RwLock<HashMap<u128, (bool, bool)>>> = OnceLock::new();

fn death_keep_map() -> &'static RwLock<HashMap<u128, (bool, bool)>> {
    DEATH_KEEP.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_death_keep(uuid: u128, keep_inventory: bool, keep_level: bool) {
    if let Ok(mut map) = death_keep_map().write() {
        map.insert(uuid, (keep_inventory, keep_level));
    }
}

fn death_keep(uuid: u128) -> (bool, bool) {
    death_keep_map()
        .read()
        .ok()
        .and_then(|map| map.get(&uuid).copied())
        .unwrap_or((false, false))
}

pub fn on_player_respawn(uuid: u128, name: &str) {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerRespawnEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            respawn_location: Location::new(0.0, 64.0, 0.0),
            is_bed_spawn: false,
            is_anchor_spawn: false,
        };
        mgr.dispatch_player_respawn(&mut ev);
    }
}

pub fn on_player_teleport(uuid: u128, name: &str, from: [f64; 3], to: &mut [f64; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerTeleportEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            from: Location::new(from[0], from[1], from[2]),
            to: Location::new(to[0], to[1], to[2]),
            cause: TeleportCause::Plugin,
            cancelled: false,
        };
        mgr.dispatch_player_teleport(&mut ev);
        to[0] = ev.to.x;
        to[1] = ev.to.y;
        to[2] = ev.to.z;
        return ev.cancelled;
    }
    false
}

pub fn on_entity_damage(entity_id: i32, damage: &mut f32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityDamageEvent {
            target_entity_id: entity_id,
            attacker_player: None,
            damage: *damage,
            cancelled: false,
        };
        mgr.dispatch_entity_damage(&mut ev);
        *damage = ev.damage;
        return ev.cancelled;
    }
    false
}

pub fn on_player_swap_hand_items(uuid: u128, name: &str) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerSwapHandItemsEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            main_hand_item: None,
            off_hand_item: None,
            cancelled: false,
        };
        mgr.dispatch_player_swap_hand_items(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_item_held(uuid: u128, name: &str, previous_slot: i32, new_slot: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerItemHeldEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            previous_slot,
            new_slot,
            cancelled: false,
        };
        mgr.dispatch_player_item_held(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_toggle_sprint(uuid: u128, name: &str, is_sprinting: bool) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerToggleSprintEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            is_sprinting,
            cancelled: false,
        };
        mgr.dispatch_player_toggle_sprint(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_toggle_sneak(uuid: u128, name: &str, is_sneaking: bool) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerToggleSneakEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            is_sneaking,
            cancelled: false,
        };
        mgr.dispatch_player_toggle_sneak(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_toggle_flight(uuid: u128, name: &str, is_flying: bool) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerToggleFlightEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            is_flying,
            cancelled: false,
        };
        mgr.dispatch_player_toggle_flight(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_game_mode_change(uuid: u128, name: &str, new_mode: u8) -> bool {
    let new_game_mode = match new_mode {
        1 => GameMode::Creative,
        2 => GameMode::Adventure,
        3 => GameMode::Spectator,
        _ => GameMode::Survival,
    };
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerGameModeChangeEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            new_game_mode,
            cancelled: false,
        };
        mgr.dispatch_player_game_mode_change(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_drop_item(uuid: u128, name: &str, item_id: i32, count: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerDropItemEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            item: quill_api::item::ItemStack::new(item_id, count),
            cancelled: false,
        };
        mgr.dispatch_player_drop_item(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_pickup_item(
    uuid: u128,
    name: &str,
    item_id: i32,
    count: i32,
    remaining: i32,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerPickupItemEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            item: quill_api::item::ItemStack::new(item_id, count),
            remaining,
            cancelled: false,
        };
        mgr.dispatch_player_pickup_item(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_item_consume(uuid: u128, name: &str, item_id: i32, count: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerItemConsumeEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            item: quill_api::item::ItemStack::new(item_id, count),
            cancelled: false,
        };
        mgr.dispatch_player_item_consume(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_weather_change(world_name: &str, to_weather_state: bool) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = WeatherChangeEvent {
            world_name: world_name.to_string(),
            to_weather_state,
            cancelled: false,
        };
        mgr.dispatch_weather_change(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_world_load(world_name: &str) {
    if let Ok(mut worlds) = loaded_worlds().lock() {
        worlds.insert(world_name.to_string());
    }
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = WorldLoadEvent {
            world_name: world_name.to_string(),
        };
        mgr.dispatch_world_load(&ev);
        dispatch_raw_locked(
            &mut mgr,
            "WorldInit",
            &serde_json::json!({ "world": world_name }).to_string(),
        );
    }
}

pub fn on_chunk_load(world_name: &str, chunk_x: i32, chunk_z: i32, is_new_chunk: bool) {
    ensure_plugins_loaded();
    let first_load = loaded_worlds()
        .lock()
        .map(|mut worlds| worlds.insert(world_name.to_string()))
        .unwrap_or(false);
    if let Ok(mut mgr) = global_manager().lock() {
        if first_load {
            let world_ev = WorldLoadEvent {
                world_name: world_name.to_string(),
            };
            mgr.dispatch_world_load(&world_ev);
            dispatch_raw_locked(
                &mut mgr,
                "WorldInit",
                &serde_json::json!({ "world": world_name }).to_string(),
            );
        }
        let ev = ChunkLoadEvent {
            world_name: world_name.to_string(),
            chunk_x,
            chunk_z,
            is_new_chunk,
        };
        mgr.dispatch_chunk_load(&ev);
    }
}

pub fn on_server_shutdown() {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = ServerShutdownEvent;
        mgr.dispatch_server_shutdown(&ev);
    }
}

pub fn on_world_save(world_name: &str) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = WorldSaveEvent {
            world_name: world_name.to_string(),
        };
        mgr.dispatch_world_save(&ev);
    }
}

pub fn on_chunk_unload(world_name: &str, chunk_x: i32, chunk_z: i32) {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ChunkUnloadEvent {
            world_name: world_name.to_string(),
            chunk_x,
            chunk_z,
            cancelled: false,
        };
        mgr.dispatch_chunk_unload(&mut ev);
    }
}

pub fn on_entity_spawn(entity_id: i32, entity_type: &str, world_name: &str, pos: [f64; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntitySpawnEvent {
            entity_id,
            entity_type: entity_type.to_string(),
            location: Location {
                world: Some(world_name.to_string()),
                x: pos[0],
                y: pos[1],
                z: pos[2],
                yaw: 0.0,
                pitch: 0.0,
            },
            cancelled: false,
        };
        mgr.dispatch_entity_spawn(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_entity_death(entity_id: i32, dropped_exp: i32) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = EntityDeathEvent {
            entity_id,
            killer_player: None,
            drops: Vec::new(),
            dropped_exp,
        };
        mgr.dispatch_entity_death(&ev);
    }
}

pub fn on_projectile_launch(entity_id: i32, shooter_entity_id: Option<i32>) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ProjectileLaunchEvent {
            entity_id,
            shooter_entity_id,
            cancelled: false,
        };
        mgr.dispatch_projectile_launch(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_projectile_hit(
    entity_id: i32,
    hit_entity_id: Option<i32>,
    hit_block: Option<[i32; 3]>,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ProjectileHitEvent {
            entity_id,
            hit_entity_id,
            hit_block: hit_block.map(|b| BlockPos {
                x: b[0],
                y: b[1],
                z: b[2],
            }),
            cancelled: false,
        };
        mgr.dispatch_projectile_hit(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_entity_explode(
    entity_id: i32,
    world_name: &str,
    center: [f64; 3],
    radius: f32,
    blocks: &[[i32; 3]],
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityExplodeEvent {
            entity_id,
            location: Location {
                world: Some(world_name.to_string()),
                x: center[0],
                y: center[1],
                z: center[2],
                yaw: 0.0,
                pitch: 0.0,
            },
            radius,
            affected_blocks: blocks
                .iter()
                .map(|b| BlockPos {
                    x: b[0],
                    y: b[1],
                    z: b[2],
                })
                .collect(),
            cancelled: false,
        };
        mgr.dispatch_entity_explode(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_sign_change(
    uuid: u128,
    name: &str,
    pos: [i32; 3],
    lines: &mut [String; 4],
    is_front: bool,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = SignChangeEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            lines: lines.clone(),
            is_front,
            cancelled: false,
        };
        mgr.dispatch_sign_change(&mut ev);
        *lines = ev.lines;
        return ev.cancelled;
    }
    false
}

pub fn on_craft_item(
    uuid: u128,
    name: &str,
    recipe_id: Option<&str>,
    item_id: i32,
    count: i32,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = CraftItemEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            recipe_id: recipe_id.map(str::to_string),
            result: quill_api::item::ItemStack::new(item_id, count),
            click_type: ClickType::Left,
            cancelled: false,
        };
        mgr.dispatch_craft_item(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_furnace_smelt(pos: [i32; 3], source_item_id: i32, result_item_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = FurnaceSmeltEvent {
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            source: quill_api::item::ItemStack::new(source_item_id, 1),
            result: quill_api::item::ItemStack::new(result_item_id, 1),
            cancelled: false,
        };
        mgr.dispatch_furnace_smelt(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_furnace_burn(pos: [i32; 3], fuel_item_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = FurnaceBurnEvent {
            pos: BlockPos::new(pos[0], pos[1], pos[2]),
            fuel: quill_api::item::ItemStack::new(fuel_item_id, 1),
            burn_time: 0,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_furnace_burn(e));
        return ev.cancelled;
    }
    false
}

pub fn on_brew(pos: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BrewEvent {
            pos: BlockPos::new(pos[0], pos[1], pos[2]),
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_brew(e));
        return ev.cancelled;
    }
    false
}

pub fn on_block_redstone(pos: [i32; 3], old_current: i32, new_current: i32) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = BlockRedstoneEvent {
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            old_current,
            new_current,
        };
        mgr.dispatch_block_redstone(&ev);
    }
}

pub fn on_block_piston_move(pos: [i32; 3], extend: bool, blocks: &[[i32; 3]]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let pos = BlockPos {
            x: pos[0],
            y: pos[1],
            z: pos[2],
        };
        let blocks = blocks
            .iter()
            .map(|b| BlockPos {
                x: b[0],
                y: b[1],
                z: b[2],
            })
            .collect();
        if extend {
            let mut ev = BlockPistonExtendEvent {
                pos,
                blocks,
                cancelled: false,
            };
            mgr.dispatch_block_piston_extend(&mut ev);
            return ev.cancelled;
        } else {
            let mut ev = BlockPistonRetractEvent {
                pos,
                blocks,
                cancelled: false,
            };
            mgr.dispatch_block_piston_retract(&mut ev);
            return ev.cancelled;
        }
    }
    false
}

pub fn on_food_level_change(uuid: u128, name: &str, food_level: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = FoodLevelChangeEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            food_level,
            cancelled: false,
        };
        mgr.dispatch_food_level_change(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_exp_change(uuid: u128, name: &str, amount: &mut i32) {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerExpChangeEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            amount: *amount,
        };
        mgr.dispatch_player_exp_change(&mut ev);
        *amount = ev.amount;
    }
}

pub fn on_player_level_change(uuid: u128, name: &str, from: i32, to: i32) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = PlayerLevelChangeEvent {
            player: PlayerRef::new(uuid, name),
            old_level: from,
            new_level: to,
        };
        mgr.dispatch_ordered(ev.name(), |p| p.on_player_level_change(&ev));
    }
}

pub fn on_entity_potion_effect(
    entity_id: i32,
    effect_id: i32,
    duration_ticks: i32,
    amplifier: i32,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityPotionEffectEvent {
            entity_id,
            effect_id,
            duration_ticks,
            amplifier,
            cancelled: false,
        };
        mgr.dispatch_entity_potion_effect(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_explosion_prime(radius: f32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ExplosionPrimeEvent {
            entity_id: -1,
            radius,
            fire: false,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_explosion_prime(e));
        return ev.cancelled;
    }
    false
}

pub fn on_entity_combust(entity_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityCombustEvent {
            entity_id,
            duration_secs: 0.0,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_entity_combust(e));
        return ev.cancelled;
    }
    false
}

pub fn on_entity_combust_by_entity(entity_id: i32, combuster_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityCombustByEntityEvent {
            entity_id,
            combuster_entity_id: combuster_id,
            duration_secs: 0.0,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_entity_combust_by_entity(e));
        return ev.cancelled;
    }
    false
}

pub fn on_entity_regain_health(entity_id: i32, amount: &mut f32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityRegainHealthEvent {
            entity_id,
            amount: *amount,
            reason: RegainReason::Custom,
            cancelled: false,
        };
        mgr.dispatch_entity_regain_health(&mut ev);
        *amount = ev.amount;
        return ev.cancelled;
    }
    false
}

pub fn on_block_spread(from: [i32; 3], to: [i32; 3], kind: &str) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        if mgr.plugin_count() == 0 {
            return false;
        }
        let mut ev = BlockSpreadEvent {
            from: quill_api::types::BlockPos::new(from[0], from[1], from[2]),
            to: quill_api::types::BlockPos::new(to[0], to[1], to[2]),
            kind: kind.to_string(),
            cancelled: false,
        };
        mgr.dispatch_block_spread(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_entity_change_block(
    entity_id: i32,
    player: Option<u128>,
    pos: [i32; 3],
    from_block: &str,
    to_block: &str,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        if mgr.plugin_count() == 0 {
            return false;
        }
        let player = player.map(|uuid| {
            quill_api::types::PlayerRef::new(
                uuid,
                find_player_name_by_uuid(uuid).unwrap_or_else(|| uuid.to_string()),
            )
        });
        let mut ev = EntityChangeBlockEvent {
            entity_id,
            player,
            pos: quill_api::types::BlockPos::new(pos[0], pos[1], pos[2]),
            from_block: from_block.to_string(),
            to_block: to_block.to_string(),
            cancelled: false,
        };
        mgr.dispatch_entity_change_block(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_harvest_block(
    uuid: u128,
    name: &str,
    pos: [i32; 3],
    block_state_id: i32,
    item: Option<quill_api::item::ItemStack>,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        if mgr.plugin_count() == 0 {
            return false;
        }
        let mut ev = PlayerHarvestBlockEvent {
            player: quill_api::types::PlayerRef::new(uuid, name),
            pos: quill_api::types::BlockPos::new(pos[0], pos[1], pos[2]),
            block_state_id,
            item,
            cancelled: false,
        };
        mgr.dispatch_player_harvest_block(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_entity_teleport(entity_id: i32, from: [f64; 3], to: [f64; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityTeleportEvent {
            entity_id,
            from: Location::new(from[0], from[1], from[2]),
            to: Location::new(to[0], to[1], to[2]),
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_entity_teleport(e));
        return ev.cancelled;
    }
    false
}

pub fn on_structure_grow(pos: [i32; 3], species: &str) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = StructureGrowEvent {
            pos: BlockPos::new(pos[0], pos[1], pos[2]),
            species: species.to_string(),
            blocks: Vec::new(),
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_structure_grow(e));
        return ev.cancelled;
    }
    false
}

pub fn on_player_resource_pack_status(player: u128, name: &str, status: i32) {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerResourcePackStatusEvent {
            player: PlayerRef::new(player, name),
            status: match status {
                0 => ResourcePackStatus::SuccessfullyLoaded,
                1 => ResourcePackStatus::Declined,
                2 => ResourcePackStatus::FailedDownload,
                3 => ResourcePackStatus::Accepted,
                _ => ResourcePackStatus::Accepted,
            },
        };
        mgr.dispatch_ordered(ev.name(), |p| p.on_player_resource_pack_status(&mut ev));
    }
}

pub fn on_player_advancement_done(uuid: u128, name: &str, advancement_id: &str) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = PlayerAdvancementDoneEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            advancement_id: advancement_id.to_string(),
        };
        mgr.dispatch_player_advancement_done(&ev);
    }
}

pub fn on_player_portal(
    uuid: u128,
    name: &str,
    from_dimension: &str,
    to_dimension: &str,
    cause: &str,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerPortalEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            from_dimension: from_dimension.to_string(),
            to_dimension: to_dimension.to_string(),
            cause: cause.to_string(),
            cancelled: false,
        };
        mgr.dispatch_player_portal(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_block_burn(pos: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockBurnEvent {
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            igniting_block: None,
            cancelled: false,
        };
        mgr.dispatch_block_burn(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_block_damage(uuid: u128, name: &str, pos: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockDamageEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            item: None,
            insta_break: false,
            cancelled: false,
        };
        mgr.dispatch_block_damage(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_block_explode(pos: [i32; 3], blocks: &[[i32; 3]]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockExplodeEvent {
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            yield_rate: 1.0,
            affected_blocks: blocks
                .iter()
                .map(|b| BlockPos {
                    x: b[0],
                    y: b[1],
                    z: b[2],
                })
                .collect(),
            cancelled: false,
        };
        mgr.dispatch_block_explode(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_block_from_to(from: [i32; 3], to: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockFromToEvent {
            from: BlockPos {
                x: from[0],
                y: from[1],
                z: from[2],
            },
            to: BlockPos {
                x: to[0],
                y: to[1],
                z: to[2],
            },
            cancelled: false,
        };
        mgr.dispatch_block_from_to(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_block_grow(pos: [i32; 3], new_block_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockGrowEvent {
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            new_block_id,
            cancelled: false,
        };
        mgr.dispatch_block_grow(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_block_fade(pos: [i32; 3], new_block_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockFadeEvent {
            pos: BlockPos::new(pos[0], pos[1], pos[2]),
            new_block_id,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_block_fade(e));
        return ev.cancelled;
    }
    false
}

pub fn on_block_form(pos: [i32; 3], new_block_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BlockFormEvent {
            pos: BlockPos::new(pos[0], pos[1], pos[2]),
            new_block_id,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_block_form(e));
        return ev.cancelled;
    }
    false
}

pub fn on_block_ignite(pos: [i32; 3], cause: &str, player: Option<u128>) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let cause = match cause {
            "spread" => IgniteCause::Spread,
            "flint_and_steel" => IgniteCause::FlintAndSteel,
            "lava" => IgniteCause::Lava,
            "lightning" => IgniteCause::Lightning,
            "fireball" => IgniteCause::Fireball,
            "explosion" => IgniteCause::Explosion,
            _ => IgniteCause::Unknown,
        };
        let mut ev = BlockIgniteEvent {
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            cause,
            igniting_player: player.map(|uuid| PlayerRef {
                uuid,
                name: String::new(),
            }),
            cancelled: false,
        };
        mgr.dispatch_block_ignite(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_broadcast_message(message: &mut String) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = BroadcastMessageEvent {
            message: message.clone(),
            recipients: Vec::new(),
            cancelled: false,
        };
        mgr.dispatch_broadcast_message(&mut ev);
        *message = ev.message;
        return ev.cancelled;
    }
    false
}

pub fn on_creature_spawn(
    entity_id: i32,
    entity_type: &str,
    world_name: &str,
    pos: [f64; 3],
    natural: bool,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = CreatureSpawnEvent {
            entity_id,
            entity_type: entity_type.to_string(),
            location: Location {
                world: Some(world_name.to_string()),
                x: pos[0],
                y: pos[1],
                z: pos[2],
                yaw: 0.0,
                pitch: 0.0,
            },
            spawn_reason: if natural {
                SpawnReason::Natural
            } else {
                SpawnReason::Custom
            },
            cancelled: false,
        };
        mgr.dispatch_creature_spawn(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_enchant_item(uuid: u128, name: &str, item_id: i32, count: i32, levels: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EnchantItemEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            item: quill_api::item::ItemStack::new(item_id, count),
            exp_level_cost: levels,
            button: 0,
            cancelled: false,
        };
        mgr.dispatch_enchant_item(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_entity_damage_by_block(entity_id: i32, damage: &mut f32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityDamageByBlockEvent {
            damager_block: Some(BlockPos { x: 0, y: 0, z: 0 }),
            target_entity_id: entity_id,
            cause: DamageCause::Custom,
            damage: *damage,
            cancelled: false,
        };
        mgr.dispatch_entity_damage_by_block(&mut ev);
        *damage = ev.damage;
        return ev.cancelled;
    }
    false
}

pub fn on_entity_damage_by_entity(
    damager_entity_id: i32,
    target_entity_id: i32,
    damage: &mut f32,
) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityDamageByEntityEvent {
            damager_entity_id,
            damager_player: None,
            target_entity_id,
            cause: DamageCause::EntityAttack,
            damage: *damage,
            cancelled: false,
        };
        mgr.dispatch_entity_damage_by_entity(&mut ev);
        *damage = ev.damage;
        return ev.cancelled;
    }
    false
}

pub fn on_entity_shoot_bow(entity_id: i32, projectile_entity_id: i32, force: f32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityShootBowEvent {
            entity_id,
            bow: quill_api::item::ItemStack::new(0, 1),
            projectile_entity_id,
            force,
            cancelled: false,
        };
        mgr.dispatch_entity_shoot_bow(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_entity_target(entity_id: i32, target_entity_id: Option<i32>) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = EntityTargetEvent {
            entity_id,
            target_entity_id,
            cancelled: false,
        };
        mgr.dispatch_entity_target(&mut ev);
        return ev.cancelled;
    }
    false
}

#[derive(Clone, Debug, Default)]
pub struct InventoryDragResult {
    pub cancelled: bool,
    pub cursor: Option<Option<quill_api::item::ItemStack>>,
}

pub fn on_inventory_drag(
    uuid: u128,
    name: &str,
    container_id: i32,
    slots: Vec<i16>,
    new_items: Vec<quill_api::item::ItemStack>,
    cursor: Option<quill_api::item::ItemStack>,
) -> InventoryDragResult {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = InventoryDragEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            container_id,
            slots,
            new_items,
            cursor: cursor.clone(),
            cancelled: false,
        };
        mgr.dispatch_inventory_drag(&mut ev);
        return InventoryDragResult {
            cancelled: ev.cancelled,
            cursor: (ev.cursor != cursor).then(|| ev.cursor.clone()),
        };
    }
    InventoryDragResult::default()
}

pub fn on_inventory_open(uuid: u128, name: &str, container_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = InventoryOpenEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            container_id,
            inventory_type: InventoryType::Chest,
            title: None,
            cancelled: false,
        };
        mgr.dispatch_inventory_open(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_item_spawn(entity_id: i32, item_id: i32, count: i32, pos: [f64; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ItemSpawnEvent {
            entity_id,
            item: quill_api::item::ItemStack::new(item_id, count),
            location: Location {
                world: None,
                x: pos[0],
                y: pos[1],
                z: pos[2],
                yaw: 0.0,
                pitch: 0.0,
            },
            cancelled: false,
        };
        mgr.dispatch_item_spawn(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_item_despawn(entity_id: i32, pos: [f64; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ItemDespawnEvent {
            entity_id,
            location: Location {
                x: pos[0],
                y: pos[1],
                z: pos[2],
                yaw: 0.0,
                pitch: 0.0,
                world: None,
            },
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_item_despawn(e));
        return ev.cancelled;
    }
    false
}

pub fn on_lightning_strike(world_name: &str, pos: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = LightningStrikeEvent {
            world_name: world_name.to_string(),
            pos: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            cancelled: false,
        };
        mgr.dispatch_lightning_strike(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_animation(uuid: u128, name: &str, off_hand: bool) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerAnimationEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            animation_type: if off_hand {
                PlayerAnimationType::OffHandArmSwing
            } else {
                PlayerAnimationType::ArmSwing
            },
            cancelled: false,
        };
        mgr.dispatch_player_animation(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_bed_enter(uuid: u128, name: &str, pos: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerBedEnterEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            bed: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
            cancelled: false,
        };
        mgr.dispatch_player_bed_enter(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_bed_leave(uuid: u128, name: &str, pos: [i32; 3]) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = PlayerBedLeaveEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            bed: BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            },
        };
        mgr.dispatch_player_bed_leave(&ev);
    }
}

pub fn on_player_interact_entity(uuid: u128, name: &str, target_entity_id: i32, hand: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerInteractEntityEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            target_entity_id,
            hand,
            cancelled: false,
        };
        mgr.dispatch_player_interact_entity(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_player_kick(uuid: u128, name: &str, reason: &str) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PlayerKickEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            reason: reason.to_string(),
            leave_message: None,
            cancelled: false,
        };
        mgr.dispatch_player_kick(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_portal_create(world_name: &str, pos: [i32; 3]) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PortalCreateEvent {
            world_name: world_name.to_string(),
            blocks: vec![BlockPos {
                x: pos[0],
                y: pos[1],
                z: pos[2],
            }],
            cancelled: false,
        };
        mgr.dispatch_portal_create(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_time_skip(world_name: &str, from: i64, to: i64) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = TimeSkipEvent {
            world_name: world_name.to_string(),
            skip_amount: to.saturating_sub(from),
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_time_skip(e));
        return ev.cancelled;
    }
    false
}

pub fn on_prepare_item_craft(
    uuid: u128,
    name: &str,
    result: &mut Option<quill_api::item::ItemStack>,
) {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = PrepareItemCraftEvent {
            player: PlayerRef {
                uuid,
                name: name.to_string(),
            },
            recipe_id: None,
            result: result.clone(),
        };
        mgr.dispatch_prepare_item_craft(&mut ev);
        *result = ev.result;
    }
}

static RECIPE_REGISTRY: OnceLock<quill_api::recipe::RecipeRegistry> = OnceLock::new();

pub fn recipe_registry() -> &'static quill_api::recipe::RecipeRegistry {
    RECIPE_REGISTRY.get_or_init(quill_api::recipe::RecipeRegistry::new)
}

pub fn register_shapeless_recipe(
    id: &str,
    result_item_id: i32,
    result_count: i32,
    custom_model_data: Option<i32>,
    custom_name: Option<&str>,
    ingredients: Vec<u32>,
) {
    let mut result = quill_api::item::ItemStack::new(result_item_id, result_count);
    result.custom_model_data = custom_model_data;
    result.custom_name = custom_name.map(str::to_string);
    let recipe = quill_api::recipe::ShapelessRecipe::new(id, result, ingredients);
    recipe_registry().register_shapeless(recipe);
}

pub fn register_shaped_recipe(
    id: &str,
    result_item_id: i32,
    result_count: i32,
    custom_model_data: Option<i32>,
    custom_name: Option<&str>,
    pattern: Vec<String>,
    key: Vec<(char, u32)>,
) {
    let mut result = quill_api::item::ItemStack::new(result_item_id, result_count);
    result.custom_model_data = custom_model_data;
    result.custom_name = custom_name.map(str::to_string);
    let mut recipe = quill_api::recipe::ShapedRecipe::new(id, result, pattern);
    for (ch, item_id) in key {
        recipe.set_ingredient(ch, item_id);
    }
    recipe_registry().register_shaped(recipe);
}

pub fn match_custom_recipe(grid: &[u32; 9]) -> Option<quill_api::item::ItemStack> {
    recipe_registry().match_grid(grid)
}

static PLAYER_HELD_ITEMS: OnceLock<RwLock<HashMap<u128, (i32, i32, i32)>>> = OnceLock::new();

fn held_items_map() -> &'static RwLock<HashMap<u128, (i32, i32, i32)>> {
    PLAYER_HELD_ITEMS.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_held_item(uuid: u128, item_id: i32, count: i32, custom_model_data: i32) {
    if let Ok(mut map) = held_items_map().write() {
        map.insert(uuid, (item_id, count, custom_model_data));
    }
}

pub fn get_player_held_item(uuid: u128) -> (i32, i32, i32) {
    if let Ok(map) = held_items_map().read() {
        return map.get(&uuid).copied().unwrap_or((0, 0, 0));
    }
    (0, 0, 0)
}

static BLOCK_CACHE: OnceLock<RwLock<HashMap<(i32, i32, i32), i32>>> = OnceLock::new();

fn block_cache_map() -> &'static RwLock<HashMap<(i32, i32, i32), i32>> {
    BLOCK_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_block_cache(x: i32, y: i32, z: i32, state_id: i32) {
    if let Ok(mut map) = block_cache_map().write() {
        if map.len() > 2_000_000 {
            map.clear();
        }
        map.insert((x, y, z), state_id);
    }
}

pub fn get_block(x: i32, y: i32, z: i32) -> i32 {
    if let Ok(map) = block_cache_map().read() {
        return map.get(&(x, y, z)).copied().unwrap_or(0);
    }
    0
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerQueryState {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub food: i32,
}

static PLAYER_QUERY_STATES: OnceLock<RwLock<HashMap<u128, PlayerQueryState>>> = OnceLock::new();
static PLAYER_INVENTORIES: OnceLock<
    RwLock<HashMap<u128, Vec<Option<quill_api::item::ItemStack>>>>,
> = OnceLock::new();
static PLAYER_MENU_CONTENTS: OnceLock<
    RwLock<HashMap<u128, Vec<Option<quill_api::item::ItemStack>>>>,
> = OnceLock::new();
static PLAYER_EXTRA_INVENTORIES: OnceLock<RwLock<HashMap<u128, PlayerExtraInventory>>> =
    OnceLock::new();
static PLAYER_CURSORS: OnceLock<RwLock<HashMap<u128, Option<quill_api::item::ItemStack>>>> =
    OnceLock::new();
static PLAYER_ATTRIBUTES: OnceLock<RwLock<HashMap<u128, HashMap<String, f64>>>> = OnceLock::new();
static ENTITY_ATTRIBUTES: OnceLock<RwLock<HashMap<i32, HashMap<String, f64>>>> = OnceLock::new();
static BLOCK_ENTITY_SNAPSHOT: OnceLock<RwLock<HashMap<(i32, i32, i32), serde_json::Value>>> =
    OnceLock::new();

#[derive(Clone, Debug, serde::Serialize)]
pub struct PlayerExtraInventory {
    pub armor: Vec<Option<quill_api::item::ItemStack>>,
    pub offhand: Option<quill_api::item::ItemStack>,
    pub ender_chest: Vec<Option<quill_api::item::ItemStack>>,
}

fn player_query_states() -> &'static RwLock<HashMap<u128, PlayerQueryState>> {
    PLAYER_QUERY_STATES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_state(
    uuid: u128,
    x: f64,
    y: f64,
    z: f64,
    yaw: f32,
    pitch: f32,
    health: f32,
    food: i32,
) {
    if let Ok(mut map) = player_query_states().write() {
        map.insert(
            uuid,
            PlayerQueryState {
                x,
                y,
                z,
                yaw,
                pitch,
                health,
                food,
            },
        );
    }
}

pub fn get_player_position(uuid: u128) -> Option<(f64, f64, f64, f32, f32)> {
    let map = player_query_states().read().ok()?;
    let p = map.get(&uuid)?;
    Some((p.x, p.y, p.z, p.yaw, p.pitch))
}

pub fn get_player_health(uuid: u128) -> Option<(f32, i32)> {
    let map = player_query_states().read().ok()?;
    let p = map.get(&uuid)?;
    Some((p.health, p.food))
}

fn player_inventories() -> &'static RwLock<HashMap<u128, Vec<Option<quill_api::item::ItemStack>>>> {
    PLAYER_INVENTORIES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_inventory_snapshot(uuid: u128, slots: Vec<Option<quill_api::item::ItemStack>>) {
    if let Ok(mut map) = player_inventories().write() {
        map.insert(uuid, slots);
    }
}

pub fn get_player_inventory(uuid: u128) -> Option<Vec<Option<quill_api::item::ItemStack>>> {
    player_inventories().read().ok()?.get(&uuid).cloned()
}

fn player_menu_contents() -> &'static RwLock<HashMap<u128, Vec<Option<quill_api::item::ItemStack>>>>
{
    PLAYER_MENU_CONTENTS.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_menu_contents(uuid: u128, slots: Vec<Option<quill_api::item::ItemStack>>) {
    if let Ok(mut map) = player_menu_contents().write() {
        map.insert(uuid, slots);
    }
}

pub fn clear_player_menu_contents(uuid: u128) {
    if let Ok(mut map) = player_menu_contents().write() {
        map.remove(&uuid);
    }
}

pub fn get_player_menu_contents(uuid: u128) -> Option<Vec<Option<quill_api::item::ItemStack>>> {
    player_menu_contents().read().ok()?.get(&uuid).cloned()
}

fn player_cursors() -> &'static RwLock<HashMap<u128, Option<quill_api::item::ItemStack>>> {
    PLAYER_CURSORS.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_cursor_snapshot(uuid: u128, item: Option<quill_api::item::ItemStack>) {
    if let Ok(mut map) = player_cursors().write() {
        map.insert(uuid, item);
    }
}

pub fn get_player_cursor(uuid: u128) -> Option<quill_api::item::ItemStack> {
    player_cursors().read().ok()?.get(&uuid).cloned().flatten()
}

fn player_attributes() -> &'static RwLock<HashMap<u128, HashMap<String, f64>>> {
    PLAYER_ATTRIBUTES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_attributes_snapshot(uuid: u128, attributes: HashMap<String, f64>) {
    if let Ok(mut map) = player_attributes().write() {
        map.insert(uuid, attributes);
    }
}

pub fn get_player_attribute(uuid: u128, attribute: &str) -> Option<f64> {
    let map = player_attributes().read().ok()?;
    let attributes = map.get(&uuid)?;
    attribute_value(attributes, attribute)
}

fn attribute_value(attributes: &HashMap<String, f64>, attribute: &str) -> Option<f64> {
    attributes.get(attribute).copied().or_else(|| {
        let short = attribute.strip_prefix("minecraft:").unwrap_or(attribute);
        attributes
            .get(short)
            .or_else(|| {
                let full = format!("minecraft:{short}");
                attributes.get(&full)
            })
            .copied()
    })
}

fn entity_attributes() -> &'static RwLock<HashMap<i32, HashMap<String, f64>>> {
    ENTITY_ATTRIBUTES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_entity_attributes_snapshot(id: i32, attributes: HashMap<String, f64>) {
    if let Ok(mut map) = entity_attributes().write() {
        map.insert(id, attributes);
    }
}

pub fn get_entity_attribute(id: i32, attribute: &str) -> Option<f64> {
    let map = entity_attributes().read().ok()?;
    let attributes = map.get(&id)?;
    attribute_value(attributes, attribute)
}

fn player_extra_inventories() -> &'static RwLock<HashMap<u128, PlayerExtraInventory>> {
    PLAYER_EXTRA_INVENTORIES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_player_extra_inventory(uuid: u128, value: PlayerExtraInventory) {
    if let Ok(mut map) = player_extra_inventories().write() {
        map.insert(uuid, value);
    }
}

pub fn get_player_extra_inventory(uuid: u128) -> Option<PlayerExtraInventory> {
    player_extra_inventories().read().ok()?.get(&uuid).cloned()
}

fn block_entity_snapshot() -> &'static RwLock<HashMap<(i32, i32, i32), serde_json::Value>> {
    BLOCK_ENTITY_SNAPSHOT.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn begin_block_entity_snapshot() {
    if let Ok(mut map) = block_entity_snapshot().write() {
        map.clear();
    }
}

pub fn set_block_entity_snapshot(pos: [i32; 3], nbt: serde_json::Value) {
    if let Ok(mut map) = block_entity_snapshot().write() {
        map.insert((pos[0], pos[1], pos[2]), nbt);
    }
}

pub fn get_block_entity_nbt(pos: [i32; 3]) -> Option<serde_json::Value> {
    block_entity_snapshot()
        .read()
        .ok()?
        .get(&(pos[0], pos[1], pos[2]))
        .cloned()
}

pub fn list_block_entities() -> Vec<(i32, i32, i32, serde_json::Value)> {
    block_entity_snapshot()
        .read()
        .map(|map| {
            map.iter()
                .map(|((x, y, z), value)| (*x, *y, *z, value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

static ACTIVE_CHUNK_GEN: OnceLock<Mutex<Vec<(usize, usize, usize, u32)>>> = OnceLock::new();

fn active_chunk_gen() -> &'static Mutex<Vec<(usize, usize, usize, u32)>> {
    ACTIVE_CHUNK_GEN.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn chunk_gen_set_block(x: i32, y: i32, z: i32, state_id: u32) {
    if (0..16).contains(&x)
        && (0..384).contains(&y)
        && (0..16).contains(&z)
        && let Ok(mut list) = active_chunk_gen().lock()
    {
        list.push((x as usize, y as usize, z as usize, state_id));
    }
}

pub fn on_chunk_generate(
    world_name: &str,
    chunk_x: i32,
    chunk_z: i32,
) -> Vec<(usize, usize, usize, u32)> {
    if let Ok(mut list) = active_chunk_gen().lock() {
        list.clear();
    }
    if let Some(generator) = world_manager()
        .get_world(world_name)
        .and_then(|d| d.generator_name)
        .and_then(|name| world_manager().get_generator(&name))
    {
        let mut buf = quill_api::world::ChunkBuffer::new();
        generator.generate_terrain(chunk_x, chunk_z, &mut buf);
        generator.decorate(chunk_x, chunk_z, &mut buf);
        let mut out = Vec::with_capacity(16 * 384 * 16);
        for y in 0..384 {
            for z in 0..16 {
                for x in 0..16 {
                    out.push((x, y, z, buf.get_block(x, y, z)));
                }
            }
        }
        return out;
    }
    let mut buf = quill_api::world::ChunkBuffer::new();
    let mut any_buf = false;
    if let Ok(mut mgr) = global_manager().lock()
        && mgr.plugin_count() > 0
    {
        for plugin in &mut mgr.plugins {
            plugin.on_chunk_generate(world_name, chunk_x, chunk_z, &mut buf);
            any_buf = true;
        }
    }
    let mut out = if let Ok(mut list) = active_chunk_gen().lock() {
        std::mem::take(&mut *list)
    } else {
        Vec::new()
    };
    if any_buf && out.is_empty() {
        for y in 0..384 {
            for z in 0..16 {
                for x in 0..16 {
                    let id = buf.get_block(x, y, z);
                    if id != 0 {
                        out.push((x, y, z, id));
                    }
                }
            }
        }
    }
    out
}

pub fn on_mob_ai_tick(entity_id: i32, kind: &str, pos: [f64; 3]) -> Option<[f64; 3]> {
    if let Ok(mut mgr) = global_manager().try_lock()
        && mgr.plugin_count() > 0
    {
        let alias = custom_entity_instances()
            .read()
            .ok()
            .and_then(|map| map.get(&entity_id).cloned());
        let reported_kind = alias.as_deref().unwrap_or(kind);
        for plugin in &mut mgr.plugins {
            if let Some(target) =
                plugin.on_mob_ai_tick(entity_id, reported_kind, pos[0], pos[1], pos[2])
            {
                return Some(target);
            }
        }
    }
    None
}

static BLOCK_CONTAINERS: OnceLock<RwLock<HashMap<(i32, i32, i32), Vec<(i32, i32)>>>> =
    OnceLock::new();

fn block_containers() -> &'static RwLock<HashMap<(i32, i32, i32), Vec<(i32, i32)>>> {
    BLOCK_CONTAINERS.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn set_block_container_cache(x: i32, y: i32, z: i32, slots: Vec<(i32, i32)>) {
    if let Ok(mut map) = block_containers().write() {
        if map.len() > 20_000 {
            map.clear();
        }
        map.insert((x, y, z), slots);
    }
}

pub fn get_block_container_size(x: i32, y: i32, z: i32) -> usize {
    if let Ok(map) = block_containers().read() {
        return map.get(&(x, y, z)).map(Vec::len).unwrap_or(0);
    }
    0
}

pub fn get_block_container_slot(x: i32, y: i32, z: i32, slot: usize) -> (i32, i32) {
    if let Ok(map) = block_containers().read() {
        return map
            .get(&(x, y, z))
            .and_then(|v| v.get(slot))
            .copied()
            .unwrap_or((0, 0));
    }
    (0, 0)
}

static WORLD_MANAGER: OnceLock<quill_api::world::WorldManager> = OnceLock::new();

pub fn world_manager() -> &'static quill_api::world::WorldManager {
    WORLD_MANAGER.get_or_init(quill_api::world::WorldManager::new)
}

#[derive(Clone, Debug)]
pub struct CustomItemDef {
    pub base_item: String,
    pub custom_name: Option<String>,
    pub custom_model_data: Option<i32>,
}

static CUSTOM_ITEMS: OnceLock<RwLock<HashMap<String, CustomItemDef>>> = OnceLock::new();
static CUSTOM_BLOCKS: OnceLock<RwLock<HashMap<String, CustomBlockDef>>> = OnceLock::new();
static CUSTOM_BLOCK_POSITIONS: OnceLock<RwLock<HashMap<(i32, i32, i32), String>>> = OnceLock::new();
static CUSTOM_ENTITIES: OnceLock<RwLock<HashMap<String, CustomEntityDef>>> = OnceLock::new();

#[derive(Clone, Debug)]
pub struct CustomBlockDef {
    pub base_state_id: u32,
    pub hardness: Option<f32>,
    pub drop_item: Option<String>,
    pub drop_count: u32,
}

#[derive(Clone, Debug)]
pub struct CustomEntityDef {
    pub base_entity: String,
    pub max_health: Option<f32>,
}

fn custom_items() -> &'static RwLock<HashMap<String, CustomItemDef>> {
    CUSTOM_ITEMS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn custom_blocks() -> &'static RwLock<HashMap<String, CustomBlockDef>> {
    CUSTOM_BLOCKS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn custom_block_positions() -> &'static RwLock<HashMap<(i32, i32, i32), String>> {
    CUSTOM_BLOCK_POSITIONS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn custom_entities() -> &'static RwLock<HashMap<String, CustomEntityDef>> {
    CUSTOM_ENTITIES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn register_custom_item(
    name: &str,
    base_item: &str,
    custom_name: Option<&str>,
    custom_model_data: Option<i32>,
) {
    if let Ok(mut map) = custom_items().write() {
        map.insert(
            name.to_string(),
            CustomItemDef {
                base_item: base_item.to_string(),
                custom_name: custom_name.map(str::to_string),
                custom_model_data,
            },
        );
    }
}

pub fn resolve_custom_item(name: &str) -> Option<CustomItemDef> {
    custom_items().read().ok()?.get(name).cloned()
}

pub fn register_custom_block(name: &str, base_state_id: u32) {
    register_custom_block_def(name, base_state_id, None, None, 0);
}

pub fn register_custom_block_def(
    name: &str,
    base_state_id: u32,
    hardness: Option<f32>,
    drop_item: Option<&str>,
    drop_count: u32,
) {
    if let Ok(mut map) = custom_blocks().write() {
        map.insert(
            name.to_string(),
            CustomBlockDef {
                base_state_id,
                hardness,
                drop_item: drop_item.map(str::to_string),
                drop_count,
            },
        );
    }
}

pub fn resolve_custom_block(name: &str) -> Option<u32> {
    custom_blocks()
        .read()
        .ok()?
        .get(name)
        .map(|d| d.base_state_id)
}

pub fn resolve_custom_block_def(name: &str) -> Option<CustomBlockDef> {
    custom_blocks().read().ok()?.get(name).cloned()
}

pub fn set_custom_block_hardness(name: &str, hardness: f32) {
    if let Ok(mut map) = custom_blocks().write()
        && let Some(def) = map.get_mut(name)
    {
        def.hardness = Some(hardness);
    }
}

pub fn set_custom_block_drops(name: &str, item_name: &str, count: u32) {
    if let Ok(mut map) = custom_blocks().write()
        && let Some(def) = map.get_mut(name)
    {
        def.drop_item = Some(item_name.to_string());
        def.drop_count = count;
    }
}

pub fn set_custom_block_pos(pos: [i32; 3], name: &str) {
    if let Ok(mut map) = custom_block_positions().write() {
        map.insert((pos[0], pos[1], pos[2]), name.to_string());
    }
    persist_custom_block_positions();
}

pub fn clear_custom_block_pos(pos: [i32; 3]) {
    if let Ok(mut map) = custom_block_positions().write() {
        map.remove(&(pos[0], pos[1], pos[2]));
    }
    persist_custom_block_positions();
}

fn persist_custom_block_positions() {
    let entries: Vec<((i32, i32, i32), String)> = custom_block_positions()
        .read()
        .map(|map| map.iter().map(|(pos, name)| (*pos, name.clone())).collect())
        .unwrap_or_default();
    if let Ok(text) = serde_json::to_string(&entries) {
        let dir = std::path::Path::new("plugins");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("custom_blocks.json"), text);
    }
}

fn load_custom_block_positions() {
    let path = std::path::Path::new("plugins").join("custom_blocks.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(entries) = serde_json::from_str::<Vec<((i32, i32, i32), String)>>(&text) else {
        return;
    };
    if let Ok(mut map) = custom_block_positions().write() {
        for (pos, name) in entries {
            map.insert(pos, name);
        }
    }
}

pub fn custom_block_at(pos: [i32; 3]) -> Option<CustomBlockDef> {
    let name = {
        let map = custom_block_positions().read().ok()?;
        map.get(&(pos[0], pos[1], pos[2]))?.clone()
    };
    resolve_custom_block_def(&name)
}

pub fn custom_block_hardness_at(pos: [i32; 3], default: f32) -> f32 {
    custom_block_at(pos)
        .and_then(|def| def.hardness)
        .unwrap_or(default)
}

pub fn custom_block_drops_at(pos: [i32; 3]) -> Option<(String, u32)> {
    custom_block_at(pos).and_then(|def| def.drop_item.map(|item| (item, def.drop_count.max(1))))
}

pub fn register_custom_entity(name: &str, base_entity: &str) {
    if let Ok(mut map) = custom_entities().write() {
        map.insert(
            name.to_string(),
            CustomEntityDef {
                base_entity: base_entity.to_string(),
                max_health: None,
            },
        );
    }
}

pub fn resolve_custom_entity(name: &str) -> Option<String> {
    custom_entities()
        .read()
        .ok()?
        .get(name)
        .map(|d| d.base_entity.clone())
}

pub fn resolve_custom_entity_def(name: &str) -> Option<CustomEntityDef> {
    custom_entities().read().ok()?.get(name).cloned()
}

pub fn set_custom_entity_health(name: &str, max_health: f32) {
    if let Ok(mut map) = custom_entities().write()
        && let Some(def) = map.get_mut(name)
    {
        def.max_health = Some(max_health);
    }
}

static WORLD_ROOT: OnceLock<RwLock<Option<String>>> = OnceLock::new();

fn world_root() -> &'static RwLock<Option<String>> {
    WORLD_ROOT.get_or_init(|| RwLock::new(None))
}

pub fn set_world_root(path: &str) {
    if let Ok(mut root) = world_root().write() {
        *root = Some(path.to_string());
    }
}

fn uuid_file_name(uuid: u128) -> String {
    let hex = format!("{uuid:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn tag_to_json(tag: &horizon_world::nbt::Tag) -> serde_json::Value {
    use horizon_world::nbt::Tag;
    use serde_json::Value;
    match tag {
        Tag::End => Value::Null,
        Tag::Byte(v) => Value::from(*v),
        Tag::Short(v) => Value::from(*v),
        Tag::Int(v) => Value::from(*v),
        Tag::Long(v) => Value::from(*v),
        Tag::Float(v) => serde_json::Number::from_f64(f64::from(f32::from_bits(*v)))
            .map(Value::Number)
            .unwrap_or(Value::Null),
        Tag::Double(v) => serde_json::Number::from_f64(f64::from_bits(*v))
            .map(Value::Number)
            .unwrap_or(Value::Null),
        Tag::ByteArray(v) => Value::Array(v.iter().map(|b| Value::from(*b)).collect()),
        Tag::String(v) => Value::String(v.to_string_lossy()),
        Tag::List(v) => Value::Array(v.iter().map(tag_to_json).collect()),
        Tag::Compound(v) => {
            let mut out = serde_json::Map::new();
            for (key, value) in v {
                out.insert(key.to_string_lossy(), tag_to_json(value));
            }
            Value::Object(out)
        }
        Tag::IntArray(v) => Value::Array(v.iter().map(|n| Value::from(*n)).collect()),
        Tag::LongArray(v) => Value::Array(v.iter().map(|n| Value::from(*n)).collect()),
    }
}

pub fn load_offline_player_data(uuid: u128) -> Option<serde_json::Value> {
    let root = world_root().read().ok()?.clone()?;
    let data_dir = std::path::Path::new(&root).join("players").join("data");
    let file = data_dir.join(format!("{}.dat", uuid_file_name(uuid)));
    let bytes = std::fs::read(&file)
        .or_else(|_| std::fs::read(file.with_extension("dat_old")))
        .ok()?;
    let raw = {
        use std::io::Read;
        let mut decoder = flate2::read::GzDecoder::new(bytes.as_slice());
        let mut out = Vec::new();
        if decoder.read_to_end(&mut out).is_ok() {
            out
        } else {
            bytes
        }
    };
    let (named, _) =
        horizon_world::nbt::read_named(&raw, horizon_world::nbt::Limits::saved()).ok()?;
    Some(tag_to_json(&named.tag))
}

pub fn write_offline_player_data(uuid: u128, snbt: &str) -> bool {
    let Some(root) = world_root().read().ok().and_then(|r| r.clone()) else {
        return false;
    };
    let Ok((tag, _)) = horizon_world::nbt::parse_snbt(snbt) else {
        return false;
    };
    let named = horizon_world::nbt::NamedTag {
        name: "".into(),
        tag,
    };
    let Ok(raw) = horizon_world::nbt::write_named(&named, horizon_world::nbt::Limits::saved())
    else {
        return false;
    };
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    if encoder.write_all(&raw).is_err() {
        return false;
    }
    let Ok(bytes) = encoder.finish() else {
        return false;
    };
    let dir = std::path::Path::new(&root).join("players").join("data");
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let path = dir.join(format!("{}.dat", uuid_file_name(uuid)));
    std::fs::write(path, bytes).is_ok()
}

fn run_io_with_timeout<T: Send + 'static>(
    timeout_ms: u64,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(std::time::Duration::from_millis(timeout_ms))
        .ok()
}

pub fn read_server_file(path: &str) -> Option<Vec<u8>> {
    let p = std::path::Path::new(path);
    if path.is_empty() || path.contains("..") || p.is_absolute() {
        return None;
    }
    let owned = p.to_path_buf();
    run_io_with_timeout(3000, move || std::fs::read(owned).ok()).flatten()
}

pub fn write_server_file(path: &str, data: &[u8]) -> bool {
    let p = std::path::Path::new(path);
    if path.is_empty() || path.contains("..") || p.is_absolute() {
        return false;
    }
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let owned = p.to_path_buf();
    let data = data.to_vec();
    run_io_with_timeout(3000, move || std::fs::write(owned, data).is_ok()).unwrap_or(false)
}

fn safe_sqlite_path(db: &str) -> Result<std::path::PathBuf, String> {
    if db.is_empty() || db.contains("..") || std::path::Path::new(db).is_absolute() {
        return Err("invalid database name".to_string());
    }
    let mut path = std::path::Path::new("plugins").join(db);
    if path.extension().is_none() {
        path.set_extension("db");
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    Ok(path)
}

fn sqlite_query_inner(db: &str, sql: &str) -> Result<serde_json::Value, String> {
    let path = safe_sqlite_path(db)?;
    let output = std::process::Command::new("sqlite3")
        .arg("-json")
        .arg(&path)
        .arg(sql)
        .output()
        .map_err(|e| format!("sqlite3 not available: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if text.trim().is_empty() {
        return Ok(serde_json::json!([]));
    }
    serde_json::from_str(&text).map_err(|e| format!("invalid sqlite output: {e}"))
}

pub fn sqlite_query(db: &str, sql: &str) -> Result<serde_json::Value, String> {
    let db = db.to_string();
    let sql = sql.to_string();
    match run_io_with_timeout(5000, move || sqlite_query_inner(&db, &sql)) {
        Some(result) => result,
        None => Err("sqlite query timed out".to_string()),
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct PlayerHistory {
    names: Vec<String>,
    ips: Vec<String>,
    last_seen: u64,
}

static PLAYER_HISTORY: OnceLock<RwLock<HashMap<u128, PlayerHistory>>> = OnceLock::new();

fn player_history() -> &'static RwLock<HashMap<u128, PlayerHistory>> {
    PLAYER_HISTORY.get_or_init(|| RwLock::new(HashMap::new()))
}

fn persist_player_history() {
    let snapshot = player_history()
        .read()
        .map(|map| map.clone())
        .unwrap_or_default();
    let entries: Vec<(String, PlayerHistory)> = snapshot
        .into_iter()
        .map(|(uuid, history)| (uuid.to_string(), history))
        .collect();
    if let Ok(text) = serde_json::to_string(&entries) {
        let dir = std::path::Path::new("plugins");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("player_history.json"), text);
    }
}

fn load_player_history() {
    let path = std::path::Path::new("plugins").join("player_history.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(entries) = serde_json::from_str::<Vec<(String, PlayerHistory)>>(&text) else {
        return;
    };
    if let Ok(mut map) = player_history().write() {
        for (uuid, history) in entries {
            if let Ok(uuid) = uuid.parse::<u128>() {
                map.insert(uuid, history);
            }
        }
    }
}

fn api_arg<'a>(args: &'a serde_json::Value, key: &str) -> Result<&'a serde_json::Value, String> {
    args.get(key)
        .ok_or_else(|| format!("missing argument: {key}"))
}

fn api_uuid(args: &serde_json::Value, key: &str) -> Result<u128, String> {
    match api_arg(args, key)? {
        serde_json::Value::String(s) => s.parse::<u128>().map_err(|_| format!("invalid uuid: {s}")),
        serde_json::Value::Number(n) => n
            .as_u64()
            .map(u128::from)
            .ok_or_else(|| "invalid uuid number".to_string()),
        _ => Err(format!("invalid uuid for {key}")),
    }
}

fn api_str<'a>(args: &'a serde_json::Value, key: &str) -> Result<&'a str, String> {
    api_arg(args, key)?
        .as_str()
        .ok_or_else(|| format!("invalid string for {key}"))
}

fn api_i64(args: &serde_json::Value, key: &str) -> Result<i64, String> {
    api_arg(args, key)?
        .as_i64()
        .ok_or_else(|| format!("invalid integer for {key}"))
}

fn api_f64(args: &serde_json::Value, key: &str) -> Result<f64, String> {
    api_arg(args, key)?
        .as_f64()
        .ok_or_else(|| format!("invalid number for {key}"))
}

pub fn api_op_names() -> Vec<&'static str> {
    vec![
        "get_block",
        "get_block_container_size",
        "get_block_container_slot",
        "get_player_position",
        "get_player_health",
        "get_player_inventory",
        "set_player_inventory_slot",
        "get_entity",
        "list_entities",
        "get_online_players",
        "get_known_names",
        "get_known_ips",
        "get_known_uuids_by_ip",
        "get_known_uuids_by_name",
        "find_known_uuid_by_name",
        "has_permission",
        "is_player_op",
        "get_player_prefix",
        "get_player_suffix",
        "get_player_groups",
        "pdc_set",
        "pdc_get",
        "pdc_delete",
        "pdc_keys",
        "economy_balance",
        "economy_set_balance",
        "economy_deposit",
        "economy_withdraw",
        "storage_get",
        "storage_set",
        "storage_delete",
        "storage_keys",
        "shared_get",
        "shared_set",
        "shared_delete",
        "create_custom_inventory",
        "remove_custom_inventory",
        "set_custom_inventory_slot",
        "get_custom_inventory_slot",
        "open_custom_inventory",
        "set_custom_inventory_interactive",
        "register_custom_item",
        "register_custom_block",
        "register_custom_entity",
        "set_custom_block_hardness",
        "set_custom_block_drops",
        "set_custom_entity_health",
        "set_death_keep",
        "load_offline_player_data",
        "write_offline_player_data",
        "read_server_file",
        "write_server_file",
        "list_worlds",
        "schedule_later",
        "schedule_timer",
        "schedule_async_later",
        "cancel_task",
        "get_menu_contents",
        "close_menu",
        "get_player_extra_inventory",
        "get_player_cursor",
        "set_player_cursor",
        "get_player_attribute",
        "set_player_attribute",
        "get_entity_attribute",
        "set_entity_attribute",
        "sqlite_query",
        "get_block_entity_nbt",
        "list_block_entities",
        "tcp_connect",
        "tcp_send",
        "tcp_recv",
        "tcp_close",
        "tcp_listen",
        "tcp_accept",
        "http_get",
        "http_post",
        "http_request",
        "http_result",
        "call_async",
        "async_result",
        "plugin_file_read",
        "plugin_file_write",
        "register_service",
        "unregister_service",
        "list_services",
        "fire_event",
        "call_service",
    ]
}

pub fn api_call(op: &str, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::json;
    match op {
        "get_block" => Ok(json!(get_block(
            api_i64(args, "x")? as i32,
            api_i64(args, "y")? as i32,
            api_i64(args, "z")? as i32,
        ))),
        "get_block_container_size" => Ok(json!(get_block_container_size(
            api_i64(args, "x")? as i32,
            api_i64(args, "y")? as i32,
            api_i64(args, "z")? as i32,
        ))),
        "get_block_container_slot" => {
            let (item, count) = get_block_container_slot(
                api_i64(args, "x")? as i32,
                api_i64(args, "y")? as i32,
                api_i64(args, "z")? as i32,
                api_i64(args, "slot")? as usize,
            );
            Ok(json!({ "item": item, "count": count }))
        }
        "get_player_position" => {
            let uuid = api_uuid(args, "uuid")?;
            Ok(match get_player_position(uuid) {
                Some((x, y, z, yaw, pitch)) => json!({
                    "x": x, "y": y, "z": z, "yaw": yaw, "pitch": pitch
                }),
                None => serde_json::Value::Null,
            })
        }
        "get_player_health" => {
            let uuid = api_uuid(args, "uuid")?;
            Ok(match get_player_health(uuid) {
                Some((health, food)) => json!({ "health": health, "food": food }),
                None => serde_json::Value::Null,
            })
        }
        "get_player_inventory" => {
            let uuid = api_uuid(args, "uuid")?;
            Ok(match get_player_inventory(uuid) {
                Some(inventory) => {
                    serde_json::to_value(inventory).unwrap_or(serde_json::Value::Null)
                }
                None => serde_json::Value::Null,
            })
        }
        "set_player_inventory_slot" => {
            let uuid = api_uuid(args, "uuid")?;
            let slot = api_i64(args, "slot")? as i32;
            let item = match args.get("item") {
                Some(serde_json::Value::Null) | None => None,
                Some(value) => Some(
                    serde_json::from_value::<quill_api::item::ItemStack>(value.clone())
                        .map_err(|e| format!("invalid item: {e}"))?,
                ),
            };
            crate::virtual_queue::set_player_inventory_slot(uuid, slot, item);
            Ok(json!(true))
        }
        "get_entity" => {
            let id = api_i64(args, "id")? as i32;
            Ok(match get_entity_snapshot(id) {
                Some(entity) => json!({
                    "id": entity.id,
                    "kind": entity.kind,
                    "x": entity.x,
                    "y": entity.y,
                    "z": entity.z,
                    "health": entity.health,
                }),
                None => serde_json::Value::Null,
            })
        }
        "list_entities" => {
            let list: Vec<serde_json::Value> = list_entity_snapshots()
                .into_iter()
                .map(|entity| {
                    json!({
                        "id": entity.id,
                        "kind": entity.kind,
                        "x": entity.x,
                        "y": entity.y,
                        "z": entity.z,
                        "health": entity.health,
                    })
                })
                .collect();
            Ok(serde_json::Value::Array(list))
        }
        "get_online_players" => Ok(json!(get_online_player_names())),
        "get_known_names" => Ok(json!(get_known_names(api_uuid(args, "uuid")?))),
        "get_known_ips" => Ok(json!(get_known_ips(api_uuid(args, "uuid")?))),
        "get_known_uuids_by_ip" => Ok(json!(
            get_known_uuids_by_ip(api_str(args, "ip")?)
                .into_iter()
                .map(|u| u.to_string())
                .collect::<Vec<_>>()
        )),
        "get_known_uuids_by_name" => Ok(json!(
            get_known_uuids_by_name(api_str(args, "name")?)
                .into_iter()
                .map(|u| u.to_string())
                .collect::<Vec<_>>()
        )),
        "find_known_uuid_by_name" => Ok(json!(
            find_known_uuid_by_name(api_str(args, "name")?).map(|u| u.to_string())
        )),
        "has_permission" => Ok(json!(has_permission(
            api_uuid(args, "uuid")?,
            api_str(args, "node")?
        ))),
        "is_player_op" => Ok(json!(is_player_op(api_uuid(args, "uuid")?))),
        "get_player_prefix" => Ok(json!(get_player_prefix(api_uuid(args, "uuid")?))),
        "get_player_suffix" => Ok(json!(get_player_suffix(api_uuid(args, "uuid")?))),
        "get_player_groups" => Ok(json!(get_player_groups(api_uuid(args, "uuid")?))),
        "pdc_set" => {
            pdc_set(
                api_str(args, "scope")?,
                api_str(args, "key")?,
                args.get("value")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            );
            Ok(json!(true))
        }
        "pdc_get" => Ok(pdc_get(api_str(args, "scope")?, api_str(args, "key")?)
            .unwrap_or(serde_json::Value::Null)),
        "pdc_delete" => Ok(json!(pdc_delete(
            api_str(args, "scope")?,
            api_str(args, "key")?
        ))),
        "pdc_keys" => Ok(json!(pdc_keys(api_str(args, "scope")?))),
        "economy_balance" => Ok(json!(economy_balance(api_uuid(args, "uuid")?))),
        "economy_set_balance" => {
            economy_set_balance(api_uuid(args, "uuid")?, api_f64(args, "amount")?);
            Ok(json!(true))
        }
        "economy_deposit" => Ok(json!(economy_deposit(
            api_uuid(args, "uuid")?,
            api_f64(args, "amount")?
        ))),
        "economy_withdraw" => Ok(json!(economy_withdraw(
            api_uuid(args, "uuid")?,
            api_f64(args, "amount")?
        ))),
        "storage_get" => Ok(json!(crate::storage::storage_get(
            api_str(args, "plugin")?,
            api_str(args, "key")?
        ))),
        "storage_set" => {
            crate::storage::storage_set(
                api_str(args, "plugin")?,
                api_str(args, "key")?,
                api_str(args, "value")?,
            );
            Ok(json!(true))
        }
        "storage_delete" => Ok(json!(crate::storage::storage_delete(
            api_str(args, "plugin")?,
            api_str(args, "key")?
        ))),
        "storage_keys" => Ok(json!(crate::storage::storage_keys(api_str(
            args, "plugin"
        )?))),
        "shared_get" => Ok(shared_get_str(api_str(args, "key")?)
            .map(serde_json::Value::String)
            .unwrap_or(serde_json::Value::Null)),
        "shared_set" => {
            shared_set_str(api_str(args, "key")?, api_str(args, "value")?);
            Ok(json!(true))
        }
        "shared_delete" => Ok(json!(shared_delete(api_str(args, "key")?))),
        "create_custom_inventory" => {
            create_custom_inventory(
                api_i64(args, "id")? as i32,
                api_i64(args, "size")? as usize,
                api_str(args, "title")?,
            );
            Ok(json!(true))
        }
        "remove_custom_inventory" => {
            Ok(json!(remove_custom_inventory(api_i64(args, "id")? as i32)))
        }
        "set_custom_inventory_slot" => {
            let item = match args.get("item") {
                Some(serde_json::Value::Null) | None => None,
                Some(value) => Some(
                    serde_json::from_value::<quill_api::item::ItemStack>(value.clone())
                        .map_err(|e| format!("invalid item: {e}"))?,
                ),
            };
            set_custom_inventory_slot(
                api_i64(args, "id")? as i32,
                api_i64(args, "slot")? as usize,
                item,
            );
            Ok(json!(true))
        }
        "get_custom_inventory_slot" => {
            let item = get_custom_inventory_slot(
                api_i64(args, "id")? as i32,
                api_i64(args, "slot")? as usize,
            );
            Ok(serde_json::to_value(item).unwrap_or(serde_json::Value::Null))
        }
        "open_custom_inventory" => {
            open_custom_inventory(
                api_uuid(args, "uuid")?,
                api_i64(args, "id")? as i32,
                args.get("menu_type").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            );
            Ok(json!(true))
        }
        "set_custom_inventory_interactive" => {
            set_custom_inventory_interactive(
                api_i64(args, "id")? as i32,
                args.get("interactive")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            );
            Ok(json!(true))
        }
        "register_custom_item" => {
            register_custom_item(
                api_str(args, "name")?,
                api_str(args, "base_item")?,
                args.get("custom_name").and_then(|v| v.as_str()),
                args.get("custom_model_data")
                    .and_then(|v| v.as_i64())
                    .map(|v| v as i32),
            );
            Ok(json!(true))
        }
        "register_custom_block" => {
            register_custom_block(api_str(args, "name")?, api_i64(args, "state_id")? as u32);
            Ok(json!(true))
        }
        "register_custom_entity" => {
            register_custom_entity(api_str(args, "name")?, api_str(args, "base_entity")?);
            Ok(json!(true))
        }
        "set_custom_block_hardness" => {
            set_custom_block_hardness(api_str(args, "name")?, api_f64(args, "hardness")? as f32);
            Ok(json!(true))
        }
        "set_custom_block_drops" => {
            set_custom_block_drops(
                api_str(args, "name")?,
                api_str(args, "item")?,
                args.get("count").and_then(|v| v.as_u64()).unwrap_or(1) as u32,
            );
            Ok(json!(true))
        }
        "set_custom_entity_health" => {
            set_custom_entity_health(api_str(args, "name")?, api_f64(args, "health")? as f32);
            Ok(json!(true))
        }
        "set_death_keep" => {
            set_death_keep(
                api_uuid(args, "uuid")?,
                args.get("keep_inventory")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                args.get("keep_level")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            );
            Ok(json!(true))
        }
        "load_offline_player_data" => Ok(
            load_offline_player_data(api_uuid(args, "uuid")?).unwrap_or(serde_json::Value::Null)
        ),
        "write_offline_player_data" => Ok(json!(write_offline_player_data(
            api_uuid(args, "uuid")?,
            api_str(args, "snbt")?
        ))),
        "read_server_file" => Ok(match read_server_file(api_str(args, "path")?) {
            Some(bytes) => json!(String::from_utf8_lossy(&bytes).into_owned()),
            None => serde_json::Value::Null,
        }),
        "write_server_file" => Ok(json!(write_server_file(
            api_str(args, "path")?,
            api_str(args, "data")?.as_bytes()
        ))),
        "list_worlds" => Ok(json!(list_worlds())),
        "schedule_later" => Ok(json!(schedule_later(
            api_str(args, "plugin")?,
            api_str(args, "callback")?,
            args.get("delay_ticks")
                .and_then(|v| v.as_u64())
                .unwrap_or(1),
        ))),
        "schedule_timer" => Ok(json!(schedule_timer(
            api_str(args, "plugin")?,
            api_str(args, "callback")?,
            args.get("delay_ticks")
                .and_then(|v| v.as_u64())
                .unwrap_or(1),
            args.get("period_ticks")
                .and_then(|v| v.as_u64())
                .unwrap_or(1),
        ))),
        "schedule_async_later" => {
            schedule_async_later(
                api_str(args, "plugin")?,
                api_str(args, "callback")?,
                args.get("delay_ms").and_then(|v| v.as_u64()).unwrap_or(0),
            );
            Ok(json!(true))
        }
        "cancel_task" => Ok(json!(cancel_task(
            args.get("id").and_then(|v| v.as_u64()).unwrap_or(0)
        ))),
        "get_menu_contents" => {
            let uuid = api_uuid(args, "uuid")?;
            Ok(match get_player_menu_contents(uuid) {
                Some(contents) => serde_json::to_value(contents).unwrap_or(serde_json::Value::Null),
                None => serde_json::Value::Null,
            })
        }
        "close_menu" => {
            let uuid = api_uuid(args, "uuid")?;
            crate::virtual_queue::close_menu(uuid);
            Ok(json!(true))
        }
        "get_player_extra_inventory" => {
            let uuid = api_uuid(args, "uuid")?;
            Ok(match get_player_extra_inventory(uuid) {
                Some(value) => serde_json::to_value(value).unwrap_or(serde_json::Value::Null),
                None => serde_json::Value::Null,
            })
        }
        "get_player_cursor" => Ok(
            serde_json::to_value(get_player_cursor(api_uuid(args, "uuid")?))
                .unwrap_or(serde_json::Value::Null),
        ),
        "set_player_cursor" => {
            let item = match args.get("item") {
                Some(serde_json::Value::Null) | None => None,
                Some(value) => Some(
                    serde_json::from_value::<quill_api::item::ItemStack>(value.clone())
                        .map_err(|e| format!("invalid item: {e}"))?,
                ),
            };
            crate::virtual_queue::push_action(
                quill_api::virtual_world::VirtualAction::SetPlayerCursor {
                    player_uuid: api_uuid(args, "uuid")?,
                    item,
                },
            );
            Ok(json!(true))
        }
        "get_player_attribute" => Ok(get_player_attribute(
            api_uuid(args, "uuid")?,
            api_str(args, "attribute")?,
        )
        .map(serde_json::Value::from)
        .unwrap_or(serde_json::Value::Null)),
        "set_player_attribute" => {
            crate::virtual_queue::push_action(
                quill_api::virtual_world::VirtualAction::SetPlayerAttribute {
                    player_uuid: api_uuid(args, "uuid")?,
                    attribute: api_str(args, "attribute")?.to_string(),
                    value: api_f64(args, "value")?,
                },
            );
            Ok(json!(true))
        }
        "get_entity_attribute" => Ok(get_entity_attribute(
            api_i64(args, "id")? as i32,
            api_str(args, "attribute")?,
        )
        .map(serde_json::Value::from)
        .unwrap_or(serde_json::Value::Null)),
        "set_entity_attribute" => {
            crate::virtual_queue::push_action(
                quill_api::virtual_world::VirtualAction::SetEntityAttribute {
                    entity_id: api_i64(args, "id")? as i32,
                    attribute: api_str(args, "attribute")?.to_string(),
                    value: api_f64(args, "value")?,
                },
            );
            Ok(json!(true))
        }
        "sqlite_query" => sqlite_query(api_str(args, "db")?, api_str(args, "sql")?),
        "get_block_entity_nbt" => Ok(get_block_entity_nbt([
            api_i64(args, "x")? as i32,
            api_i64(args, "y")? as i32,
            api_i64(args, "z")? as i32,
        ])
        .unwrap_or(serde_json::Value::Null)),
        "list_block_entities" => Ok(serde_json::Value::Array(
            list_block_entities()
                .into_iter()
                .map(|(x, y, z, nbt)| json!({ "x": x, "y": y, "z": z, "nbt": nbt }))
                .collect(),
        )),
        "tcp_connect" => {
            let id = crate::net::tcp_connect(
                api_str(args, "host")?,
                api_i64(args, "port")? as u16,
                args.get("timeout_ms")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(5000),
            )?;
            Ok(json!(id.to_string()))
        }
        "tcp_send" => {
            let id = api_i64(args, "id")? as u64;
            let data: Vec<u8> = match args.get("data") {
                Some(serde_json::Value::String(s)) => s.as_bytes().to_vec(),
                Some(serde_json::Value::Array(items)) => items
                    .iter()
                    .filter_map(|v| v.as_u64().map(|n| n as u8))
                    .collect(),
                _ => return Err("missing data".to_string()),
            };
            Ok(json!(crate::net::tcp_send(id, &data)?))
        }
        "tcp_recv" => {
            let id = api_i64(args, "id")? as u64;
            let max_len = args.get("max_len").and_then(|v| v.as_u64()).unwrap_or(4096) as usize;
            let timeout_ms = args
                .get("timeout_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(5000);
            Ok(json!(crate::net::tcp_recv(id, max_len, timeout_ms)?))
        }
        "tcp_close" => {
            let id = api_i64(args, "id")? as u64;
            Ok(json!(crate::net::tcp_close(id)))
        }
        "tcp_listen" => {
            let id = crate::net::tcp_listen(api_str(args, "host")?, api_i64(args, "port")? as u16)?;
            Ok(json!(id.to_string()))
        }
        "tcp_accept" => {
            let id = api_i64(args, "id")? as u64;
            let timeout_ms = args
                .get("timeout_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(5000);
            let conn = crate::net::tcp_accept(id, timeout_ms)?;
            Ok(json!(conn.to_string()))
        }
        "http_get" => Ok(json!(http_request_async(
            api_str(args, "plugin")?,
            "GET",
            api_str(args, "url")?,
            None,
            api_str(args, "callback")?,
        ))),
        "http_post" => Ok(json!(http_request_async(
            api_str(args, "plugin")?,
            "POST",
            api_str(args, "url")?,
            Some(
                args.get("body")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            ),
            api_str(args, "callback")?,
        ))),
        "http_request" => {
            let headers = args
                .get("headers")
                .and_then(|value| value.as_object())
                .map(|object| {
                    object
                        .iter()
                        .filter_map(|(key, value)| {
                            value.as_str().map(|value| (key.clone(), value.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let timeout_ms = args
                .get("timeout_ms")
                .and_then(|value| value.as_u64())
                .unwrap_or(10_000);
            Ok(json!(http_request_async_options(
                api_str(args, "plugin")?,
                api_str(args, "method")?,
                api_str(args, "url")?,
                headers,
                args.get("body")
                    .and_then(|value| value.as_str())
                    .map(str::to_string),
                timeout_ms,
                api_str(args, "callback")?,
            )))
        }
        "http_result" => Ok(
            take_http_result(api_str(args, "plugin")?, api_str(args, "callback")?)
                .unwrap_or(serde_json::Value::Null),
        ),
        "call_async" => Ok(json!(call_async(
            api_str(args, "plugin")?,
            api_str(args, "callback")?,
            api_str(args, "op")?,
            args.get("args").cloned().unwrap_or(serde_json::Value::Null),
        ))),
        "async_result" => Ok(take_async_result(
            api_str(args, "plugin")?,
            api_str(args, "callback")?,
        )
        .unwrap_or(serde_json::Value::Null)),
        "plugin_file_read" => Ok(
            match load_plugin_file(api_str(args, "plugin")?, api_str(args, "path")?) {
                Some(bytes) => json!(String::from_utf8_lossy(&bytes).into_owned()),
                None => serde_json::Value::Null,
            },
        ),
        "plugin_file_write" => Ok(json!(save_plugin_file(
            api_str(args, "plugin")?,
            api_str(args, "path")?,
            api_str(args, "data")?.as_bytes(),
        ))),
        "register_service" => {
            register_service(args)?;
            Ok(json!(true))
        }
        "unregister_service" => Ok(json!(unregister_service(args)?)),
        "list_services" => Ok(json!(list_services())),
        "fire_event" => Ok(json!(fire_event(args)?)),
        "call_service" => Ok(json!(call_service(args)?)),
        other => Err(format!("unknown op: {other}")),
    }
}

fn item_json(item: Option<&quill_api::item::ItemStack>) -> String {
    item.map(|item| serde_json::to_string(item).unwrap_or_default())
        .unwrap_or_default()
}

fn item_from_json(text: &str) -> Option<quill_api::item::ItemStack> {
    if text.is_empty() {
        return None;
    }
    serde_json::from_str(text).ok()
}

fn dispatch_raw_locked(manager: &mut PluginManager, name: &str, payload: &str) {
    let order = manager.sorted_plugin_indices(name);
    for (idx, _) in order {
        begin_plugin_call_for(&manager.plugins[idx].metadata().name);
        manager.plugins[idx].on_raw_event(name, payload);
        end_plugin_call();
    }
}

pub fn on_raw_event(name: &str, payload: serde_json::Value) {
    let payload = payload.to_string();
    if let Ok(mut manager) = global_manager().lock()
        && manager.plugin_count() > 0
    {
        dispatch_raw_locked(&mut manager, name, &payload);
    }
}

pub fn record_player_history(uuid: u128, name: &str, address: &str) {
    if name.is_empty() && address.is_empty() {
        return;
    }
    let changed = if let Ok(mut map) = player_history().write() {
        let history = map.entry(uuid).or_default();
        let mut changed = false;
        if !name.is_empty() && !history.names.iter().any(|n| n == name) {
            history.names.push(name.to_string());
            changed = true;
        }
        if !address.is_empty() && !history.ips.iter().any(|ip| ip == address) {
            history.ips.push(address.to_string());
            changed = true;
        }
        history.last_seen = now_ms();
        changed
    } else {
        false
    };
    if changed {
        persist_player_history();
    }
}

pub fn find_known_uuid_by_name(name: &str) -> Option<u128> {
    let map = player_history().read().ok()?;
    map.iter().find_map(|(uuid, history)| {
        history
            .names
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
            .then_some(*uuid)
    })
}

pub fn get_known_names(uuid: u128) -> Vec<String> {
    player_history()
        .read()
        .ok()
        .and_then(|map| map.get(&uuid).map(|h| h.names.clone()))
        .unwrap_or_default()
}

pub fn get_known_ips(uuid: u128) -> Vec<String> {
    player_history()
        .read()
        .ok()
        .and_then(|map| map.get(&uuid).map(|h| h.ips.clone()))
        .unwrap_or_default()
}

pub fn get_known_uuids_by_ip(ip: &str) -> Vec<u128> {
    player_history()
        .read()
        .map(|map| {
            map.iter()
                .filter(|(_, history)| history.ips.iter().any(|known| known == ip))
                .map(|(uuid, _)| *uuid)
                .collect()
        })
        .unwrap_or_default()
}

pub fn get_known_uuids_by_name(name: &str) -> Vec<u128> {
    player_history()
        .read()
        .map(|map| {
            map.iter()
                .filter(|(_, history)| {
                    history
                        .names
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(name))
                })
                .map(|(uuid, _)| *uuid)
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct EntityQueryState {
    pub id: i32,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub health: f32,
}

static ENTITY_SNAPSHOT: OnceLock<RwLock<HashMap<i32, EntityQueryState>>> = OnceLock::new();
static CUSTOM_ENTITY_INSTANCES: OnceLock<RwLock<HashMap<i32, String>>> = OnceLock::new();

fn entity_snapshot() -> &'static RwLock<HashMap<i32, EntityQueryState>> {
    ENTITY_SNAPSHOT.get_or_init(|| RwLock::new(HashMap::new()))
}

fn custom_entity_instances() -> &'static RwLock<HashMap<i32, String>> {
    CUSTOM_ENTITY_INSTANCES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn begin_entity_snapshot() {
    if let Ok(mut map) = entity_snapshot().write() {
        map.clear();
    }
    if let Ok(mut map) = entity_attributes().write() {
        map.clear();
    }
}

pub fn push_entity_snapshot(id: i32, kind: &str, x: f64, y: f64, z: f64, health: f32) {
    if let Ok(mut map) = entity_snapshot().write() {
        map.insert(
            id,
            EntityQueryState {
                id,
                kind: kind.to_string(),
                x,
                y,
                z,
                health,
            },
        );
    }
}

pub fn get_entity_snapshot(id: i32) -> Option<EntityQueryState> {
    entity_snapshot().read().ok()?.get(&id).cloned()
}

pub fn list_entity_snapshots() -> Vec<EntityQueryState> {
    entity_snapshot()
        .read()
        .map(|map| map.values().cloned().collect())
        .unwrap_or_default()
}

pub fn register_custom_entity_instance(entity_id: i32, name: &str) {
    if let Ok(mut map) = custom_entity_instances().write() {
        map.insert(entity_id, name.to_string());
    }
}

pub fn on_custom_block_tick(world_name: &str) {
    let positions: Vec<([i32; 3], String)> = custom_block_positions()
        .read()
        .map(|map| {
            map.iter()
                .map(|((x, y, z), name)| ([*x, *y, *z], name.clone()))
                .collect()
        })
        .unwrap_or_default();
    if positions.is_empty() {
        return;
    }
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() == 0 {
            return;
        }
        for (pos, name) in positions {
            let order = manager.sorted_plugin_indices("CustomBlockTickEvent");
            for (idx, _) in order {
                begin_plugin_call_for(&manager.plugins[idx].metadata().name);
                manager.plugins[idx].on_custom_block_tick(&name, world_name, pos);
                end_plugin_call();
            }
        }
    }
}

pub fn register_world(name: &str, dimension_type: &str, seed: u64, generator: Option<&str>) {
    world_manager().register_world(quill_api::world::WorldDescriptor {
        name: name.to_string(),
        dimension_type: dimension_type.to_string(),
        seed,
        generator_name: generator.map(str::to_string),
    });
}

pub fn list_worlds() -> Vec<String> {
    world_manager().list_worlds()
}

fn safe_plugin_file_path(plugin_name: &str, filename: &str) -> Option<std::path::PathBuf> {
    if plugin_name.is_empty()
        || filename.is_empty()
        || plugin_name.contains("..")
        || plugin_name.contains('/')
        || plugin_name.contains('\\')
        || filename.contains("..")
        || filename.contains('/')
        || filename.contains('\\')
    {
        return None;
    }
    Some(
        std::path::PathBuf::from("plugins")
            .join("data")
            .join(plugin_name)
            .join(filename),
    )
}

pub fn save_plugin_file(plugin_name: &str, filename: &str, data: &[u8]) -> bool {
    let Some(path) = safe_plugin_file_path(plugin_name, filename) else {
        return false;
    };
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    std::fs::write(path, data).is_ok()
}

pub fn load_plugin_file(plugin_name: &str, filename: &str) -> Option<Vec<u8>> {
    let path = safe_plugin_file_path(plugin_name, filename)?;
    std::fs::read(path).ok()
}

static SCHEMATICS: OnceLock<RwLock<HashMap<String, quill_api::schematic::Schematic>>> =
    OnceLock::new();

fn schematics_map() -> &'static RwLock<HashMap<String, quill_api::schematic::Schematic>> {
    SCHEMATICS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn safe_schematic_path(name_or_path: &str) -> Option<std::path::PathBuf> {
    if name_or_path.is_empty() || name_or_path.contains("..") {
        return None;
    }
    let p = std::path::Path::new(name_or_path);
    if p.components().count() == 1 || !p.is_absolute() {
        Some(
            std::path::PathBuf::from("plugins")
                .join("schematics")
                .join(p),
        )
    } else {
        None
    }
}

pub fn store_schematic(name: &str, schem: quill_api::schematic::Schematic) {
    if let Ok(mut map) = schematics_map().write() {
        map.insert(name.to_string(), schem);
    }
}

pub fn save_schematic_file(name: &str) -> bool {
    let Some(path) = safe_schematic_path(&format!("{name}.qschem")) else {
        return false;
    };
    let data = if let Ok(map) = schematics_map().read() {
        map.get(name).and_then(|s| serde_json::to_vec(s).ok())
    } else {
        None
    };
    let Some(bytes) = data else {
        return false;
    };
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    std::fs::write(path, bytes).is_ok()
}

pub fn load_schematic(name: &str, path: &str) -> bool {
    let Some(resolved) = safe_schematic_path(path) else {
        return false;
    };
    if path.ends_with(".schem") {
        crate::virtual_queue::load_sponge_schematic(name, &resolved.to_string_lossy());
        return true;
    }
    let Ok(bytes) = std::fs::read(&resolved) else {
        return false;
    };
    let Ok(schem) = serde_json::from_slice::<quill_api::schematic::Schematic>(&bytes) else {
        return false;
    };
    store_schematic(name, schem);
    true
}

pub fn paste_schematic(name: &str, x: i32, y: i32, z: i32, ignore_air: bool) -> bool {
    let batch = if let Ok(map) = schematics_map().read() {
        map.get(name).map(|s| {
            let mut b = s.to_batch(BlockPos::new(x, y, z));
            if ignore_air {
                b.retain(|(_, state)| *state != 0);
            }
            b
        })
    } else {
        None
    };
    if let Some(blocks) = batch {
        crate::virtual_queue::push_action(quill_api::virtual_world::VirtualAction::SetBlockBatch {
            blocks,
        });
        return true;
    }
    false
}

pub fn on_server_list_ping(motd: &mut String, max_players: &mut usize, online_players: usize) {
    ensure_plugins_loaded();
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ServerListPingEvent {
            motd: motd.clone(),
            max_players: *max_players as i32,
            online_players: online_players as i32,
            version: String::new(),
            cancelled: false,
        };
        mgr.dispatch_server_list_ping(&mut ev);
        *motd = ev.motd;
        *max_players = ev.max_players.max(0) as usize;
    }
}

pub fn on_thunder_change(world_name: &str, to_thunder_state: bool) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = ThunderChangeEvent {
            world_name: world_name.to_string(),
            to_thunder_state,
            cancelled: false,
        };
        mgr.dispatch_thunder_change(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_vehicle_enter(vehicle_entity_id: i32, entered_entity_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = VehicleEnterEvent {
            vehicle_entity_id,
            entered_entity_id,
            cancelled: false,
        };
        mgr.dispatch_vehicle_enter(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_vehicle_exit(vehicle_entity_id: i32, exited_entity_id: i32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = VehicleExitEvent {
            vehicle_entity_id,
            exited_entity_id,
            cancelled: false,
        };
        mgr.dispatch_vehicle_exit(&mut ev);
        return ev.cancelled;
    }
    false
}

pub fn on_vehicle_damage(damage: &mut f32) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = VehicleDamageEvent {
            vehicle_entity_id: -1,
            attacker_entity_id: None,
            damage: *damage,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_vehicle_damage(e));
        *damage = ev.damage;
        return ev.cancelled;
    }
    false
}

pub fn on_vehicle_destroy() -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = VehicleDestroyEvent {
            vehicle_entity_id: -1,
            attacker_entity_id: None,
            cancelled: false,
        };
        mgr.dispatch_ordered_stoppable(&mut ev, |p, e| p.on_vehicle_destroy(e));
        return ev.cancelled;
    }
    false
}

pub fn on_vehicle_move(vehicle_entity_id: i32, from: [f64; 3], to: [f64; 3]) {
    if let Ok(mut mgr) = global_manager().lock() {
        let ev = VehicleMoveEvent {
            vehicle_entity_id,
            from: Location {
                world: None,
                x: from[0],
                y: from[1],
                z: from[2],
                yaw: 0.0,
                pitch: 0.0,
            },
            to: Location {
                world: None,
                x: to[0],
                y: to[1],
                z: to[2],
                yaw: 0.0,
                pitch: 0.0,
            },
        };
        mgr.dispatch_vehicle_move(&ev);
    }
}

pub fn on_world_unload(world_name: &str) -> bool {
    if let Ok(mut mgr) = global_manager().lock() {
        let mut ev = WorldUnloadEvent {
            world_name: world_name.to_string(),
            cancelled: false,
        };
        mgr.dispatch_world_unload(&mut ev);
        return ev.cancelled;
    }
    false
}

static PDC_STORE: OnceLock<RwLock<HashMap<String, serde_json::Map<String, serde_json::Value>>>> =
    OnceLock::new();

fn pdc_store() -> &'static RwLock<HashMap<String, serde_json::Map<String, serde_json::Value>>> {
    PDC_STORE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn persist_pdc() {
    let snapshot: HashMap<String, serde_json::Map<String, serde_json::Value>> = pdc_store()
        .read()
        .map(|map| map.clone())
        .unwrap_or_default();
    if let Ok(text) = serde_json::to_string(&snapshot) {
        let dir = std::path::Path::new("plugins");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join("pdc.json"), text);
    }
}

fn load_pdc() {
    let path = std::path::Path::new("plugins").join("pdc.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let Ok(loaded) =
        serde_json::from_str::<HashMap<String, serde_json::Map<String, serde_json::Value>>>(&text)
    else {
        return;
    };
    if let Ok(mut map) = pdc_store().write() {
        *map = loaded;
    }
}

pub fn pdc_set(scope: &str, key: &str, value: serde_json::Value) {
    if let Ok(mut map) = pdc_store().write() {
        map.entry(scope.to_string())
            .or_default()
            .insert(key.to_string(), value);
    }
    persist_pdc();
}

pub fn pdc_get(scope: &str, key: &str) -> Option<serde_json::Value> {
    pdc_store().read().ok()?.get(scope)?.get(key).cloned()
}

pub fn pdc_delete(scope: &str, key: &str) -> bool {
    let removed = pdc_store()
        .write()
        .ok()
        .and_then(|mut map| map.get_mut(scope).and_then(|s| s.remove(key)).map(|_| ()))
        .is_some();
    if removed {
        persist_pdc();
    }
    removed
}

pub fn pdc_keys(scope: &str) -> Vec<String> {
    pdc_store()
        .read()
        .ok()
        .and_then(|map| map.get(scope).map(|s| s.keys().cloned().collect()))
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct CustomInventory {
    pub size: usize,
    pub title: String,
    pub slots: Vec<Option<quill_api::item::ItemStack>>,
    pub interactive: bool,
}

static CUSTOM_INVENTORIES: OnceLock<RwLock<HashMap<i32, CustomInventory>>> = OnceLock::new();

fn custom_inventories() -> &'static RwLock<HashMap<i32, CustomInventory>> {
    CUSTOM_INVENTORIES.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn create_custom_inventory(id: i32, size: usize, title: &str) {
    if let Ok(mut map) = custom_inventories().write() {
        map.insert(
            id,
            CustomInventory {
                size: size.min(54),
                title: title.to_string(),
                slots: vec![None; size.min(54)],
                interactive: false,
            },
        );
    }
}

pub fn set_custom_inventory_interactive(id: i32, interactive: bool) {
    if let Ok(mut map) = custom_inventories().write()
        && let Some(inv) = map.get_mut(&id)
    {
        inv.interactive = interactive;
    }
}

fn custom_inventory_blocks_click(id: i32) -> bool {
    custom_inventories()
        .read()
        .ok()
        .and_then(|map| map.get(&id).map(|inv| !inv.interactive))
        .unwrap_or(false)
}

pub fn remove_custom_inventory(id: i32) -> bool {
    custom_inventories()
        .write()
        .map(|mut map| map.remove(&id).is_some())
        .unwrap_or(false)
}

pub fn set_custom_inventory_slot(id: i32, slot: usize, item: Option<quill_api::item::ItemStack>) {
    if let Ok(mut map) = custom_inventories().write()
        && let Some(inv) = map.get_mut(&id)
        && slot < inv.slots.len()
    {
        inv.slots[slot] = item;
    }
}

pub fn get_custom_inventory_slot(id: i32, slot: usize) -> Option<quill_api::item::ItemStack> {
    custom_inventories()
        .read()
        .ok()?
        .get(&id)?
        .slots
        .get(slot)?
        .clone()
}

pub fn open_custom_inventory(player_uuid: u128, id: i32, menu_type: i32) {
    let Some(inv) = custom_inventories()
        .read()
        .ok()
        .and_then(|map| map.get(&id).cloned())
    else {
        return;
    };
    crate::virtual_queue::open_inventory(player_uuid, id, menu_type, &inv.title);
    for (slot, item) in inv.slots.iter().enumerate() {
        if let Some(item) = item {
            crate::virtual_queue::set_container_slot(
                player_uuid,
                id,
                slot as i16,
                Some(item.clone()),
            );
        }
    }
    for slot in inv.slots.len() as i16..54 {
        crate::virtual_queue::set_container_slot(player_uuid, id, slot, None);
    }
}

pub fn economy_balance(uuid: u128) -> f64 {
    pdc_get("economy", &uuid.to_string())
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

pub fn economy_set_balance(uuid: u128, amount: f64) {
    pdc_set("economy", &uuid.to_string(), serde_json::json!(amount));
}

pub fn economy_deposit(uuid: u128, amount: f64) -> f64 {
    let next = economy_balance(uuid) + amount;
    economy_set_balance(uuid, next);
    next
}

pub fn economy_withdraw(uuid: u128, amount: f64) -> Option<f64> {
    let current = economy_balance(uuid);
    if current < amount {
        return None;
    }
    let next = current - amount;
    economy_set_balance(uuid, next);
    Some(next)
}

static ASYNC_CALLBACKS: OnceLock<Mutex<Vec<(String, String)>>> = OnceLock::new();
static ASYNC_HTTP_RESULTS: OnceLock<Mutex<HashMap<(String, String), serde_json::Value>>> =
    OnceLock::new();

fn async_http_results() -> &'static Mutex<HashMap<(String, String), serde_json::Value>> {
    ASYNC_HTTP_RESULTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn enqueue_async_callback(plugin_name: &str, callback: &str) {
    if let Ok(mut queue) = async_callbacks().lock() {
        queue.push((plugin_name.to_string(), callback.to_string()));
    }
}

pub fn http_request_async(
    plugin_name: &str,
    method: &str,
    url: &str,
    body: Option<String>,
    callback: &str,
) -> bool {
    let key = (plugin_name.to_string(), callback.to_string());
    let plugin_for_finish = plugin_name.to_string();
    let callback_for_finish = callback.to_string();
    let finish = move |result: Result<(u16, String), String>| {
        let value = match result {
            Ok((status, body)) => serde_json::json!({ "ok": true, "status": status, "body": body }),
            Err(error) => serde_json::json!({ "ok": false, "error": error }),
        };
        if let Ok(mut results) = async_http_results().lock() {
            results.insert(key, value);
        }
        enqueue_async_callback(&plugin_for_finish, &callback_for_finish);
    };
    match method.to_ascii_uppercase().as_str() {
        "POST" => crate::http::http_post_async(url.to_string(), body.unwrap_or_default(), finish),
        "GET" => crate::http::http_get_async(url.to_string(), finish),
        _ => return false,
    }
    true
}

pub fn http_request_async_options(
    plugin_name: &str,
    method: &str,
    url: &str,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout_ms: u64,
    callback: &str,
) -> bool {
    let method = method.to_ascii_uppercase();
    if method.is_empty() || url.is_empty() {
        return false;
    }
    let key = (plugin_name.to_string(), callback.to_string());
    let plugin_for_finish = plugin_name.to_string();
    let callback_for_finish = callback.to_string();
    let finish = move |result: Result<(u16, String), String>| {
        let value = match result {
            Ok((status, body)) => serde_json::json!({ "ok": true, "status": status, "body": body }),
            Err(error) => serde_json::json!({ "ok": false, "error": error }),
        };
        if let Ok(mut results) = async_http_results().lock() {
            results.insert(key, value);
        }
        enqueue_async_callback(&plugin_for_finish, &callback_for_finish);
    };
    crate::http::http_request_async(
        method,
        url.to_string(),
        headers,
        body,
        std::time::Duration::from_millis(timeout_ms.max(1)),
        finish,
    );
    true
}

pub fn take_http_result(plugin_name: &str, callback: &str) -> Option<serde_json::Value> {
    async_http_results()
        .lock()
        .ok()
        .and_then(|mut results| results.remove(&(plugin_name.to_string(), callback.to_string())))
}

fn run_off_thread(job: Arc<dyn Fn() + Send + Sync + 'static>) {
    let spawned = std::thread::Builder::new()
        .name("quill-async".to_string())
        .spawn({
            let job = job.clone();
            move || job()
        });
    if spawned.is_err() {
        job();
    }
}

pub fn take_async_result(plugin_name: &str, callback: &str) -> Option<serde_json::Value> {
    take_http_result(plugin_name, callback)
}

pub fn call_async(plugin_name: &str, callback: &str, op: &str, args: serde_json::Value) -> bool {
    let key = (plugin_name.to_string(), callback.to_string());
    let plugin = plugin_name.to_string();
    let callback = callback.to_string();
    let op = op.to_string();
    let job = Arc::new(move || {
        crate::virtual_queue::push_current_plugin(&plugin);
        let result = api_call(&op, &args);
        crate::virtual_queue::pop_current_plugin();
        let value = match result {
            Ok(value) => serde_json::json!({ "ok": true, "result": value }),
            Err(error) => serde_json::json!({ "ok": false, "error": error }),
        };
        if let Ok(mut results) = async_http_results().lock() {
            results.insert(key.clone(), value);
        }
        enqueue_async_callback(&plugin, &callback);
    });
    run_off_thread(job);
    true
}

#[derive(Clone)]
struct ServiceInfo {
    plugin: String,
    version: String,
}

enum InterPluginRequest {
    Event {
        from: String,
        name: String,
        payload: serde_json::Value,
        callback: Option<String>,
    },
    Service {
        from: String,
        target: String,
        service: String,
        payload: serde_json::Value,
        callback: Option<String>,
    },
}

static SERVICES: OnceLock<RwLock<HashMap<String, ServiceInfo>>> = OnceLock::new();
static INTER_PLUGIN_QUEUE: OnceLock<Mutex<Vec<InterPluginRequest>>> = OnceLock::new();

fn services() -> &'static RwLock<HashMap<String, ServiceInfo>> {
    SERVICES.get_or_init(|| RwLock::new(HashMap::new()))
}

fn inter_plugin_queue() -> &'static Mutex<Vec<InterPluginRequest>> {
    INTER_PLUGIN_QUEUE.get_or_init(|| Mutex::new(Vec::new()))
}

fn calling_plugin(args: &serde_json::Value) -> Result<String, String> {
    crate::virtual_queue::current_plugin_name()
        .or_else(|| {
            args.get("plugin")
                .and_then(|value| value.as_str())
                .map(str::to_string)
        })
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "no calling plugin (call from a plugin callback)".to_string())
}

pub fn register_service(args: &serde_json::Value) -> Result<(), String> {
    let plugin = calling_plugin(args)?;
    let name = api_str(args, "name")?.to_string();
    let version = args
        .get("version")
        .and_then(|value| value.as_str())
        .unwrap_or("0.1.0")
        .to_string();
    let mut map = services()
        .write()
        .map_err(|_| "service lock poisoned".to_string())?;
    if let Some(existing) = map.get(&name)
        && existing.plugin != plugin
    {
        return Err(format!(
            "service '{name}' is already registered by '{}'",
            existing.plugin
        ));
    }
    map.insert(name, ServiceInfo { plugin, version });
    Ok(())
}

pub fn unregister_service(args: &serde_json::Value) -> Result<bool, String> {
    let plugin = calling_plugin(args)?;
    let name = api_str(args, "name")?.to_string();
    let mut map = services()
        .write()
        .map_err(|_| "service lock poisoned".to_string())?;
    match map.get(&name) {
        Some(info) if info.plugin == plugin => {
            map.remove(&name);
            Ok(true)
        }
        _ => Ok(false),
    }
}

pub fn list_services() -> Vec<serde_json::Value> {
    let mut entries: Vec<(String, String, String)> = services()
        .read()
        .map(|map| {
            map.iter()
                .map(|(name, info)| (name.clone(), info.plugin.clone(), info.version.clone()))
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    entries
        .into_iter()
        .map(|(name, plugin, version)| {
            serde_json::json!({ "name": name, "plugin": plugin, "version": version })
        })
        .collect()
}

pub fn fire_event(args: &serde_json::Value) -> Result<bool, String> {
    let from = calling_plugin(args)?;
    let name = api_str(args, "name")?.to_string();
    let payload = args
        .get("payload")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let callback = args
        .get("callback")
        .and_then(|value| value.as_str())
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    inter_plugin_queue()
        .lock()
        .map_err(|_| "inter-plugin queue poisoned".to_string())?
        .push(InterPluginRequest::Event {
            from,
            name,
            payload,
            callback,
        });
    Ok(true)
}

pub fn call_service(args: &serde_json::Value) -> Result<bool, String> {
    let from = calling_plugin(args)?;
    let name = api_str(args, "name")?.to_string();
    let callback = api_str(args, "callback")?.to_string();
    let target = services()
        .read()
        .map_err(|_| "service lock poisoned".to_string())?
        .get(&name)
        .map(|info| info.plugin.clone())
        .ok_or_else(|| format!("unknown service: {name}"))?;
    let payload = args.get("args").cloned().unwrap_or(serde_json::Value::Null);
    inter_plugin_queue()
        .lock()
        .map_err(|_| "inter-plugin queue poisoned".to_string())?
        .push(InterPluginRequest::Service {
            from,
            target,
            service: name,
            payload,
            callback: Some(callback),
        });
    Ok(true)
}

fn finish_inter_plugin_request(from: &str, callback: Option<String>, value: serde_json::Value) {
    let Some(callback) = callback.filter(|name| !name.is_empty()) else {
        return;
    };
    if let Ok(mut results) = async_http_results().lock() {
        results.insert((from.to_string(), callback.clone()), value);
    }
    enqueue_async_callback(from, &callback);
}

fn dispatch_custom_event(
    manager: &mut PluginManager,
    name: &str,
    payload: &serde_json::Value,
) -> serde_json::Value {
    if let Ok(mut context) = active_event_context().lock() {
        *context = EventContext::from_json(payload);
    }
    dispatch_raw_locked(manager, name, &payload.to_string());
    active_event_context()
        .lock()
        .map(|context| context.to_json())
        .unwrap_or(serde_json::Value::Null)
}

fn dispatch_service(
    manager: &mut PluginManager,
    target: &str,
    service: &str,
    payload: &serde_json::Value,
) -> serde_json::Value {
    let Some(index) = manager
        .plugins
        .iter()
        .position(|plugin| plugin.metadata().name == target)
    else {
        return serde_json::json!({
            "ok": false,
            "error": format!("service provider '{target}' is not loaded")
        });
    };
    if let Ok(mut context) = active_event_context().lock() {
        *context = EventContext::from_json(payload);
    }
    begin_plugin_call_for(target);
    manager.plugins[index].on_service_call(service, &payload.to_string());
    end_plugin_call();
    let result = active_event_context()
        .lock()
        .map(|context| context.to_json())
        .unwrap_or(serde_json::Value::Null);
    serde_json::json!({ "ok": true, "result": result })
}

fn process_inter_plugin_requests(manager: &mut PluginManager) {
    let requests: Vec<InterPluginRequest> = inter_plugin_queue()
        .lock()
        .map(|mut queue| queue.drain(..).collect())
        .unwrap_or_default();
    for request in requests {
        match request {
            InterPluginRequest::Event {
                from,
                name,
                payload,
                callback,
            } => {
                let result = dispatch_custom_event(manager, &name, &payload);
                finish_inter_plugin_request(
                    &from,
                    callback,
                    serde_json::json!({ "ok": true, "result": result }),
                );
            }
            InterPluginRequest::Service {
                from,
                target,
                service,
                payload,
                callback,
            } => {
                let result = dispatch_service(manager, &target, &service, &payload);
                finish_inter_plugin_request(&from, callback, result);
            }
        }
    }
}

fn async_callbacks() -> &'static Mutex<Vec<(String, String)>> {
    ASYNC_CALLBACKS.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn schedule_async_later(plugin_name: &str, callback: &str, delay_ms: u64) {
    let plugin = plugin_name.to_string();
    let callback = callback.to_string();
    std::thread::spawn(move || {
        if delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }
        if let Ok(mut queue) = async_callbacks().lock() {
            queue.push((plugin, callback));
        }
    });
}

pub fn on_custom_entity_tick(world_name: &str) {
    let instances: Vec<(i32, String)> = custom_entity_instances()
        .read()
        .map(|map| map.iter().map(|(id, name)| (*id, name.clone())).collect())
        .unwrap_or_default();
    if instances.is_empty() {
        return;
    }
    if let Ok(mut manager) = global_manager().try_lock() {
        if manager.plugin_count() == 0 {
            return;
        }
        let order = manager.sorted_plugin_indices("CustomEntityTickEvent");
        for (id, name) in instances {
            let Some(state) = get_entity_snapshot(id) else {
                continue;
            };
            for (idx, _) in &order {
                begin_plugin_call_for(&manager.plugins[*idx].metadata().name);
                manager.plugins[*idx].on_custom_entity_tick(
                    id,
                    &name,
                    [state.x, state.y, state.z],
                    state.health,
                );
                end_plugin_call();
            }
        }
    }
    let _ = world_name;
}

#[cfg(test)]
mod priority_and_shared_tests {
    use super::*;

    #[test]
    fn test_pdc_and_economy_roundtrip() {
        pdc_set("test_scope", "k", serde_json::json!({"a": 1}));
        assert_eq!(
            pdc_get("test_scope", "k"),
            Some(serde_json::json!({"a": 1}))
        );
        assert!(pdc_delete("test_scope", "k"));
        assert_eq!(pdc_get("test_scope", "k"), None);
        economy_set_balance(999, 10.0);
        assert_eq!(economy_deposit(999, 5.0), 15.0);
        assert_eq!(economy_withdraw(999, 20.0), None);
        assert_eq!(economy_withdraw(999, 4.0), Some(11.0));
    }
}

#[cfg(test)]
mod legacy_priority_tests_placeholder {
    use super::*;
    use quill_api::plugin::PluginMetadata;

    struct TestChatPlugin {
        name: &'static str,
        priority: EventPriority,
        mode: &'static str,
    }

    impl Plugin for TestChatPlugin {
        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                name: self.name.to_string(),
                version: "1.0.0".to_string(),
                ..Default::default()
            }
        }

        fn event_priority(&self, _event_name: &str) -> EventPriority {
            self.priority
        }

        fn on_player_chat(&mut self, event: &mut PlayerChatEvent) {
            match self.mode {
                "prefix" => {
                    shared_set_str(format!("prefix:{}", event.player.name), "[VIP]");
                    let pfx = shared_get_str(&format!("prefix:{}", event.player.name))
                        .unwrap_or_default();
                    event.formatted =
                        Some(format!("{pfx} {}: {}", event.player.name, event.message));
                }
                "append_suffix" => {
                    let prev = event
                        .formatted
                        .as_deref()
                        .unwrap_or(&event.message)
                        .to_string();
                    assert!(prev.starts_with("[VIP] "));
                    event.formatted = Some(format!("{prev} [OK]"));
                }
                "monitor" => {
                    let seen = active_event_context()
                        .lock()
                        .ok()
                        .and_then(|c| c.get_str("formatted").map(str::to_string));
                    shared_set_str("monitor_saw", seen.unwrap_or_default());
                    event.cancelled = true;
                    event.formatted = Some("TAMPERED".to_string());
                }
                _ => {}
            }
        }
    }

    #[test]
    fn priority_chain_propagates_mutations_and_monitor_is_readonly() {
        let mut mgr = PluginManager::new();
        mgr.register_plugin(Box::new(TestChatPlugin {
            name: "monitor_plugin",
            priority: EventPriority::Monitor,
            mode: "monitor",
        }));
        mgr.register_plugin(Box::new(TestChatPlugin {
            name: "suffix_plugin",
            priority: EventPriority::High,
            mode: "append_suffix",
        }));
        mgr.register_plugin(Box::new(TestChatPlugin {
            name: "prefix_plugin",
            priority: EventPriority::Low,
            mode: "prefix",
        }));

        let mut ev = PlayerChatEvent::new(
            PlayerRef {
                uuid: 1,
                name: "Steve".to_string(),
            },
            "szia",
        );
        mgr.dispatch_player_chat(&mut ev);

        assert!(!ev.cancelled);
        assert_eq!(ev.formatted.as_deref(), Some("[VIP] Steve: szia [OK]"));
        assert_eq!(
            shared_get_str("monitor_saw").as_deref(),
            Some("[VIP] Steve: szia [OK]")
        );
        shared_delete("prefix:Steve");
        shared_delete("monitor_saw");
    }

    struct DropOrderPlugin {
        name: &'static str,
        priority: EventPriority,
        marker: &'static str,
        cancel: bool,
    }

    impl Plugin for DropOrderPlugin {
        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                name: self.name.to_string(),
                version: "1.0.0".to_string(),
                ..Default::default()
            }
        }

        fn event_priority(&self, _event_name: &str) -> EventPriority {
            self.priority
        }

        fn on_player_drop_item(&mut self, event: &mut PlayerDropItemEvent) {
            let prev = shared_get_str("drop_order").unwrap_or_default();
            shared_set_str("drop_order", format!("{prev}{}", self.marker));
            if self.cancel {
                event.cancelled = true;
            }
        }
    }

    #[test]
    fn stoppable_dispatch_respects_priority_and_cancellation() {
        let mut mgr = PluginManager::new();
        mgr.register_plugin(Box::new(DropOrderPlugin {
            name: "high",
            priority: EventPriority::High,
            marker: "C",
            cancel: false,
        }));
        mgr.register_plugin(Box::new(DropOrderPlugin {
            name: "low",
            priority: EventPriority::Low,
            marker: "A",
            cancel: true,
        }));
        mgr.register_plugin(Box::new(DropOrderPlugin {
            name: "normal",
            priority: EventPriority::Normal,
            marker: "B",
            cancel: false,
        }));

        let mut ev = PlayerDropItemEvent {
            player: PlayerRef {
                uuid: 2,
                name: "Alex".to_string(),
            },
            item: quill_api::item::ItemStack::new(1, 1),
            cancelled: false,
        };
        mgr.dispatch_player_drop_item(&mut ev);

        assert!(ev.cancelled);
        assert_eq!(shared_get_str("drop_order").as_deref(), Some("A"));
        shared_delete("drop_order");
    }
}

#[cfg(test)]
mod typed_command_and_inventory_tests {
    use super::*;
    use quill_api::item::ItemStack;
    use quill_api::plugin::PluginMetadata;

    struct InventoryPlugin;

    impl Plugin for InventoryPlugin {
        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                name: "inventory_plugin".to_string(),
                version: "1.0.0".to_string(),
                ..Default::default()
            }
        }

        fn on_inventory_click(&mut self, _event: &mut InventoryClickEvent) {
            let mut ctx = active_event_context().lock().unwrap();
            ctx.set_str(
                "cursor",
                serde_json::to_string(&ItemStack::new(1, 2)).unwrap(),
            );
            ctx.set_str("current_item", "");
        }
    }

    #[test]
    fn typed_command_args_parse_and_reject() {
        set_player_state(7, 10.5, 64.2, -3.7, 0.0, 0.0, 20.0, 20);
        let sender = CommandSender::Player(PlayerRef::new(7, "Steve"));
        let parsed = parse_command_args(
            &sender,
            &[CommandArg::Integer, CommandArg::Bool, CommandArg::BlockPos],
            &["5", "true", "~", "~1.5", "3"],
        )
        .unwrap();
        assert_eq!(parsed[0], CommandArgValue::Integer(5));
        assert_eq!(parsed[1], CommandArgValue::Bool(true));
        assert_eq!(
            parsed[2],
            CommandArgValue::BlockPos(quill_api::types::BlockPos::new(10, 65, 3))
        );
        assert!(parse_command_args(&sender, &[CommandArg::Integer], &["x"]).is_err());
        assert!(parse_command_args(&sender, &[CommandArg::BlockPos], &["1", "2"]).is_err());
        assert!(parse_command_args(&sender, &[CommandArg::Integer], &["1", "2"]).is_err());
    }

    #[test]
    fn inventory_click_context_updates_cursor_and_current_item() {
        let mut manager = PluginManager::new();
        manager.register_plugin(Box::new(InventoryPlugin));
        let mut event = InventoryClickEvent {
            player: PlayerRef::new(7, "Steve"),
            container_id: 0,
            slot: 3,
            button: 0,
            click_type: 0,
            cursor: Some(ItemStack::new(9, 1)),
            current_item: Some(ItemStack::new(8, 1)),
            cancelled: false,
        };
        manager.dispatch_inventory_click(&mut event);
        assert_eq!(
            event.cursor.as_ref().map(|i| (i.item_id, i.count)),
            Some((1, 2))
        );
        assert_eq!(event.current_item, None);
        assert!(!event.cancelled);
    }
}
