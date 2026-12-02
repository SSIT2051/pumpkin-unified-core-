//! Persisted data models.
//!
//! Every structure here is serialised with `serde`; all of them are tolerant of
//! missing fields so a config or data file written by an older build still
//! loads after an upgrade.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A position in a named world.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Location {
    /// World name as understood by `Server::get_world_by_name`.
    pub world: String,
    /// X coordinate.
    pub x: f64,
    /// Y coordinate.
    pub y: f64,
    /// Z coordinate.
    pub z: f64,
    /// Horizontal rotation.
    pub yaw: f32,
    /// Vertical rotation.
    pub pitch: f32,
}

impl Default for Location {
    fn default() -> Self {
        Self {
            world: "minecraft:overworld".to_string(),
            x: 0.0,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

impl Location {
    /// Returns `true` when the world is set and all numbers are finite.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.world.trim().is_empty()
            && self.x.is_finite()
            && self.y.is_finite()
            && self.z.is_finite()
            && self.yaw.is_finite()
            && self.pitch.is_finite()
    }

    /// Squared distance to another location in the same world.
    #[must_use]
    pub fn distance_squared(&self, other: &Self) -> Option<f64> {
        if self.world != other.world {
            return None;
        }
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        Some(dx * dx + dy * dy + dz * dz)
    }
}

/// A saved home.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Home {
    /// Where the home points.
    pub location: Location,
    /// Unix time when it was created.
    pub created_at: i64,
}

/// A server warp.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Warp {
    /// Display name.
    pub name: String,
    /// Where the warp points.
    pub location: Location,
    /// Optional permission node required to use it.
    pub permission: Option<String>,
    /// Optional description shown by `/warps`.
    pub description: String,
    /// Who created the warp.
    pub created_by: String,
    /// Unix time when it was created.
    pub created_at: i64,
}

/// The on-disk warp table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WarpsFile {
    /// Warps keyed by lower-case name.
    pub warps: BTreeMap<String, Warp>,
}

/// An enchantment on a kit item.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct KitEnchantment {
    /// Namespaced enchantment id, for example `minecraft:sharpness`.
    pub id: String,
    /// Enchantment level.
    pub level: u32,
}

impl Default for KitEnchantment {
    fn default() -> Self {
        Self {
            id: String::new(),
            level: 1,
        }
    }
}

/// One item in a kit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KitItem {
    /// Namespaced item id, for example `minecraft:diamond_sword`.
    pub item: String,
    /// Stack size, clamped to 1-64 when the kit is loaded.
    pub count: u8,
    /// Optional custom display name.
    pub name: Option<String>,
    /// Optional lore lines.
    pub lore: Vec<String>,
    /// Enchantments applied to the item.
    pub enchantments: Vec<KitEnchantment>,
}

impl Default for KitItem {
    fn default() -> Self {
        Self {
            item: String::new(),
            count: 1,
            name: None,
            lore: Vec::new(),
            enchantments: Vec::new(),
        }
    }
}

/// A kit definition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Kit {
    /// Display name.
    pub name: String,
    /// Optional permission node required to claim it.
    pub permission: Option<String>,
    /// Cooldown in seconds.
    pub cooldown_seconds: u64,
    /// Items granted by the kit.
    pub items: Vec<KitItem>,
    /// Console commands run after the items are granted.
    pub commands: Vec<String>,
    /// Description shown by `/kits`.
    pub description: String,
}

/// The on-disk kit table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KitsFile {
    /// Kits keyed by lower-case name.
    pub kits: BTreeMap<String, Kit>,
}

/// A persistent floating text or item display.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hologram {
    /// Display name, also the key.
    pub name: String,
    /// Where the display is anchored.
    pub location: Location,
    /// Lines rendered top to bottom. Empty for item displays.
    pub lines: Vec<String>,
    /// Item shown by an item display. `None` means a text display.
    pub item: Option<String>,
    /// Uniform display scale. Text and item displays use the same range.
    #[serde(default = "default_hologram_scale")]
    pub scale: f32,
    /// Who created it.
    pub created_by: String,
    /// Unix time when it was created.
    pub created_at: i64,
    /// UUID of the host display entity, when one has been spawned.
    pub entity_uuid: Option<String>,
}

impl Default for Hologram {
    fn default() -> Self {
        Self {
            name: String::new(),
            location: Location::default(),
            lines: Vec::new(),
            item: None,
            scale: default_hologram_scale(),
            created_by: String::new(),
            created_at: 0,
            entity_uuid: None,
        }
    }
}

fn default_hologram_scale() -> f32 {
    1.0
}

/// The on-disk hologram table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HologramsFile {
    /// Holograms keyed by lower-case name.
    pub holograms: BTreeMap<String, Hologram>,
}

/// A block that teleports players who right-click it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Portal {
    /// Display name, also the key.
    pub name: String,
    /// The trigger block.
    pub location: Location,
    /// Where the player is sent.
    pub destination: Location,
    /// Optional permission required to use this portal.
    pub permission: Option<String>,
    /// Who created it.
    pub created_by: String,
    /// Unix time when it was created.
    pub created_at: i64,
}

/// The on-disk portal table.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PortalsFile {
    /// Portals keyed by lower-case name.
    pub portals: BTreeMap<String, Portal>,
}

/// One audit-log record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct AuditEntry {
    /// Unix time of the action.
    pub at: i64,
    /// Short action category, for example `block_break`.
    pub kind: String,
    /// Display name of the actor, or `console`.
    pub actor: String,
    /// UUID of the actor, or an empty string for console.
    pub actor_uuid: String,
    /// Human-readable detail.
    pub detail: String,
    /// World name.
    pub world: String,
    /// X coordinate.
    pub x: f64,
    /// Y coordinate.
    pub y: f64,
    /// Z coordinate.
    pub z: f64,
}

/// The bounded on-disk audit log.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AuditLog {
    /// Entries, oldest first.
    pub entries: Vec<AuditEntry>,
}

impl AuditLog {
    /// Appends an entry and drops the oldest records above `max_entries`.
    pub fn push(&mut self, entry: AuditEntry, max_entries: usize) {
        self.entries.push(entry);
        let max_entries = max_entries.max(1);
        if self.entries.len() > max_entries {
            let excess = self.entries.len() - max_entries;
            self.entries.drain(..excess);
        }
    }
}

/// A warning issued to a player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Warning {
    /// Why the warning was issued.
    pub reason: String,
    /// Staff member who issued it.
    pub issued_by: String,
    /// Unix time when it was issued.
    pub issued_at: i64,
}

/// One IP address seen for a player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct IpRecord {
    /// The address.
    pub ip: String,
    /// When it was last seen.
    pub last_seen: i64,
}

/// Everything persisted for one player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct PlayerProfile {
    /// Player UUID in canonical string form.
    pub uuid: String,
    /// Last known name.
    pub name: String,
    /// Unix time of the first join.
    pub first_join: i64,
    /// Unix time of the last join or leave.
    pub last_seen: i64,
    /// Total accumulated playtime.
    pub playtime_seconds: u64,
    /// Balance in cents.
    pub balance_cents: i64,
    /// Homes keyed by lower-case name.
    pub homes: BTreeMap<String, Home>,
    /// Kit cooldown expiry times keyed by kit name.
    pub kit_cooldowns: BTreeMap<String, i64>,
    /// Unix time until which the player is muted.
    pub muted_until: Option<i64>,
    /// Warnings, newest last.
    pub warnings: Vec<Warning>,
    /// Known IP addresses, newest last.
    pub ip_history: Vec<IpRecord>,
    /// Last location, used by `/back`.
    pub last_location: Option<Location>,
    /// Last death location, used by `/back`.
    pub death_location: Option<Location>,
}

impl PlayerProfile {
    /// Creates a profile for a player seen for the first time.
    #[must_use]
    pub fn new(
        uuid: impl Into<String>,
        name: impl Into<String>,
        now: i64,
        starting_cents: i64,
    ) -> Self {
        Self {
            uuid: uuid.into(),
            name: name.into(),
            first_join: now,
            last_seen: now,
            balance_cents: starting_cents,
            ..Self::default()
        }
    }

    /// Updates the name and join timestamps and returns the session start time.
    pub fn record_join(&mut self, name: &str, now: i64) -> i64 {
        if self.first_join == 0 {
            self.first_join = now;
        }
        self.name = name.to_string();
        self.last_seen = now;
        now
    }

    /// Adds the finished session to the playtime total.
    pub fn record_leave(&mut self, session_started: i64, now: i64) {
        let elapsed = now.saturating_sub(session_started).max(0);
        self.playtime_seconds = self
            .playtime_seconds
            .saturating_add(u64::try_from(elapsed).unwrap_or(0));
        self.last_seen = now;
    }

    /// Records an IP address, keeping only the newest `max_records` unique entries.
    pub fn record_ip(&mut self, ip: &str, now: i64, max_records: usize) {
        if ip.trim().is_empty() {
            return;
        }
        self.ip_history.retain(|record| record.ip != ip);
        self.ip_history.push(IpRecord {
            ip: ip.to_string(),
            last_seen: now,
        });
        while self.ip_history.len() > max_records.max(1) {
            self.ip_history.remove(0);
        }
    }

    /// Returns `true` when the mute is still active at `now`.
    #[must_use]
    pub fn is_muted(&self, now: i64) -> bool {
        self.muted_until.is_some_and(|until| until > now)
    }

    /// Adds a warning and returns its index.
    pub fn add_warning(&mut self, warning: Warning) -> usize {
        self.warnings.push(warning);
        self.warnings.len()
    }

    /// Removes warnings older than `cutoff` and returns how many were removed.
    pub fn prune_warnings(&mut self, cutoff: i64) -> usize {
        let before = self.warnings.len();
        self.warnings.retain(|warning| warning.issued_at >= cutoff);
        before - self.warnings.len()
    }

    /// Removes expired kit cooldowns and returns how many were removed.
    pub fn prune_cooldowns(&mut self, now: i64) -> usize {
        let before = self.kit_cooldowns.len();
        self.kit_cooldowns.retain(|_, expires| *expires > now);
        before - self.kit_cooldowns.len()
    }
}

/// A game mode, independent of the host enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    /// Survival.
    Survival,
    /// Creative.
    Creative,
    /// Adventure.
    Adventure,
    /// Spectator.
    Spectator,
}

impl GameMode {
    /// Parses a full or short game mode name.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "0" | "s" | "survival" => Some(Self::Survival),
            "1" | "c" | "creative" => Some(Self::Creative),
            "2" | "a" | "adventure" => Some(Self::Adventure),
            "3" | "sp" | "spectator" => Some(Self::Spectator),
            _ => None,
        }
    }

    /// Returns the lower-case command name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }
}

/// The saved server spawn.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SpawnData {
    /// `None` means "use the world spawn".
    pub location: Option<Location>,
}

/// Returns `true` when `name` is safe to use as a home, warp or kit key.
#[must_use]
pub fn valid_key(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.len() <= 32
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
}

/// Trims and lower-cases a key, returning `None` when it is invalid.
#[must_use]
pub fn normalize_key(name: &str) -> Option<String> {
    let trimmed = name.trim();
    valid_key(trimmed).then(|| trimmed.to_ascii_lowercase())
}

/// Returns `true` for a namespaced or bare resource id with a non-empty path.
#[must_use]
pub fn valid_resource_id(id: &str) -> bool {
    let id = id.trim();
    if id.is_empty() || id.chars().any(char::is_whitespace) {
        return false;
    }
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    !namespace.is_empty()
        && !path.is_empty()
        && namespace
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
        && path
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/'))
}

/// Splits `items` into pages. `page` is one-based and clamped into range.
#[must_use]
pub fn paginate<T: Clone>(items: &[T], page: usize, per_page: usize) -> (Vec<T>, usize, usize) {
    let per_page = per_page.max(1);
    let total_pages = items.len().div_ceil(per_page).max(1);
    let page = page.clamp(1, total_pages);
    let start = (page - 1) * per_page;
    let end = (start + per_page).min(items.len());
    (items[start..end].to_vec(), page, total_pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_resource_ids() {
        assert!(valid_resource_id("minecraft:diamond_sword"));
        assert!(valid_resource_id("diamond_sword"));
        assert!(valid_resource_id("other_plugin:custom/item"));
        assert!(!valid_resource_id(""));
        assert!(!valid_resource_id("minecraft:"));
        assert!(!valid_resource_id(":sword"));
        assert!(!valid_resource_id("two words"));
    }

    #[test]
    fn validates_keys() {
        assert!(valid_key("base"));
        assert!(valid_key("my.home-2"));
        assert!(!valid_key(""));
        assert!(!valid_key(".."));
        assert!(!valid_key("two words"));
        assert!(!valid_key("slash/name"));
        assert_eq!(normalize_key("  Base "), Some("base".to_string()));
    }

    #[test]
    fn profile_tracks_first_join_and_playtime() {
        let mut profile = PlayerProfile::new("uuid", "Alex", 100, 500);
        assert_eq!(profile.first_join, 100);
        let session = profile.record_join("Alex", 200);
        profile.record_leave(session, 260);
        assert_eq!(profile.first_join, 100);
        assert_eq!(profile.playtime_seconds, 60);
        assert_eq!(profile.last_seen, 260);
        assert_eq!(profile.balance_cents, 500);
    }

    #[test]
    fn ip_history_is_bounded_and_deduplicated() {
        let mut profile = PlayerProfile::default();
        profile.record_ip("1.1.1.1", 10, 2);
        profile.record_ip("2.2.2.2", 20, 2);
        profile.record_ip("1.1.1.1", 30, 2);
        assert_eq!(profile.ip_history.len(), 2);
        assert_eq!(profile.ip_history[1].ip, "1.1.1.1");
        assert_eq!(profile.ip_history[1].last_seen, 30);
        profile.record_ip("3.3.3.3", 40, 2);
        assert_eq!(profile.ip_history.len(), 2);
        assert_eq!(profile.ip_history[0].ip, "1.1.1.1");
        assert_eq!(profile.ip_history[1].ip, "3.3.3.3");
    }

    #[test]
    fn mute_expires() {
        let profile = PlayerProfile {
            muted_until: Some(100),
            ..PlayerProfile::default()
        };
        assert!(profile.is_muted(99));
        assert!(!profile.is_muted(100));
    }

    #[test]
    fn warnings_and_cooldowns_prune() {
        let mut profile = PlayerProfile::default();
        profile.warnings.push(Warning {
            issued_at: 10,
            ..Warning::default()
        });
        profile.warnings.push(Warning {
            issued_at: 100,
            ..Warning::default()
        });
        assert_eq!(profile.prune_warnings(50), 1);
        profile.kit_cooldowns.insert("starter".into(), 100);
        profile.kit_cooldowns.insert("expired".into(), 10);
        assert_eq!(profile.prune_cooldowns(50), 1);
    }

    #[test]
    fn pagination_is_clamped() {
        let items: Vec<u32> = (1..=25).collect();
        let (page, number, total) = paginate(&items, 2, 10);
        assert_eq!(page, vec![11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
        assert_eq!((number, total), (2, 3));
        let (_, number, total) = paginate(&items, 99, 10);
        assert_eq!((number, total), (3, 3));
    }

    #[test]
    fn audit_log_keeps_only_the_newest_entries() {
        let mut log = AuditLog::default();
        for at in 0..5 {
            log.push(
                AuditEntry {
                    at,
                    ..AuditEntry::default()
                },
                3,
            );
        }
        assert_eq!(log.entries.len(), 3);
        assert_eq!(log.entries[0].at, 2);
        assert_eq!(log.entries[2].at, 4);
    }

    #[test]
    fn location_requires_finite_numbers() {
        let mut location = Location::default();
        assert!(location.is_valid());
        location.x = f64::NAN;
        assert!(!location.is_valid());
    }

    #[test]
    fn legacy_text_hologram_without_item_still_loads() {
        let hologram: Hologram = serde_json::from_str(
            r#"{"name":"welcome","location":{"world":"minecraft:overworld","x":0,"y":64,"z":0},"lines":["Hello"]}"#,
        )
        .unwrap();
        assert_eq!(hologram.item, None);
        assert_eq!(hologram.scale, 1.0);
        assert_eq!(hologram.lines, vec!["Hello"]);
    }
}
