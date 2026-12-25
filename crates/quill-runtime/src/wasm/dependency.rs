//! Dependency and soft-dependency resolution with topological sorting.

use crate::wasm::manifest::PluginManifest;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct DiscoveredPlugin {
    pub manifest: PluginManifest,
    pub wasm_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ResolutionError {
    pub plugin_name: String,
    pub reason: String,
}

/// Resolves loading order based on `depends` (hard dependencies) and `soft_depends`.
pub fn resolve_plugin_order(
    plugins: Vec<DiscoveredPlugin>,
) -> (Vec<DiscoveredPlugin>, Vec<ResolutionError>) {
    let mut available_names: HashSet<String> =
        plugins.iter().map(|p| p.manifest.name.clone()).collect();
    let mut errors: Vec<ResolutionError> = Vec::new();

    // 1. Verify required dependencies, repeating so a plugin whose dependency
    // was dropped for a missing dependency is dropped too.
    let mut candidates = plugins;
    let valid_plugins = loop {
        let mut removed = false;
        let mut remaining = Vec::with_capacity(candidates.len());
        for plugin in candidates {
            let missing = plugin
                .manifest
                .depends
                .iter()
                .find(|dep| !available_names.contains(*dep))
                .cloned();
            if let Some(missing) = missing {
                errors.push(ResolutionError {
                    plugin_name: plugin.manifest.name.clone(),
                    reason: format!("Missing required dependency: '{missing}'"),
                });
                available_names.remove(&plugin.manifest.name);
                removed = true;
            } else {
                remaining.push(plugin);
            }
        }
        if !removed {
            break remaining;
        }
        candidates = remaining;
    };

    if valid_plugins.is_empty() {
        return (Vec::new(), errors);
    }

    // 2. Build dependency graph (Kahn's Algorithm)
    let n = valid_plugins.len();
    let name_to_idx: HashMap<String, usize> = valid_plugins
        .iter()
        .enumerate()
        .map(|(i, p)| (p.manifest.name.clone(), i))
        .collect();

    let mut in_degree = vec![0; n];
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];

    for (i, plugin) in valid_plugins.iter().enumerate() {
        // Hard dependencies: dep must load before this plugin (dep -> this)
        for dep in &plugin.manifest.depends {
            if let Some(&dep_idx) = name_to_idx.get(dep) {
                adj[dep_idx].push(i);
                in_degree[i] += 1;
            }
        }

        // Soft dependencies: if dep exists, it must load before this plugin
        for soft_dep in &plugin.manifest.soft_depends {
            if let Some(&dep_idx) = name_to_idx.get(soft_dep) {
                adj[dep_idx].push(i);
                in_degree[i] += 1;
            }
        }
    }

    // 3. Topological Sort
    let mut queue = VecDeque::new();
    for i in 0..n {
        if in_degree[i] == 0 {
            queue.push_back(i);
        }
    }

    let mut ordered_indices = Vec::with_capacity(n);
    while let Some(u) = queue.pop_front() {
        ordered_indices.push(u);
        for &v in &adj[u] {
            in_degree[v] -= 1;
            if in_degree[v] == 0 {
                queue.push_back(v);
            }
        }
    }

    // Cycle detection check
    if ordered_indices.len() < n {
        let visited: HashSet<usize> = ordered_indices.iter().copied().collect();
        for i in 0..n {
            if !visited.contains(&i) {
                log::warn!(
                    "Circular dependency detected involving plugin '{}'. Appending best-effort.",
                    valid_plugins[i].manifest.name
                );
                ordered_indices.push(i);
            }
        }
    }

    // Build ordered list
    let mut indexed_plugins: Vec<Option<DiscoveredPlugin>> =
        valid_plugins.into_iter().map(Some).collect();
    let mut result = Vec::with_capacity(n);
    for idx in ordered_indices {
        if let Some(p) = indexed_plugins[idx].take() {
            result.push(p);
        }
    }

    (result, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toposort_dependency() {
        let p1 = DiscoveredPlugin {
            manifest: PluginManifest {
                name: "WorldEdit".into(),
                version: "1.0".into(),
                depends: vec![],
                soft_depends: vec![],
                commands: vec![],
                command_args: Default::default(),
                author: None,
                description: None,
            },
            wasm_path: PathBuf::new(),
        };
        let p2 = DiscoveredPlugin {
            manifest: PluginManifest {
                name: "WorldGuard".into(),
                version: "1.0".into(),
                depends: vec!["WorldEdit".into()],
                soft_depends: vec!["LuckPerms".into()],
                commands: vec![],
                command_args: Default::default(),
                author: None,
                description: None,
            },
            wasm_path: PathBuf::new(),
        };
        let p3 = DiscoveredPlugin {
            manifest: PluginManifest {
                name: "LuckPerms".into(),
                version: "1.0".into(),
                depends: vec![],
                soft_depends: vec![],
                commands: vec![],
                command_args: Default::default(),
                author: None,
                description: None,
            },
            wasm_path: PathBuf::new(),
        };

        // Pass in arbitrary order: WorldGuard first, then WorldEdit, then LuckPerms
        let (ordered, errors) = resolve_plugin_order(vec![p2, p1, p3]);
        assert!(errors.is_empty());
        let names: Vec<String> = ordered.into_iter().map(|p| p.manifest.name).collect();

        let wg_pos = names.iter().position(|n| n == "WorldGuard").unwrap();
        let we_pos = names.iter().position(|n| n == "WorldEdit").unwrap();
        let lp_pos = names.iter().position(|n| n == "LuckPerms").unwrap();

        // WorldEdit and LuckPerms must load before WorldGuard!
        assert!(we_pos < wg_pos);
        assert!(lp_pos < wg_pos);
    }

    #[test]
    fn missing_dependency_drops_dependents() {
        let manifest = |name: &str, depends: Vec<&str>| PluginManifest {
            name: name.into(),
            version: "1.0".into(),
            depends: depends.into_iter().map(str::to_string).collect(),
            soft_depends: vec![],
            commands: vec![],
            command_args: Default::default(),
            author: None,
            description: None,
        };
        let plugin = |m: PluginManifest| DiscoveredPlugin {
            manifest: m,
            wasm_path: PathBuf::new(),
        };
        let (ordered, errors) = resolve_plugin_order(vec![
            plugin(manifest("base", vec!["missing"])),
            plugin(manifest("top", vec!["base"])),
        ]);
        assert!(ordered.is_empty());
        assert_eq!(errors.len(), 2);
    }
}
