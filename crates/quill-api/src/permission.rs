//! Hierarchical, wildcard-supporting LuckPerms-style permission engine.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

/// A permission node with an allow/deny boolean value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionNode {
    pub node: String,
    pub value: bool,
}

impl PermissionNode {
    pub fn allow(node: impl Into<String>) -> Self {
        Self {
            node: node.into().to_lowercase(),
            value: true,
        }
    }

    pub fn deny(node: impl Into<String>) -> Self {
        Self {
            node: node.into().to_lowercase(),
            value: false,
        }
    }

    /// Check if this node matches a target query node (supports wildcard `*`).
    pub fn matches(&self, query: &str) -> bool {
        let query = query.to_lowercase();
        if self.node == "*" {
            return true;
        }
        if self.node == query {
            return true;
        }
        if let Some(prefix) = self.node.strip_suffix(".*")
            && query.starts_with(prefix)
            && (query.len() == prefix.len() || query.as_bytes().get(prefix.len()) == Some(&b'.'))
        {
            return true;
        }
        false
    }
}

/// A permission group with inheritance and chat metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionGroup {
    pub name: String,
    pub weight: i32,
    pub permissions: Vec<PermissionNode>,
    pub parents: Vec<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
}

impl PermissionGroup {
    pub fn new(name: impl Into<String>, weight: i32) -> Self {
        Self {
            name: name.into().to_lowercase(),
            weight,
            permissions: Vec::new(),
            parents: Vec::new(),
            prefix: None,
            suffix: None,
        }
    }

    pub fn add_permission(&mut self, node: impl Into<String>, value: bool) {
        let node_str = node.into().to_lowercase();
        self.permissions.retain(|p| p.node != node_str);
        self.permissions.push(PermissionNode {
            node: node_str,
            value,
        });
    }

    pub fn remove_permission(&mut self, node: &str) {
        let node_str = node.to_lowercase();
        self.permissions.retain(|p| p.node != node_str);
    }

    pub fn add_parent(&mut self, parent: impl Into<String>) {
        let p = parent.into().to_lowercase();
        if !self.parents.contains(&p) {
            self.parents.push(p);
        }
    }

    pub fn remove_parent(&mut self, parent: &str) {
        let p = parent.to_lowercase();
        self.parents.retain(|x| x != &p);
    }
}

/// A user record containing direct permissions, groups, and chat metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionUser {
    pub uuid: u128,
    pub username: String,
    pub primary_group: String,
    pub groups: Vec<String>,
    pub permissions: Vec<PermissionNode>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    #[serde(default)]
    pub is_op: bool,
}

impl PermissionUser {
    pub fn new(uuid: u128, username: impl Into<String>) -> Self {
        Self {
            uuid,
            username: username.into(),
            primary_group: "default".to_string(),
            groups: vec!["default".to_string()],
            permissions: Vec::new(),
            prefix: None,
            suffix: None,
            is_op: false,
        }
    }

    pub fn add_permission(&mut self, node: impl Into<String>, value: bool) {
        let node_str = node.into().to_lowercase();
        self.permissions.retain(|p| p.node != node_str);
        self.permissions.push(PermissionNode {
            node: node_str,
            value,
        });
    }

    pub fn remove_permission(&mut self, node: &str) {
        let node_str = node.to_lowercase();
        self.permissions.retain(|p| p.node != node_str);
    }

    pub fn add_group(&mut self, group: impl Into<String>) {
        let grp = group.into().to_lowercase();
        if !self.groups.contains(&grp) {
            self.groups.push(grp);
        }
    }

    pub fn remove_group(&mut self, group: &str) {
        let grp = group.to_lowercase();
        self.groups.retain(|g| g != &grp);
        if self.primary_group == grp {
            self.primary_group = self
                .groups
                .first()
                .cloned()
                .unwrap_or_else(|| "default".to_string());
        }
    }
}

/// High-performance thread-safe permission manager.
#[derive(Debug, Clone, Default)]
pub struct PermissionManager {
    groups: Arc<RwLock<HashMap<String, PermissionGroup>>>,
    users: Arc<RwLock<HashMap<u128, PermissionUser>>>,
}

impl PermissionManager {
    pub fn new() -> Self {
        let mgr = Self::default();
        // Register standard default group
        mgr.create_group("default", 0);
        mgr
    }

    pub fn create_group(&self, name: &str, weight: i32) -> PermissionGroup {
        let group = PermissionGroup::new(name, weight);
        self.groups
            .write()
            .unwrap()
            .insert(group.name.clone(), group.clone());
        group
    }

    pub fn set_group(&self, group: PermissionGroup) {
        self.groups
            .write()
            .unwrap()
            .insert(group.name.clone(), group);
    }

    pub fn get_group(&self, name: &str) -> Option<PermissionGroup> {
        self.groups
            .read()
            .unwrap()
            .get(&name.to_lowercase())
            .cloned()
    }

    pub fn get_or_create_user(&self, uuid: u128, username: &str) -> PermissionUser {
        let mut users = self.users.write().unwrap();
        users
            .entry(uuid)
            .or_insert_with(|| PermissionUser::new(uuid, username))
            .clone()
    }

    pub fn set_user(&self, user: PermissionUser) {
        self.users.write().unwrap().insert(user.uuid, user);
    }

    /// Evaluates whether a player has a specific permission node.
    /// Evaluation order:
    /// 1. Direct user permissions (negation wins)
    /// 2. Primary & secondary groups (sorted by descending weight, following inheritance)
    /// 3. Default fallback (false)
    pub fn has_permission(&self, player_uuid: u128, node: &str) -> bool {
        let query = node.to_lowercase();

        // 1. Check direct user permissions
        if let Some(user) = self.users.read().unwrap().get(&player_uuid) {
            // Exact match direct check
            for p in &user.permissions {
                if p.node == query {
                    return p.value;
                }
            }
            // Wildcard direct check
            for p in &user.permissions {
                if p.matches(&query) {
                    return p.value;
                }
            }

            // User OP check: grant if OP (unless explicitly denied above)
            if user.is_op {
                return true;
            }

            // 2. Check group hierarchy
            let groups = self.groups.read().unwrap();
            let mut visited = HashSet::new();
            let mut resolved_groups = Vec::new();

            let mut queue: Vec<String> = user.groups.clone();
            if !queue.contains(&user.primary_group) {
                queue.push(user.primary_group.clone());
            }

            while let Some(grp_name) = queue.pop() {
                if !visited.insert(grp_name.clone()) {
                    continue;
                }
                if let Some(grp) = groups.get(&grp_name) {
                    resolved_groups.push(grp.clone());
                    for parent in &grp.parents {
                        queue.push(parent.clone());
                    }
                }
            }

            // Sort groups by weight descending
            resolved_groups.sort_by_key(|a| std::cmp::Reverse(a.weight));

            // Check exact node in groups
            for grp in &resolved_groups {
                for p in &grp.permissions {
                    if p.node == query {
                        return p.value;
                    }
                }
            }

            // Check wildcard in groups
            for grp in &resolved_groups {
                for p in &grp.permissions {
                    if p.matches(&query) {
                        return p.value;
                    }
                }
            }
        } else {
            // 2b. Check default group hierarchy for unconfigured users
            let groups = self.groups.read().unwrap();
            let mut visited = HashSet::new();
            let mut resolved_groups = Vec::new();
            let mut queue = vec!["default".to_string()];

            while let Some(grp_name) = queue.pop() {
                if !visited.insert(grp_name.clone()) {
                    continue;
                }
                if let Some(grp) = groups.get(&grp_name) {
                    resolved_groups.push(grp.clone());
                    for parent in &grp.parents {
                        queue.push(parent.clone());
                    }
                }
            }

            resolved_groups.sort_by_key(|a| std::cmp::Reverse(a.weight));

            for grp in &resolved_groups {
                for p in &grp.permissions {
                    if p.node == query {
                        return p.value;
                    }
                }
            }

            for grp in &resolved_groups {
                for p in &grp.permissions {
                    if p.matches(&query) {
                        return p.value;
                    }
                }
            }
        }

        false
    }

    /// Resolve effective chat prefix (User override > highest group weight)
    pub fn get_prefix(&self, player_uuid: u128) -> Option<String> {
        let users = self.users.read().unwrap();
        if let Some(user) = users.get(&player_uuid) {
            if let Some(ref p) = user.prefix {
                return Some(p.clone());
            }

            let groups = self.groups.read().unwrap();
            let mut best: Option<(&PermissionGroup, i32)> = None;
            for gname in &user.groups {
                if let Some(grp) = groups.get(gname)
                    && (best.is_none() || grp.weight > best.unwrap().1)
                    && grp.prefix.is_some()
                {
                    best = Some((grp, grp.weight));
                }
            }

            if let Some((grp, _)) = best {
                return grp.prefix.clone();
            }
        }

        let groups = self.groups.read().unwrap();
        groups.get("default").and_then(|g| g.prefix.clone())
    }

    /// Resolve effective chat suffix (User override > highest group weight)
    pub fn get_suffix(&self, player_uuid: u128) -> Option<String> {
        let users = self.users.read().unwrap();
        if let Some(user) = users.get(&player_uuid) {
            if let Some(ref s) = user.suffix {
                return Some(s.clone());
            }

            let groups = self.groups.read().unwrap();
            let mut best: Option<(&PermissionGroup, i32)> = None;
            for gname in &user.groups {
                if let Some(grp) = groups.get(gname)
                    && (best.is_none() || grp.weight > best.unwrap().1)
                    && grp.suffix.is_some()
                {
                    best = Some((grp, grp.weight));
                }
            }

            if let Some((grp, _)) = best {
                return grp.suffix.clone();
            }
        }

        let groups = self.groups.read().unwrap();
        groups.get("default").and_then(|g| g.suffix.clone())
    }

    pub fn is_op(&self, player_uuid: u128) -> bool {
        self.users
            .read()
            .unwrap()
            .get(&player_uuid)
            .map(|u| u.is_op)
            .unwrap_or(false)
    }

    pub fn set_op(&self, player_uuid: u128, is_op: bool) {
        let mut users = self.users.write().unwrap();
        if let Some(user) = users.get_mut(&player_uuid) {
            user.is_op = is_op;
        } else {
            let mut user = PermissionUser::new(player_uuid, format!("Player_{player_uuid}"));
            user.is_op = is_op;
            users.insert(player_uuid, user);
        }
    }

    pub fn delete_group(&self, name: &str) -> bool {
        self.groups
            .write()
            .unwrap()
            .remove(&name.to_lowercase())
            .is_some()
    }

    pub fn get_user(&self, uuid: u128) -> Option<PermissionUser> {
        self.users.read().unwrap().get(&uuid).cloned()
    }

    pub fn get_all_users(&self) -> Vec<PermissionUser> {
        self.users.read().unwrap().values().cloned().collect()
    }

    pub fn get_group_permissions(&self, group_name: &str) -> Vec<String> {
        self.groups
            .read()
            .unwrap()
            .get(&group_name.to_lowercase())
            .map(|g| g.permissions.iter().map(|p| p.node.clone()).collect())
            .unwrap_or_default()
    }

    pub fn get_user_permissions(&self, player_uuid: u128) -> Vec<String> {
        self.users
            .read()
            .unwrap()
            .get(&player_uuid)
            .map(|u| u.permissions.iter().map(|p| p.node.clone()).collect())
            .unwrap_or_default()
    }

    pub fn find_user_by_name(&self, username: &str) -> Option<PermissionUser> {
        let name_lower = username.to_lowercase();
        self.users
            .read()
            .unwrap()
            .values()
            .find(|u| u.username.to_lowercase() == name_lower)
            .cloned()
    }

    pub fn get_all_group_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.groups.read().unwrap().keys().cloned().collect();
        names.sort();
        names
    }

    pub fn save_to_file(&self, path: impl AsRef<std::path::Path>) -> Result<(), std::io::Error> {
        let groups = self.groups.read().unwrap().clone();
        let users = self.users.read().unwrap().clone();
        let data = PermissionSaveData { groups, users };
        let json = serde_json::to_string_pretty(&data)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        if let Some(parent) = path.as_ref().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(path, json)
    }

    pub fn load_from_file(&self, path: impl AsRef<std::path::Path>) -> Result<(), std::io::Error> {
        let bytes = std::fs::read(path)?;
        let data: PermissionSaveData = serde_json::from_slice(&bytes)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        *self.groups.write().unwrap() = data.groups;
        *self.users.write().unwrap() = data.users;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PermissionSaveData {
    groups: HashMap<String, PermissionGroup>,
    users: HashMap<u128, PermissionUser>,
}

pub trait PermissionProvider: Send + Sync {
    fn has_permission(&self, player: &crate::types::PlayerRef, node: &str) -> bool;
}

pub struct OpPermissionProvider;

impl PermissionProvider for OpPermissionProvider {
    fn has_permission(&self, _player: &crate::types::PlayerRef, _node: &str) -> bool {
        false
    }
}

impl PermissionProvider for PermissionManager {
    fn has_permission(&self, player: &crate::types::PlayerRef, node: &str) -> bool {
        self.has_permission(player.uuid, node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wildcard_and_negation() {
        let node = PermissionNode::allow("essentials.*");
        assert!(node.matches("essentials.fly"));
        assert!(node.matches("essentials.heal"));
        assert!(!node.matches("worldedit.wand"));

        let root = PermissionNode::allow("*");
        assert!(root.matches("anything.here"));
    }

    #[test]
    fn test_luckperms_inheritance() {
        let mgr = PermissionManager::new();

        // Default group has basic perms
        let mut default_grp = mgr.create_group("default", 0);
        default_grp.add_permission("server.chat", true);
        mgr.set_group(default_grp);

        // VIP group inherits default and has fly
        let mut vip_grp = mgr.create_group("vip", 10);
        vip_grp.parents.push("default".to_string());
        vip_grp.add_permission("essentials.fly", true);
        vip_grp.prefix = Some("[VIP] ".to_string());
        mgr.set_group(vip_grp);

        // Admin group has wildcard
        let mut admin_grp = mgr.create_group("admin", 100);
        admin_grp.parents.push("vip".to_string());
        admin_grp.add_permission("admin.*", true);
        admin_grp.prefix = Some("[Admin] ".to_string());
        mgr.set_group(admin_grp);

        // Create player in VIP group
        let mut user = mgr.get_or_create_user(1001, "PlayerOne");
        user.groups.push("vip".to_string());
        mgr.set_user(user);

        assert!(mgr.has_permission(1001, "server.chat"));
        assert!(mgr.has_permission(1001, "essentials.fly"));
        assert!(!mgr.has_permission(1001, "admin.ban"));
        assert_eq!(mgr.get_prefix(1001), Some("[VIP] ".to_string()));

        // Explicit user negation overrides group permission
        let mut user = mgr.get_or_create_user(1001, "PlayerOne");
        user.add_permission("essentials.fly", false);
        mgr.set_user(user);

        assert!(!mgr.has_permission(1001, "essentials.fly"));
    }

    #[test]
    fn test_op_and_file_io() {
        let mgr = PermissionManager::new();
        mgr.set_op(2002, true);
        assert!(mgr.is_op(2002));
        assert!(mgr.has_permission(2002, "any.arbitrary.permission"));

        // Save & load test
        let tmp_path =
            std::env::temp_dir().join(format!("quill_perm_test_{}.json", std::process::id()));
        mgr.save_to_file(&tmp_path).expect("failed to save perms");

        let loaded = PermissionManager::new();
        loaded
            .load_from_file(&tmp_path)
            .expect("failed to load perms");
        assert!(loaded.is_op(2002));
        assert!(loaded.has_permission(2002, "any.arbitrary.permission"));
        let _ = std::fs::remove_file(tmp_path);
    }
}
