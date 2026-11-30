//! Group and user permission resolution.
//!
//! This is a deliberately small LuckPerms-style model: users belong to groups,
//! groups can inherit from other groups, and the highest-weight group that has
//! an opinion about a node wins. User entries always win over group entries.
//! Wildcards are supported (`*` and `prefix.*`).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The group every player belongs to when no other group is assigned.
pub const DEFAULT_GROUP: &str = "default";

/// A permission group.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Group {
    /// Display name, also used as the key.
    pub name: String,
    /// Higher weights win when groups disagree.
    pub weight: i32,
    /// Chat prefix, with legacy colour codes.
    pub prefix: String,
    /// Chat suffix, with legacy colour codes.
    pub suffix: String,
    /// Groups this group inherits from.
    pub parents: Vec<String>,
    /// Explicit permissions. `false` denies a node inherited from elsewhere.
    pub permissions: BTreeMap<String, bool>,
}

/// A user's group memberships and personal overrides.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UserEntry {
    /// Groups the user belongs to.
    pub groups: Vec<String>,
    /// Personal permissions, which override every group.
    pub permissions: BTreeMap<String, bool>,
    /// Personal prefix, overriding group prefixes.
    pub prefix: Option<String>,
    /// Personal suffix, overriding group suffixes.
    pub suffix: Option<String>,
}

/// The complete permission table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PermissionData {
    /// Groups keyed by lower-case name.
    pub groups: BTreeMap<String, Group>,
    /// Users keyed by UUID.
    pub users: BTreeMap<String, UserEntry>,
}

impl PermissionData {
    /// Creates the default table with an empty `default` group.
    #[must_use]
    pub fn with_default_group() -> Self {
        let mut data = Self::default();
        data.groups.insert(
            DEFAULT_GROUP.to_string(),
            Group {
                name: DEFAULT_GROUP.to_string(),
                weight: 0,
                ..Group::default()
            },
        );
        data
    }

    /// Returns the entry for `uuid`, creating an empty one if needed.
    pub fn user_mut(&mut self, uuid: &str) -> &mut UserEntry {
        self.users.entry(uuid.to_string()).or_default()
    }

    /// Returns the groups that apply to a user, including inherited parents.
    ///
    /// The result is ordered by descending weight, then name. Cycles are broken
    /// at the first repeated group.
    #[must_use]
    pub fn effective_groups(&self, uuid: &str) -> Vec<&Group> {
        let mut direct: Vec<String> = self
            .users
            .get(uuid)
            .map(|user| user.groups.clone())
            .unwrap_or_default();
        if !direct
            .iter()
            .any(|group| group.eq_ignore_ascii_case(DEFAULT_GROUP))
        {
            direct.push(DEFAULT_GROUP.to_string());
        }

        let mut seen = BTreeSet::new();
        let mut queue: Vec<String> = direct;
        while let Some(name) = queue.pop() {
            let key = name.to_ascii_lowercase();
            if !seen.insert(key.clone()) {
                continue;
            }
            if let Some(group) = self.groups.get(&key) {
                queue.extend(group.parents.iter().cloned());
            }
        }

        let mut groups: Vec<&Group> = seen
            .iter()
            .filter_map(|name| self.groups.get(name))
            .collect();
        groups.sort_by(|left, right| {
            right
                .weight
                .cmp(&left.weight)
                .then_with(|| left.name.cmp(&right.name))
        });
        groups
    }

    /// Resolves a permission node for a user.
    ///
    /// Returns `None` when neither the user nor any group has an opinion, which
    /// lets the host apply its own registered default.
    #[must_use]
    pub fn resolve(&self, uuid: &str, node: &str) -> Option<bool> {
        if let Some(user) = self.users.get(uuid)
            && let Some(value) = match_permission(&user.permissions, node)
        {
            return Some(value);
        }
        for group in self.effective_groups(uuid) {
            if let Some(value) = match_permission(&group.permissions, node) {
                return Some(value);
            }
        }
        None
    }

    /// Resolves the chat prefix for a user.
    #[must_use]
    pub fn resolve_prefix(&self, uuid: &str) -> String {
        if let Some(user) = self.users.get(uuid)
            && let Some(prefix) = &user.prefix
            && !prefix.is_empty()
        {
            return prefix.clone();
        }
        self.effective_groups(uuid)
            .into_iter()
            .find(|group| !group.prefix.is_empty())
            .map_or_else(String::new, |group| group.prefix.clone())
    }

    /// Resolves the chat suffix for a user.
    #[must_use]
    pub fn resolve_suffix(&self, uuid: &str) -> String {
        if let Some(user) = self.users.get(uuid)
            && let Some(suffix) = &user.suffix
            && !suffix.is_empty()
        {
            return suffix.clone();
        }
        self.effective_groups(uuid)
            .into_iter()
            .find(|group| !group.suffix.is_empty())
            .map_or_else(String::new, |group| group.suffix.clone())
    }

    /// Returns the display name of the user's highest-weight group.
    #[must_use]
    pub fn primary_group(&self, uuid: &str) -> Option<String> {
        self.effective_groups(uuid)
            .first()
            .map(|group| group.name.clone())
    }

    /// Adds a group, returning `false` when the name is invalid or already used.
    pub fn add_group(&mut self, name: &str, weight: i32) -> bool {
        let Some(key) = crate::model::normalize_key(name) else {
            return false;
        };
        if self.groups.contains_key(&key) {
            return false;
        }
        self.groups.insert(
            key.clone(),
            Group {
                name: key,
                weight,
                ..Group::default()
            },
        );
        true
    }

    /// Removes a group. The default group cannot be removed.
    pub fn remove_group(&mut self, name: &str) -> bool {
        let key = name.to_ascii_lowercase();
        if key == DEFAULT_GROUP {
            return false;
        }
        let removed = self.groups.remove(&key).is_some();
        if removed {
            for user in self.users.values_mut() {
                user.groups.retain(|group| *group != key);
            }
            for group in self.groups.values_mut() {
                group.parents.retain(|parent| *parent != key);
            }
        }
        removed
    }

    /// Adds `parent` to `child` unless that would create a cycle.
    pub fn add_parent(&mut self, child: &str, parent: &str) -> bool {
        let child = child.to_ascii_lowercase();
        let parent = parent.to_ascii_lowercase();
        if child == parent
            || !self.groups.contains_key(&child)
            || !self.groups.contains_key(&parent)
            || self.reaches(&parent, &child)
        {
            return false;
        }
        let Some(group) = self.groups.get_mut(&child) else {
            return false;
        };
        if group.parents.contains(&parent) {
            return false;
        }
        group.parents.push(parent);
        true
    }

    /// Removes `parent` from `child`.
    pub fn remove_parent(&mut self, child: &str, parent: &str) -> bool {
        let child = child.to_ascii_lowercase();
        let parent = parent.to_ascii_lowercase();
        self.groups.get_mut(&child).is_some_and(|group| {
            let before = group.parents.len();
            group.parents.retain(|candidate| *candidate != parent);
            group.parents.len() != before
        })
    }

    /// Returns `true` when `from` inherits from `target` (directly or indirectly).
    #[must_use]
    pub fn reaches(&self, from: &str, target: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut queue = vec![from.to_ascii_lowercase()];
        while let Some(name) = queue.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if name == target.to_ascii_lowercase() {
                return true;
            }
            if let Some(group) = self.groups.get(&name) {
                queue.extend(
                    group
                        .parents
                        .iter()
                        .map(|parent| parent.to_ascii_lowercase()),
                );
            }
        }
        false
    }

    /// Sets a user's permission and returns the previous value.
    pub fn set_user_permission(&mut self, uuid: &str, node: &str, value: bool) -> Option<bool> {
        self.user_mut(uuid)
            .permissions
            .insert(node.to_ascii_lowercase(), value)
    }

    /// Removes a user's permission.
    pub fn unset_user_permission(&mut self, uuid: &str, node: &str) -> bool {
        self.users.get_mut(uuid).is_some_and(|user| {
            user.permissions
                .remove(&node.to_ascii_lowercase())
                .is_some()
        })
    }

    /// Sets a group's permission and returns the previous value.
    pub fn set_group_permission(&mut self, group: &str, node: &str, value: bool) -> Option<bool> {
        self.groups
            .get_mut(&group.to_ascii_lowercase())
            .and_then(|group| group.permissions.insert(node.to_ascii_lowercase(), value))
    }

    /// Removes a group's permission.
    pub fn unset_group_permission(&mut self, group: &str, node: &str) -> bool {
        self.groups
            .get_mut(&group.to_ascii_lowercase())
            .is_some_and(|group| {
                group
                    .permissions
                    .remove(&node.to_ascii_lowercase())
                    .is_some()
            })
    }

    /// Adds a user to a group. Returns `false` when the group does not exist.
    pub fn add_user_group(&mut self, uuid: &str, group: &str) -> bool {
        let group = group.to_ascii_lowercase();
        if !self.groups.contains_key(&group) {
            return false;
        }
        let user = self.user_mut(uuid);
        if user.groups.contains(&group) {
            return false;
        }
        user.groups.push(group);
        true
    }

    /// Removes a user from a group.
    pub fn remove_user_group(&mut self, uuid: &str, group: &str) -> bool {
        let group = group.to_ascii_lowercase();
        self.users.get_mut(uuid).is_some_and(|user| {
            let before = user.groups.len();
            user.groups.retain(|candidate| *candidate != group);
            user.groups.len() != before
        })
    }

    /// Returns configuration problems that should be logged at startup.
    #[must_use]
    pub fn validate(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for (key, group) in &self.groups {
            if key != &group.name.to_ascii_lowercase() {
                issues.push(format!("group key '{key}' does not match its name"));
            }
            for parent in &group.parents {
                if !self.groups.contains_key(&parent.to_ascii_lowercase()) {
                    issues.push(format!("group '{key}' inherits missing group '{parent}'"));
                }
                if parent.eq_ignore_ascii_case(key) {
                    issues.push(format!("group '{key}' inherits itself"));
                }
            }
        }
        for (uuid, user) in &self.users {
            for group in &user.groups {
                if !self.groups.contains_key(&group.to_ascii_lowercase()) {
                    issues.push(format!("user '{uuid}' is in missing group '{group}'"));
                }
            }
        }
        for group in self.groups.keys() {
            let mut seen = BTreeSet::new();
            if self.detect_cycle(group, group, &mut seen) {
                issues.push(format!("group '{group}' is part of an inheritance cycle"));
            }
        }
        issues
    }

    fn detect_cycle(&self, start: &str, current: &str, seen: &mut BTreeSet<String>) -> bool {
        if !seen.insert(current.to_string()) {
            return current == start;
        }
        self.groups.get(current).is_some_and(|group| {
            group
                .parents
                .iter()
                .any(|parent| self.detect_cycle(start, parent, seen))
        })
    }
}

fn match_permission(map: &BTreeMap<String, bool>, node: &str) -> Option<bool> {
    let node = node.to_ascii_lowercase();
    if let Some(value) = map.get(&node) {
        return Some(*value);
    }
    let mut best: Option<(usize, bool)> = None;
    for (pattern, value) in map {
        let Some(prefix) = pattern.strip_suffix('*') else {
            continue;
        };
        if node.starts_with(prefix) {
            let specificity = prefix.len();
            if best.is_none_or(|(current, _)| specificity > current) {
                best = Some((specificity, *value));
            }
        }
    }
    best.map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> PermissionData {
        let mut data = PermissionData::with_default_group();
        data.add_group("vip", 10);
        data.add_group("admin", 100);
        data
    }

    #[test]
    fn exact_and_wildcard_permissions_resolve() {
        let mut data = data();
        data.add_user_group("u", "vip");
        data.set_group_permission("vip", "pumpkin.unified.home.*", true);
        assert_eq!(data.resolve("u", "pumpkin.unified.home.set"), Some(true));
        assert_eq!(data.resolve("u", "pumpkin.unified.warp"), None);
    }

    #[test]
    fn user_entries_beat_group_entries() {
        let mut data = data();
        data.add_user_group("u", "admin");
        data.set_group_permission("admin", "pumpkin.unified.fly", true);
        data.set_user_permission("u", "pumpkin.unified.fly", false);
        assert_eq!(data.resolve("u", "pumpkin.unified.fly"), Some(false));
    }

    #[test]
    fn highest_weight_group_wins() {
        let mut data = data();
        data.add_user_group("u", "vip");
        data.add_user_group("u", "admin");
        data.set_group_permission("vip", "pumpkin.unified.fly", true);
        data.set_group_permission("admin", "pumpkin.unified.fly", false);
        assert_eq!(data.resolve("u", "pumpkin.unified.fly"), Some(false));
    }

    #[test]
    fn inheritance_applies_and_cycles_are_rejected() {
        let mut data = data();
        data.add_group("staff", 50);
        assert!(data.add_parent("staff", "admin"));
        data.add_user_group("u", "staff");
        data.set_group_permission("admin", "pumpkin.unified.ban", true);
        assert_eq!(data.resolve("u", "pumpkin.unified.ban"), Some(true));
        assert!(!data.add_parent("admin", "staff"));
        assert!(data.reaches("staff", "admin"));
        assert!(!data.reaches("admin", "staff"));
    }

    #[test]
    fn grouped_users_still_inherit_the_default_group() {
        let mut data = data();
        data.add_user_group("u", "vip");
        data.set_group_permission(DEFAULT_GROUP, "pumpkin.unified.spawn", true);
        assert_eq!(data.resolve("u", "pumpkin.unified.spawn"), Some(true));
    }

    #[test]
    fn unknown_user_falls_back_to_default_group() {
        let mut data = data();
        data.set_group_permission(DEFAULT_GROUP, "pumpkin.unified.spawn", true);
        assert_eq!(
            data.resolve("new-player", "pumpkin.unified.spawn"),
            Some(true)
        );
        assert_eq!(data.resolve("new-player", "pumpkin.unified.ban"), None);
    }

    #[test]
    fn prefixes_prefer_user_then_highest_weight_group() {
        let mut data = data();
        data.add_user_group("u", "vip");
        data.add_user_group("u", "admin");
        if let Some(group) = data.groups.get_mut("vip") {
            group.prefix = "[VIP]".into();
        }
        if let Some(group) = data.groups.get_mut("admin") {
            group.prefix = "[ADMIN]".into();
        }
        assert_eq!(data.resolve_prefix("u"), "[ADMIN]");
        data.user_mut("u").prefix = Some("[OWNER]".into());
        assert_eq!(data.resolve_prefix("u"), "[OWNER]");
        assert_eq!(data.primary_group("u").as_deref(), Some("admin"));
    }

    #[test]
    fn removing_a_group_cleans_references() {
        let mut data = data();
        data.add_user_group("u", "vip");
        data.add_parent("vip", "admin");
        assert!(data.remove_group("vip"));
        assert!(data.users["u"].groups.is_empty());
        assert!(!data.groups["admin"].parents.contains(&"vip".to_string()));
        assert!(!data.remove_group(DEFAULT_GROUP));
    }

    #[test]
    fn validation_reports_missing_parents() {
        let mut data = data();
        if let Some(group) = data.groups.get_mut("vip") {
            group.parents.push("missing".into());
        }
        let issues = data.validate();
        assert!(issues.iter().any(|issue| issue.contains("missing")));
    }

    #[test]
    fn most_specific_wildcard_wins() {
        let mut data = data();
        data.set_group_permission("default", "pumpkin.*", true);
        data.set_group_permission("default", "pumpkin.unified.ban", false);
        assert_eq!(data.resolve("u", "pumpkin.unified.ban"), Some(false));
        assert_eq!(data.resolve("u", "pumpkin.unified.home"), Some(true));
    }
}
