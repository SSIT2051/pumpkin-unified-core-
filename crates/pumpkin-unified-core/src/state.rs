//! Plugin state, bootstrap and persistence.
//!
//! The plugin keeps a copy of every player profile in memory so commands do not
//! need file I/O on the hot path. Mutations write the profile back atomically.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard},
};

use puc_core::{
    config::Config,
    model::{
        AuditEntry, AuditLog, Hologram, HologramsFile, Kit, KitsFile, Location, PlayerProfile,
        Portal, PortalsFile, Warp, WarpsFile, normalize_key,
    },
    permissions::PermissionData,
    store::JsonStore,
    time::now_unix,
};

use pumpkin_plugin_api::{
    Context, Server,
    permission::{Permission, PermissionDefault},
};

/// The plugin name used for the data folder.
pub const PLUGIN_NAME: &str = "pumpkin-unified-core";

/// A teleport request between two players.
#[derive(Debug, Clone)]
pub struct TpaRequest {
    /// Requester UUID.
    pub from: String,
    /// Requester name.
    pub from_name: String,
    /// Target UUID.
    pub to: String,
    /// `true` for `/tpahere`.
    pub here: bool,
    /// Unix expiry time.
    pub expires: i64,
}

/// Pending teleport requests and per-player opt-outs.
#[derive(Debug, Default)]
pub struct TpaState {
    /// Requests, oldest first.
    pub requests: Vec<TpaRequest>,
    /// Players who disabled incoming requests.
    pub disabled: HashSet<String>,
}

impl TpaState {
    /// Removes expired requests.
    pub fn prune(&mut self, now: i64) {
        self.requests.retain(|request| request.expires > now);
    }

    /// Takes the newest request for `to`, optionally from a specific player.
    pub fn take(&mut self, to: &str, from: Option<&str>) -> Option<TpaRequest> {
        let index = self.requests.iter().rposition(|request| {
            request.to == to && from.is_none_or(|from| request.from == from)
        })?;
        Some(self.requests.remove(index))
    }
}

/// Per-session chat reply targets.
#[derive(Debug, Default)]
pub struct ChatState {
    /// Last player each player messaged.
    pub reply: HashMap<String, String>,
}

/// Volatile per-player flags and cooldowns.
#[derive(Debug, Default)]
pub struct Runtime {
    /// Players with damage disabled.
    pub god: HashSet<String>,
    /// Players hidden from other players.
    pub vanished: HashSet<String>,
    /// Players with flight explicitly enabled.
    pub flying: HashSet<String>,
    /// Unix time each player became AFK.
    pub afk_since: HashMap<String, i64>,
    /// Last sampled position, used by AFK detection.
    pub last_positions: HashMap<String, (f64, f64, f64)>,
    /// Last time the player moved or chatted.
    pub last_activity: HashMap<String, i64>,
    /// Cooldowns keyed by player UUID and action.
    pub cooldowns: HashMap<String, HashMap<String, i64>>,
}

/// All plugin state.
pub struct State {
    /// Current configuration.
    pub config: RwLock<Config>,
    /// Resolved data folder.
    pub data_dir: PathBuf,
    /// Atomic file store.
    pub store: JsonStore,
    /// Player profiles keyed by UUID.
    pub profiles: RwLock<BTreeMap<String, PlayerProfile>>,
    /// Lower-case name to UUID index.
    pub names: RwLock<HashMap<String, String>>,
    /// Warp table.
    pub warps: RwLock<BTreeMap<String, Warp>>,
    /// Kit table.
    pub kits: RwLock<KitsFile>,
    /// Floating text displays.
    pub holograms: RwLock<BTreeMap<String, Hologram>>,
    /// Right-click block portals.
    pub portals: RwLock<BTreeMap<String, Portal>>,
    /// Bounded audit log.
    pub audit: RwLock<AuditLog>,
    /// Group and user permissions.
    pub perms: RwLock<PermissionData>,
    /// Configured spawn.
    pub spawn: RwLock<Option<Location>>,
    /// Volatile flags and cooldowns.
    pub runtime: RwLock<Runtime>,
    /// Teleport requests.
    pub tpa: Mutex<TpaState>,
    /// Chat reply state.
    pub chat: Mutex<ChatState>,
    /// Host context used to register content permission nodes after startup.
    context: Mutex<Option<Context>>,
    /// Content permission nodes already registered with the host.
    content_permissions: Mutex<BTreeSet<String>>,
    /// Join times keyed by UUID, used to accumulate playtime.
    pub sessions: Mutex<HashMap<String, i64>>,
    /// Host task IDs, cancelled on unload so hot reload cannot duplicate loops.
    tasks: Mutex<Vec<u32>>,
    /// Unix time when the plugin loaded.
    pub started_at: i64,
}

impl State {
    /// Loads configuration and data, creating default files on first run.
    pub fn bootstrap(context: &Context) -> Result<Self, String> {
        let data_dir = resolve_data_dir(context);
        let store = JsonStore::new(data_dir.clone());
        store.ensure_dir().map_err(|error| {
            format!(
                "could not create data folder {}: {error}",
                data_dir.display()
            )
        })?;

        let config = load_config(&store);
        let profiles = load_profiles(&store);
        let names = profiles
            .values()
            .filter(|profile| !profile.name.trim().is_empty())
            .map(|profile| (profile.name.to_ascii_lowercase(), profile.uuid.clone()))
            .collect();

        let warps = load_warps(&store);
        let kits = load_kits(&store);
        let holograms = load_holograms(&store);
        let portals = load_portals(&store);
        let audit = load_audit(&store);
        let perms = load_permissions(&store);
        let spawn = match store.read::<puc_core::model::SpawnData>("spawn.json") {
            Ok(data) => data
                .and_then(|data| data.location)
                .filter(|location| location.is_valid()),
            Err(error) => {
                backup_corrupt(&store, "spawn.json");
                tracing::error!("could not read spawn.json: {error}");
                None
            }
        };

        for issue in perms.validate() {
            tracing::warn!("permissions: {issue}");
        }
        tracing::info!(
            "loaded {} player profiles, {} warps, {} kits, {} holograms, {} portals from {}",
            profiles.len(),
            warps.len(),
            kits.kits.len(),
            holograms.len(),
            portals.len(),
            data_dir.display()
        );

        Ok(Self {
            config: RwLock::new(config),
            data_dir,
            store,
            profiles: RwLock::new(profiles),
            names: RwLock::new(names),
            warps: RwLock::new(warps),
            kits: RwLock::new(kits),
            holograms: RwLock::new(holograms),
            portals: RwLock::new(portals),
            audit: RwLock::new(audit),
            perms: RwLock::new(perms),
            spawn: RwLock::new(spawn),
            runtime: RwLock::new(Runtime::default()),
            tpa: Mutex::new(TpaState::default()),
            chat: Mutex::new(ChatState::default()),
            context: Mutex::new(None),
            content_permissions: Mutex::new(BTreeSet::new()),
            sessions: Mutex::new(HashMap::new()),
            tasks: Mutex::new(Vec::new()),
            started_at: now_unix(),
        })
    }

    /// Returns a copy of the current configuration.
    #[must_use]
    pub fn config(&self) -> Config {
        read(&self.config).clone()
    }

    /// Reloads `config.toml` from disk.
    pub fn reload_config(&self) -> Result<Config, String> {
        let text = self
            .store
            .read_text("config.toml")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "config.toml is missing".to_string())?;
        let mut config = Config::from_toml(&text).map_err(|error| error.to_string())?;
        config.sanitize();
        for issue in config.validate() {
            tracing::warn!("config {}: {}", issue.field, issue.message);
        }
        *write(&self.config) = config.clone();
        Ok(config)
    }

    /// Reloads warps from disk.
    pub fn reload_warps(&self) -> Result<(), String> {
        let warps = self
            .store
            .read::<WarpsFile>("warps.json")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "warps.json is missing".to_string())?
            .warps;
        *write(&self.warps) = normalize_warps(warps);
        Ok(())
    }

    /// Reloads kits from disk.
    pub fn reload_kits(&self) -> Result<(), String> {
        let kits = self
            .store
            .read_toml::<KitsFile>("kits.toml")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "kits.toml is missing".to_string())?;
        *write(&self.kits) = normalize_kits(kits);
        Ok(())
    }

    /// Reloads holograms from disk.
    pub fn reload_holograms(&self) -> Result<(), String> {
        let data = self
            .store
            .read::<HologramsFile>("holograms.json")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "holograms.json is missing".to_string())?;
        *write(&self.holograms) = normalize_holograms(data.holograms);
        Ok(())
    }

    /// Reloads portals from disk.
    pub fn reload_portals(&self) -> Result<(), String> {
        let data = self
            .store
            .read::<PortalsFile>("portals.json")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "portals.json is missing".to_string())?;
        *write(&self.portals) = normalize_portals(data.portals);
        Ok(())
    }

    /// Reloads the audit log from disk.
    pub fn reload_audit(&self) -> Result<(), String> {
        let data = self
            .store
            .read::<AuditLog>("audit.json")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "audit.json is missing".to_string())?;
        *write(&self.audit) = data;
        Ok(())
    }

    /// Reloads permissions from disk.
    pub fn reload_permissions(&self) -> Result<(), String> {
        let data = self
            .store
            .read::<PermissionData>("permissions.json")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "permissions.json is missing".to_string())?;
        let data = normalize_permissions(data);
        for issue in data.validate() {
            tracing::warn!("permissions: {issue}");
        }
        *write(&self.perms) = data;
        Ok(())
    }

    /// Reloads the saved spawn from disk.
    pub fn reload_spawn(&self) -> Result<(), String> {
        let spawn = self
            .store
            .read::<puc_core::model::SpawnData>("spawn.json")
            .map_err(|error| error.to_string())?
            .and_then(|data| data.location)
            .filter(|location| location.is_valid());
        *write(&self.spawn) = spawn;
        Ok(())
    }

    /// Ensures profiles and playtime sessions exist for players already online.
    ///
    /// A hot reload does not replay join events, so existing players would
    /// otherwise be missing from the profile index and their session timer.
    pub fn initialize_online(&self, server: &Server) {
        let now = now_unix();
        for player in server.get_all_players() {
            let uuid = player.get_id().to_string();
            self.ensure_profile(&uuid, &player.get_name());
            self.sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(uuid, now);
        }
    }

    /// Returns a profile by UUID.
    #[must_use]
    pub fn profile(&self, uuid: &str) -> Option<PlayerProfile> {
        read(&self.profiles).get(uuid).cloned()
    }

    /// Returns a profile by player name.
    #[must_use]
    pub fn profile_by_name(&self, name: &str) -> Option<PlayerProfile> {
        let key = name.to_ascii_lowercase();
        let uuid = read(&self.names).get(&key).cloned()?;
        self.profile(&uuid)
    }

    /// Returns the profile for `uuid`, creating and saving one if needed.
    pub fn ensure_profile(&self, uuid: &str, name: &str) -> PlayerProfile {
        if let Some(mut profile) = self.profile(uuid) {
            if profile.name != name && !name.trim().is_empty() {
                self.mutate_profile(uuid, |stored| stored.name = name.to_string());
                profile.name = name.to_string();
            }
            return profile;
        }
        let starting = puc_core::economy::Money::from_units(self.config().economy.starting_balance)
            .map_or(0, |money| money.cents());
        let profile = PlayerProfile::new(uuid, name, now_unix(), starting);
        {
            write(&self.profiles).insert(uuid.to_string(), profile.clone());
            write(&self.names).insert(name.to_ascii_lowercase(), uuid.to_string());
        }
        self.save_profile_snapshot(uuid, &profile);
        profile
    }

    /// Mutates a profile and writes the result to disk.
    ///
    /// Returns `None` when the profile does not exist. The lock is released
    /// before the write so file I/O never blocks readers.
    pub fn mutate_profile<R>(
        &self,
        uuid: &str,
        mutate: impl FnOnce(&mut PlayerProfile) -> R,
    ) -> Option<R> {
        let (result, snapshot, old_name) = {
            let mut profiles = write(&self.profiles);
            let profile = profiles.get_mut(uuid)?;
            let old_name = profile.name.clone();
            let result = mutate(profile);
            (result, profile.clone(), old_name)
        };
        self.update_name_index(&old_name, &snapshot, uuid);
        self.save_profile_snapshot(uuid, &snapshot);
        Some(result)
    }

    /// Mutates two profiles in one lock so a transfer can be applied atomically.
    ///
    /// Returns `None` when either profile is missing or both UUIDs are equal.
    pub fn mutate_two_profiles<R1, R2>(
        &self,
        first: &str,
        first_mut: impl FnOnce(&mut PlayerProfile) -> R1,
        second: &str,
        second_mut: impl FnOnce(&mut PlayerProfile) -> R2,
    ) -> Option<(R1, R2)> {
        if first == second {
            return None;
        }
        let (first_result, second_result, first_snapshot, second_snapshot, first_old, second_old) = {
            let mut profiles = write(&self.profiles);
            if !profiles.contains_key(first) || !profiles.contains_key(second) {
                return None;
            }
            let first_profile = profiles.get_mut(first)?;
            let first_old = first_profile.name.clone();
            let first_result = first_mut(first_profile);
            let first_snapshot = first_profile.clone();
            let second_profile = profiles.get_mut(second)?;
            let second_old = second_profile.name.clone();
            let second_result = second_mut(second_profile);
            let second_snapshot = second_profile.clone();
            (
                first_result,
                second_result,
                first_snapshot,
                second_snapshot,
                first_old,
                second_old,
            )
        };
        self.update_name_index(&first_old, &first_snapshot, first);
        self.update_name_index(&second_old, &second_snapshot, second);
        self.save_profile_snapshot(first, &first_snapshot);
        self.save_profile_snapshot(second, &second_snapshot);
        Some((first_result, second_result))
    }

    fn update_name_index(&self, old_name: &str, profile: &PlayerProfile, uuid: &str) {
        let new_name = profile.name.trim().to_ascii_lowercase();
        if !old_name.is_empty() && !old_name.eq_ignore_ascii_case(&profile.name) {
            write(&self.names).remove(&old_name.to_ascii_lowercase());
        }
        if new_name.is_empty() {
            return;
        }
        write(&self.names).insert(new_name, uuid.to_string());
    }

    fn save_profile_snapshot(&self, uuid: &str, profile: &PlayerProfile) {
        let path = format!("players/{uuid}.json");
        if let Err(error) = self.store.write(&path, profile) {
            tracing::error!("could not save {path}: {error}");
        }
    }

    /// Credits playtime for online sessions without ending them.
    ///
    /// Session starts move forward, so the leave handler only adds the time
    /// since the last autosave.
    fn flush_sessions(&self) {
        let now = now_unix();
        let sessions: Vec<(String, i64)> = {
            let mut sessions = self
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let starts: Vec<(String, i64)> = sessions
                .iter()
                .map(|(uuid, start)| (uuid.clone(), *start))
                .collect();
            for (uuid, _) in &starts {
                sessions.insert(uuid.clone(), now);
            }
            starts
        };
        if sessions.is_empty() {
            return;
        }
        let mut profiles = write(&self.profiles);
        for (uuid, start) in sessions {
            if let Some(profile) = profiles.get_mut(&uuid) {
                profile.record_leave(start, now);
            }
        }
    }

    /// Runs `f` with the host context while it is bound.
    pub fn with_context<R>(&self, f: impl FnOnce(&Context) -> R) -> Option<R> {
        let context = self
            .context
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        context.as_ref().map(f)
    }

    pub fn bind_context(&self, context: Context) {
        *self
            .context
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(context);
    }

    /// Remembers a host task so it can be cancelled on unload.
    pub fn track_task(&self, id: u32) {
        self.tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(id);
    }

    /// Takes all task IDs registered by this plugin instance.
    #[must_use]
    pub fn take_tasks(&self) -> Vec<u32> {
        std::mem::take(
            &mut *self
                .tasks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    /// Returns whether a node belongs to a kit, warp or other plugin content.
    #[must_use]
    pub fn is_content_permission(&self, node: &str) -> bool {
        self.content_permissions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(node)
    }

    /// Records a content permission registered by the startup loop.
    pub fn mark_content_permission(&self, node: &str) {
        self.content_permissions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(node.to_string());
    }

    /// Registers a kit or warp permission if the host has not seen it yet.
    pub fn register_content_permission(&self, node: &str, description: &str) {
        let node = node.trim();
        if node.is_empty() {
            return;
        }
        let context = self
            .context
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(context) = context.as_ref() else {
            return;
        };
        {
            let mut registered = self
                .content_permissions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !registered.insert(node.to_string()) {
                return;
            }
        }
        let permission = Permission {
            node: format!("{}{node}", crate::permissions::COMMAND_PERMISSION_PREFIX),
            description: description.to_string(),
            default: PermissionDefault::Deny,
            children: Vec::new(),
        };
        if let Err(error) = context.register_permission(&permission) {
            tracing::warn!("could not register content permission {node}: {error}");
        }
    }

    /// Registers permissions for warps and kits added since startup.
    pub fn register_content_permissions(&self) {
        let build_permission = self.config().protection.build_permission;
        if build_permission != "pumpkin.unified.build" {
            self.register_content_permission(
                &build_permission,
                "Build while protection is enabled",
            );
        }
        for limit in 1..=self.config().homes.max_limit {
            self.register_content_permission(
                &format!("pumpkin.unified.homes.{limit}"),
                &format!("Allow up to {limit} homes"),
            );
        }
        for (name, warp) in self.warps_snapshot() {
            let node = warp
                .permission
                .unwrap_or_else(|| format!("pumpkin.unified.warp.{name}"));
            self.register_content_permission(&node, "Use this warp");
        }
        for kit in self.kits_snapshot().values() {
            if let Some(node) = &kit.permission {
                self.register_content_permission(node, "Use this kit");
            }
        }
        for portal in self.portals_snapshot().values() {
            if let Some(node) = &portal.permission {
                self.register_content_permission(node, "Use this portal");
            }
        }
    }

    /// Writes every profile to disk.
    pub fn save_all_profiles(&self) {
        self.flush_sessions();
        let profiles: Vec<PlayerProfile> = read(&self.profiles).values().cloned().collect();
        for profile in profiles {
            self.save_profile_snapshot(&profile.uuid, &profile);
        }
    }

    /// Writes the warp table to disk.
    pub fn save_warps(&self) {
        let file = WarpsFile {
            warps: read(&self.warps).clone(),
        };
        if let Err(error) = self.store.write("warps.json", &file) {
            tracing::error!("could not save warps.json: {error}");
        }
    }

    /// Writes the kit table to disk.
    pub fn save_kits(&self) {
        let kits = read(&self.kits).clone();
        if let Err(error) = self.store.write_toml("kits.toml", &kits) {
            tracing::error!("could not save kits.toml: {error}");
        }
    }

    /// Writes the hologram table to disk.
    pub fn save_holograms(&self) {
        let file = HologramsFile {
            holograms: read(&self.holograms).clone(),
        };
        if let Err(error) = self.store.write("holograms.json", &file) {
            tracing::error!("could not save holograms.json: {error}");
        }
    }

    /// Writes the portal table to disk.
    pub fn save_portals(&self) {
        let file = PortalsFile {
            portals: read(&self.portals).clone(),
        };
        if let Err(error) = self.store.write("portals.json", &file) {
            tracing::error!("could not save portals.json: {error}");
        }
    }

    /// Writes the audit log to disk.
    pub fn save_audit(&self) {
        let audit = read(&self.audit).clone();
        if let Err(error) = self.store.write("audit.json", &audit) {
            tracing::error!("could not save audit.json: {error}");
        }
    }

    /// Appends an audit record when auditing is enabled.
    pub fn audit(&self, entry: AuditEntry) {
        let config = self.config();
        if !config.audit.enabled {
            return;
        }
        let max_entries = config.audit.max_entries;
        write(&self.audit).push(entry, max_entries);
    }

    /// Writes the permission table to disk.
    pub fn save_permissions(&self) {
        let perms = read(&self.perms).clone();
        if let Err(error) = self.store.write("permissions.json", &perms) {
            tracing::error!("could not save permissions.json: {error}");
        }
    }

    /// Writes the spawn to disk.
    pub fn save_spawn(&self) {
        let data = puc_core::model::SpawnData {
            location: read(&self.spawn).clone(),
        };
        if let Err(error) = self.store.write("spawn.json", &data) {
            tracing::error!("could not save spawn.json: {error}");
        }
    }

    /// Flushes every data file.
    pub fn save_all(&self) {
        self.save_all_profiles();
        self.save_warps();
        self.save_kits();
        self.save_holograms();
        self.save_portals();
        self.save_audit();
        self.save_permissions();
        self.save_spawn();
    }

    /// Returns the remaining cooldown in seconds for an action.
    #[must_use]
    pub fn cooldown_remaining(&self, uuid: &str, action: &str, now: i64) -> i64 {
        read(&self.runtime)
            .cooldowns
            .get(uuid)
            .and_then(|actions| actions.get(action))
            .map_or(0, |expires| expires.saturating_sub(now).max(0))
    }

    /// Starts a cooldown for an action.
    pub fn set_cooldown(&self, uuid: &str, action: &str, seconds: u64, now: i64) {
        if seconds == 0 {
            return;
        }
        let until = now.saturating_add(i64::try_from(seconds).unwrap_or(i64::MAX));
        write(&self.runtime)
            .cooldowns
            .entry(uuid.to_string())
            .or_default()
            .insert(action.to_string(), until);
    }

    /// Returns `true` when the player is marked AFK.
    #[must_use]
    pub fn is_afk(&self, uuid: &str) -> bool {
        read(&self.runtime).afk_since.contains_key(uuid)
    }

    /// Marks a player as AFK or active.
    pub fn set_afk(&self, uuid: &str, afk: bool, now: i64) {
        let mut runtime = write(&self.runtime);
        if afk {
            runtime.afk_since.entry(uuid.to_string()).or_insert(now);
        } else {
            runtime.afk_since.remove(uuid);
        }
    }

    /// Returns the primary group name for a player.
    #[must_use]
    pub fn primary_group(&self, uuid: &str) -> String {
        read(&self.perms)
            .primary_group(uuid)
            .unwrap_or_else(|| puc_core::permissions::DEFAULT_GROUP.to_string())
    }

    /// Returns the current kit table.
    #[must_use]
    pub fn kits_snapshot(&self) -> BTreeMap<String, Kit> {
        read(&self.kits).kits.clone()
    }

    /// Returns a copy of the warp table.
    #[must_use]
    pub fn warps_snapshot(&self) -> BTreeMap<String, Warp> {
        read(&self.warps).clone()
    }

    /// Returns a copy of the hologram table.
    #[must_use]
    pub fn holograms_snapshot(&self) -> BTreeMap<String, Hologram> {
        read(&self.holograms).clone()
    }

    /// Returns a copy of the portal table.
    #[must_use]
    pub fn portals_snapshot(&self) -> BTreeMap<String, Portal> {
        read(&self.portals).clone()
    }

    /// Returns a copy of the audit log.
    #[must_use]
    pub fn audit_snapshot(&self) -> AuditLog {
        read(&self.audit).clone()
    }
}

fn resolve_data_dir(context: &Context) -> PathBuf {
    let preferred = PathBuf::from(context.get_data_folder());
    let candidates = [
        preferred.clone(),
        PathBuf::from("data"),
        PathBuf::from("plugins").join("data").join(PLUGIN_NAME),
    ];
    for candidate in candidates {
        if fs::create_dir_all(&candidate).is_err() {
            continue;
        }
        let probe = candidate.join(".puc-write-test");
        if fs::write(&probe, b"ok").is_ok() {
            let _ = fs::remove_file(probe);
            return candidate;
        }
    }
    tracing::warn!(
        "no writable data folder found; using {} and expecting writes to fail",
        preferred.display()
    );
    preferred
}

fn load_config(store: &JsonStore) -> Config {
    match store.read_text("config.toml") {
        Ok(Some(text)) => match Config::from_toml(&text) {
            Ok(mut config) => {
                config.sanitize();
                for issue in config.validate() {
                    tracing::warn!("config {}: {}", issue.field, issue.message);
                }
                config
            }
            Err(error) => {
                backup_corrupt(store, "config.toml");
                tracing::error!("config.toml is invalid, using defaults: {error}");
                Config::default()
            }
        },
        Ok(None) => {
            if let Err(error) = store.write_text("config.toml", DEFAULT_CONFIG) {
                tracing::error!("could not write default config.toml: {error}");
            }
            match Config::from_toml(DEFAULT_CONFIG) {
                Ok(mut config) => {
                    config.sanitize();
                    config
                }
                Err(error) => {
                    tracing::error!("built-in default config is invalid: {error}");
                    Config::default()
                }
            }
        }
        Err(error) => {
            tracing::error!("could not read config.toml: {error}");
            Config::default()
        }
    }
}

fn load_profiles(store: &JsonStore) -> BTreeMap<String, PlayerProfile> {
    let mut profiles = BTreeMap::new();
    let files = match store.list_json("players") {
        Ok(files) => files,
        Err(error) => {
            tracing::error!("could not list player profiles: {error}");
            return profiles;
        }
    };
    for file in files.into_iter().take(100_000) {
        match store.read::<PlayerProfile>(&format!("players/{file}.json")) {
            Ok(Some(mut profile)) => {
                // The file name is authoritative so a copied profile cannot
                // create a second identity or a path outside players/.
                let uuid = file.to_ascii_lowercase();
                if profile.uuid != uuid {
                    profile.uuid = uuid;
                }
                profile.name = profile.name.trim().to_string();
                truncate_chars(&mut profile.name, 64);
                profile.last_location =
                    profile.last_location.filter(|location| location.is_valid());
                profile.death_location = profile
                    .death_location
                    .filter(|location| location.is_valid());
                profile.homes = normalize_keys(profile.homes)
                    .into_iter()
                    .filter(|(_, home)| home.location.is_valid())
                    .take(1000)
                    .collect();
                profile.kit_cooldowns = normalize_keys(profile.kit_cooldowns)
                    .into_iter()
                    .take(1000)
                    .collect();
                if profile.warnings.len() > 1000 {
                    let excess = profile.warnings.len() - 1000;
                    profile.warnings.drain(..excess);
                }
                for warning in &mut profile.warnings {
                    truncate_chars(&mut warning.reason, 256);
                    truncate_chars(&mut warning.issued_by, 64);
                }
                if profile.ip_history.len() > 50 {
                    let excess = profile.ip_history.len() - 50;
                    profile.ip_history.drain(..excess);
                }
                for record in &mut profile.ip_history {
                    truncate_chars(&mut record.ip, 64);
                }
                profiles.insert(profile.uuid.clone(), profile);
            }
            Ok(None) => {}
            Err(error) => {
                backup_corrupt(store, &format!("players/{file}.json"));
                tracing::error!("skipping players/{file}.json: {error}");
            }
        }
    }
    profiles
}

fn load_warps(store: &JsonStore) -> BTreeMap<String, Warp> {
    match store.read::<WarpsFile>("warps.json") {
        Ok(Some(file)) => normalize_warps(file.warps),
        Ok(None) => {
            let file = WarpsFile::default();
            if let Err(error) = store.write("warps.json", &file) {
                tracing::error!("could not write default warps.json: {error}");
            }
            file.warps
        }
        Err(error) => {
            backup_corrupt(store, "warps.json");
            tracing::error!("could not read warps.json: {error}");
            BTreeMap::new()
        }
    }
}

fn load_kits(store: &JsonStore) -> KitsFile {
    match store.read_toml::<KitsFile>("kits.toml") {
        Ok(Some(kits)) => normalize_kits(kits),
        Ok(None) => {
            if let Err(error) = store.write_text("kits.toml", DEFAULT_KITS) {
                tracing::error!("could not write default kits.toml: {error}");
            }
            match toml::from_str::<KitsFile>(DEFAULT_KITS) {
                Ok(kits) => normalize_kits(kits),
                Err(error) => {
                    tracing::error!("built-in default kits.toml is invalid: {error}");
                    KitsFile::default()
                }
            }
        }
        Err(error) => {
            backup_corrupt(store, "kits.toml");
            tracing::error!("kits.toml is invalid: {error}");
            KitsFile::default()
        }
    }
}

fn load_holograms(store: &JsonStore) -> BTreeMap<String, Hologram> {
    match store.read::<HologramsFile>("holograms.json") {
        Ok(Some(file)) => normalize_holograms(file.holograms),
        Ok(None) => {
            let file = HologramsFile::default();
            if let Err(error) = store.write("holograms.json", &file) {
                tracing::error!("could not write default holograms.json: {error}");
            }
            file.holograms
        }
        Err(error) => {
            backup_corrupt(store, "holograms.json");
            tracing::error!("could not read holograms.json: {error}");
            BTreeMap::new()
        }
    }
}

fn load_portals(store: &JsonStore) -> BTreeMap<String, Portal> {
    match store.read::<PortalsFile>("portals.json") {
        Ok(Some(file)) => normalize_portals(file.portals),
        Ok(None) => {
            let file = PortalsFile::default();
            if let Err(error) = store.write("portals.json", &file) {
                tracing::error!("could not write default portals.json: {error}");
            }
            file.portals
        }
        Err(error) => {
            backup_corrupt(store, "portals.json");
            tracing::error!("could not read portals.json: {error}");
            BTreeMap::new()
        }
    }
}

fn load_audit(store: &JsonStore) -> AuditLog {
    match store.read::<AuditLog>("audit.json") {
        Ok(Some(mut audit)) => {
            const MAX_LOADED_ENTRIES: usize = 100_000;
            if audit.entries.len() > MAX_LOADED_ENTRIES {
                let excess = audit.entries.len() - MAX_LOADED_ENTRIES;
                audit.entries.drain(..excess);
            }
            for entry in &mut audit.entries {
                truncate_chars(&mut entry.kind, 32);
                truncate_chars(&mut entry.actor, 64);
                truncate_chars(&mut entry.actor_uuid, 64);
                truncate_chars(&mut entry.detail, 256);
                truncate_chars(&mut entry.world, 128);
            }
            audit
        }
        Ok(None) => {
            let audit = AuditLog::default();
            if let Err(error) = store.write("audit.json", &audit) {
                tracing::error!("could not write default audit.json: {error}");
            }
            audit
        }
        Err(error) => {
            backup_corrupt(store, "audit.json");
            tracing::error!("could not read audit.json: {error}");
            AuditLog::default()
        }
    }
}

fn normalize_holograms(holograms: BTreeMap<String, Hologram>) -> BTreeMap<String, Hologram> {
    let mut normalized = BTreeMap::new();
    for (key, mut hologram) in holograms.into_iter().take(1_000) {
        let Some(name) = normalize_key(&key) else {
            tracing::warn!("holograms.json: skipping hologram with invalid name '{key}'");
            continue;
        };
        if !hologram.location.is_valid() {
            tracing::warn!("holograms.json: skipping hologram '{name}' with an invalid location");
            continue;
        }
        hologram.name.clone_from(&name);
        hologram.lines.truncate(64);
        for line in &mut hologram.lines {
            truncate_chars(line, 256);
        }
        if let Some(item) = &mut hologram.item {
            let trimmed = item.trim().to_string();
            if !puc_core::model::valid_resource_id(&trimmed) {
                tracing::warn!("holograms.json: hologram '{name}' has an invalid item id");
                continue;
            }
            *item = if trimmed.contains(':') {
                trimmed
            } else {
                format!("minecraft:{trimmed}")
            };
        }
        hologram.scale = if hologram.scale.is_finite() {
            hologram.scale.clamp(0.25, 4.0)
        } else {
            1.0
        };
        truncate_chars(&mut hologram.created_by, 64);
        if let Some(uuid) = &mut hologram.entity_uuid {
            truncate_chars(uuid, 64);
        }
        normalized.insert(name, hologram);
    }
    normalized
}

fn normalize_portals(portals: BTreeMap<String, Portal>) -> BTreeMap<String, Portal> {
    let mut normalized = BTreeMap::new();
    for (key, mut portal) in portals.into_iter().take(1_000) {
        let Some(name) = normalize_key(&key) else {
            tracing::warn!("portals.json: skipping portal with invalid name '{key}'");
            continue;
        };
        if !portal.location.is_valid() || !portal.destination.is_valid() {
            tracing::warn!("portals.json: skipping portal '{name}' with an invalid location");
            continue;
        }
        portal.name.clone_from(&name);
        portal.permission = normalize_permission_node(portal.permission);
        truncate_chars(&mut portal.created_by, 64);
        normalized.insert(name, portal);
    }
    normalized
}

fn normalize_warps(warps: BTreeMap<String, Warp>) -> BTreeMap<String, Warp> {
    let mut normalized = BTreeMap::new();
    for (key, mut warp) in warps.into_iter().take(1_000) {
        let Some(name) = normalize_key(&key) else {
            tracing::warn!("warps.json: skipping warp with invalid name '{key}'");
            continue;
        };
        if !warp.location.is_valid() {
            tracing::warn!("warps.json: skipping warp '{name}' with an invalid location");
            continue;
        }
        warp.name.clone_from(&name);
        warp.permission = normalize_permission_node(warp.permission);
        truncate_chars(&mut warp.description, 128);
        truncate_chars(&mut warp.created_by, 64);
        if normalized.insert(name.clone(), warp).is_some() {
            tracing::warn!("warps.json: duplicate warp '{name}' after normalization");
        }
    }
    normalized
}

fn normalize_kits(kits: KitsFile) -> KitsFile {
    const MAX_KIT_COOLDOWN_SECONDS: u64 = 7 * 24 * 60 * 60;
    let mut normalized = BTreeMap::new();
    for (key, mut kit) in kits.kits.into_iter().take(200) {
        let Some(name) = normalize_key(&key) else {
            tracing::warn!("kits.toml: skipping kit with invalid name '{key}'");
            continue;
        };
        kit.name.clone_from(&name);
        kit.permission = normalize_permission_node(kit.permission);
        kit.cooldown_seconds = kit.cooldown_seconds.min(MAX_KIT_COOLDOWN_SECONDS);
        truncate_chars(&mut kit.description, 256);
        kit.items.retain(|item| {
            let item_id = item.item.trim();
            !item_id.is_empty() && puc_core::model::valid_resource_id(item_id)
        });
        kit.items.truncate(100);
        for item in &mut kit.items {
            item.item = item.item.trim().to_string();
            truncate_chars(&mut item.item, 128);
            item.count = item.count.clamp(1, 64);
            if let Some(name) = &mut item.name {
                truncate_chars(name, 128);
            }
            item.lore.truncate(20);
            for line in &mut item.lore {
                truncate_chars(line, 128);
            }
            item.enchantments.retain(|enchantment| {
                let id = enchantment.id.trim();
                !id.is_empty() && puc_core::model::valid_resource_id(id)
            });
            item.enchantments.truncate(20);
            for enchantment in &mut item.enchantments {
                enchantment.id = enchantment.id.trim().to_string();
                truncate_chars(&mut enchantment.id, 128);
                enchantment.level = enchantment.level.clamp(1, 255);
            }
        }
        kit.commands = kit
            .commands
            .iter()
            .map(|command| {
                command
                    .replace(['\n', '\r'], " ")
                    .trim()
                    .trim_start_matches('/')
                    .to_string()
            })
            .filter(|command| !command.is_empty())
            .take(100)
            .map(|mut command| {
                truncate_chars(&mut command, 256);
                command
            })
            .collect();
        if normalized.insert(name.clone(), kit).is_some() {
            tracing::warn!("kits.toml: duplicate kit '{name}' after normalization");
        }
    }
    KitsFile { kits: normalized }
}

fn normalize_permission_node(node: Option<String>) -> Option<String> {
    node.map(|node| node.trim().to_ascii_lowercase())
        .filter(|node| {
            !node.is_empty() && node.len() <= 128 && !node.chars().any(char::is_whitespace)
        })
}

fn normalize_keys<T>(values: BTreeMap<String, T>) -> BTreeMap<String, T> {
    values
        .into_iter()
        .filter_map(|(key, value)| normalize_key(&key).map(|key| (key, value)))
        .collect()
}

fn truncate_chars(value: &mut String, limit: usize) {
    if value.chars().count() > limit {
        *value = value.chars().take(limit).collect();
    }
}

fn normalize_permissions(data: PermissionData) -> PermissionData {
    const MAX_GROUPS: usize = 1_000;
    const MAX_USERS: usize = 100_000;
    const MAX_PARENTS: usize = 100;
    const MAX_PERMISSIONS: usize = 1_000;

    fn permissions(
        map: std::collections::BTreeMap<String, bool>,
    ) -> std::collections::BTreeMap<String, bool> {
        map.into_iter()
            .filter(|(node, _)| {
                let node = node.trim();
                !node.is_empty() && node.len() <= 128 && !node.chars().any(char::is_whitespace)
            })
            .take(MAX_PERMISSIONS)
            .map(|(node, value)| (node.trim().to_ascii_lowercase(), value))
            .collect()
    }

    let mut normalized = PermissionData::default();
    for (key, mut group) in data.groups.into_iter().take(MAX_GROUPS) {
        let Some(key) = normalize_key(&key) else {
            tracing::warn!("permissions.json: skipping group with invalid name '{key}'");
            continue;
        };
        group.name.clone_from(&key);
        group.parents = group
            .parents
            .into_iter()
            .filter_map(|parent| normalize_key(&parent))
            .take(MAX_PARENTS)
            .collect();
        group.parents.sort();
        group.parents.dedup();
        group.permissions = permissions(group.permissions);
        truncate_chars(&mut group.prefix, 64);
        truncate_chars(&mut group.suffix, 64);
        if normalized.groups.contains_key(&key) {
            tracing::warn!("permissions.json: duplicate group '{key}' after normalization");
        }
        normalized.groups.insert(key, group);
    }
    normalized
        .groups
        .entry(puc_core::permissions::DEFAULT_GROUP.to_string())
        .or_insert_with(|| puc_core::permissions::Group {
            name: puc_core::permissions::DEFAULT_GROUP.to_string(),
            ..Default::default()
        });

    for (uuid, mut user) in data.users.into_iter().take(MAX_USERS) {
        let uuid = uuid.trim().to_ascii_lowercase();
        if uuid.is_empty() {
            continue;
        }
        user.groups = user
            .groups
            .into_iter()
            .filter_map(|group| normalize_key(&group))
            .take(MAX_PARENTS)
            .collect();
        user.groups.sort();
        user.groups.dedup();
        user.permissions = permissions(user.permissions);
        if let Some(prefix) = &mut user.prefix {
            truncate_chars(prefix, 64);
        }
        if let Some(suffix) = &mut user.suffix {
            truncate_chars(suffix, 64);
        }
        if normalized.users.contains_key(&uuid) {
            tracing::warn!("permissions.json: duplicate user '{uuid}' after normalization");
        }
        normalized.users.insert(uuid, user);
    }
    normalized
}

fn backup_corrupt(store: &JsonStore, relative: &str) {
    if let Ok(Some(text)) = store.read_text(relative) {
        let backup = format!("{relative}.corrupt-{}", now_unix());
        if let Err(error) = store.write_text(&backup, &text) {
            tracing::error!("could not back up {relative}: {error}");
        }
    }
}

fn load_permissions(store: &JsonStore) -> PermissionData {
    match store.read::<PermissionData>("permissions.json") {
        Ok(Some(data)) => normalize_permissions(data),
        Ok(None) => {
            let data = PermissionData::with_default_group();
            if let Err(error) = store.write("permissions.json", &data) {
                tracing::error!("could not write default permissions.json: {error}");
            }
            data
        }
        Err(error) => {
            backup_corrupt(store, "permissions.json");
            tracing::error!("permissions.json is invalid, using defaults: {error}");
            PermissionData::with_default_group()
        }
    }
}

pub(crate) fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The config written on first run. Kept in the repository so it can carry comments.
pub const DEFAULT_CONFIG: &str = include_str!("../../../config.default.toml");

/// The kit file written on first run, including the starter kit.
pub const DEFAULT_KITS: &str = include_str!("../../../kits.default.toml");

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_KITS, normalize_holograms, normalize_kits, normalize_permissions, normalize_warps,
    };
    use puc_core::{
        model::{Hologram, Kit, KitItem, KitsFile, Warp},
        permissions::{Group, PermissionData, UserEntry},
    };
    use std::collections::BTreeMap;

    #[test]
    fn default_kits_load_with_starter() {
        let kits: KitsFile = toml::from_str(DEFAULT_KITS).unwrap_or_default();
        let kits = normalize_kits(kits);
        assert!(kits.kits.contains_key("starter"));
        assert!(!kits.kits["starter"].items.is_empty());
    }

    #[test]
    fn normalizes_hand_edited_permission_keys() {
        let mut data = PermissionData::default();
        data.groups.insert(
            "VIP".to_string(),
            Group {
                name: "VIP".to_string(),
                parents: vec!["Default".to_string()],
                permissions: [("Pumpkin.Unified.Fly".to_string(), true)]
                    .into_iter()
                    .collect(),
                ..Group::default()
            },
        );
        data.users.insert(
            "uuid".to_string(),
            UserEntry {
                groups: vec!["VIP".to_string()],
                permissions: [("Pumpkin.Unified.Home".to_string(), false)]
                    .into_iter()
                    .collect(),
                ..UserEntry::default()
            },
        );

        let normalized = normalize_permissions(data);
        assert!(normalized.groups.contains_key("default"));
        assert!(normalized.groups.contains_key("vip"));
        assert_eq!(normalized.groups["vip"].parents, vec!["default"]);
        assert!(
            normalized.groups["vip"]
                .permissions
                .contains_key("pumpkin.unified.fly")
        );
        assert_eq!(normalized.users["uuid"].groups, vec!["vip"]);
        assert!(
            normalized.users["uuid"]
                .permissions
                .contains_key("pumpkin.unified.home")
        );
    }

    #[test]
    fn normalizes_hand_edited_warp_and_kit_keys() {
        let warps = BTreeMap::from([(
            "HOME".to_string(),
            Warp {
                name: String::new(),
                permission: Some(" Vip.Use ".to_string()),
                ..Warp::default()
            },
        )]);
        let warps = normalize_warps(warps);
        assert_eq!(warps["home"].name, "home");
        assert_eq!(warps["home"].permission.as_deref(), Some("vip.use"));

        let kits = KitsFile {
            kits: BTreeMap::from([(
                "Starter".to_string(),
                Kit {
                    items: vec![KitItem {
                        item: "minecraft:stone".to_string(),
                        count: 0,
                        ..KitItem::default()
                    }],
                    ..Kit::default()
                },
            )]),
        };
        let kits = normalize_kits(kits);
        assert_eq!(kits.kits["starter"].items[0].count, 1);
    }

    #[test]
    fn normalizes_hologram_items_and_drops_invalid_ones() {
        let holograms = BTreeMap::from([
            (
                "TEXT".to_string(),
                Hologram {
                    lines: vec!["Hello".to_string()],
                    ..Hologram::default()
                },
            ),
            (
                "ITEM".to_string(),
                Hologram {
                    item: Some("diamond".to_string()),
                    ..Hologram::default()
                },
            ),
            (
                "BAD".to_string(),
                Hologram {
                    item: Some("two words".to_string()),
                    ..Hologram::default()
                },
            ),
        ]);
        let normalized = normalize_holograms(holograms);
        assert_eq!(normalized["text"].item, None);
        assert_eq!(
            normalized["item"].item.as_deref(),
            Some("minecraft:diamond")
        );
        assert!(!normalized.contains_key("bad"));
    }
}
