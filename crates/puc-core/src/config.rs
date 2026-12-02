//! Configuration schema.
//!
//! Every section has defaults and `#[serde(default)]`, so an administrator can
//! keep a short config file and still get a complete, valid configuration.

use serde::{Deserialize, Serialize};

/// The complete plugin configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// General behaviour.
    pub general: GeneralConfig,
    /// Persistence behaviour.
    pub storage: StorageConfig,
    /// Economy settings.
    pub economy: EconomyConfig,
    /// Home settings.
    pub homes: HomesConfig,
    /// Warp settings.
    pub warps: WarpsConfig,
    /// Teleport request settings.
    pub tpa: TpaConfig,
    /// Kit settings.
    pub kits: KitsConfig,
    /// Moderation settings.
    pub moderation: ModerationConfig,
    /// Chat formatting.
    pub chat: ChatConfig,
    /// Tab list formatting.
    pub tab: TabConfig,
    /// AFK detection.
    pub afk: AfkConfig,
    /// Announcements and scheduled commands.
    pub scheduler: SchedulerConfig,
    /// Permission engine.
    pub permissions: PermissionsConfig,
    /// Optional build protection.
    pub protection: ProtectionConfig,
    /// Floating text displays.
    pub holograms: HologramsConfig,
    /// Right-click block portals.
    pub portals: PortalsConfig,
    /// Player and staff audit log.
    pub audit: AuditConfig,
    /// Elevators and command signs.
    pub interactive: InteractiveConfig,
}

/// General messages and teleport history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GeneralConfig {
    /// Prefix used by plugin messages.
    pub prefix: String,
    /// Join message. Empty leaves the vanilla message alone.
    pub join_message: String,
    /// Leave message. Empty leaves the vanilla message alone.
    pub leave_message: String,
    /// Remember the previous location so `/back` works after teleports.
    pub back_on_teleport: bool,
    /// Remember the death location so `/back` works after dying.
    pub back_on_death: bool,
    /// `/motd` text. Empty shows the server MOTD.
    pub motd: String,
    /// `/rules` lines.
    pub rules: Vec<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            prefix: "&6Pumpkin&eCore&r".to_string(),
            join_message: String::new(),
            leave_message: String::new(),
            back_on_teleport: true,
            back_on_death: true,
            motd: String::new(),
            rules: Vec::new(),
        }
    }
}

/// Persistence settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StorageConfig {
    /// How often dirty player profiles are flushed, in seconds.
    pub autosave_seconds: u64,
    /// Maximum number of IP addresses kept per player.
    pub max_ip_history: usize,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            autosave_seconds: 300,
            max_ip_history: 5,
        }
    }
}

/// Economy settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EconomyConfig {
    /// Enables balance, pay and admin economy commands.
    pub enabled: bool,
    /// Balance given to a first-time player.
    pub starting_balance: f64,
    /// Lowest allowed balance.
    pub min_balance: f64,
    /// Highest allowed balance.
    pub max_balance: f64,
    /// Currency symbol used by `{symbol}`.
    pub currency_symbol: String,
    /// Display template.
    pub currency_format: String,
    /// Decimal places shown, 0-2.
    pub decimals: u8,
    /// Percentage taken from `/pay`, 0 disables the tax.
    pub pay_tax_percent: f64,
}

impl Default for EconomyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            starting_balance: 100.0,
            min_balance: 0.0,
            max_balance: 1_000_000_000.0,
            currency_symbol: "$".to_string(),
            currency_format: "{symbol}{amount}".to_string(),
            decimals: 2,
            pay_tax_percent: 0.0,
        }
    }
}

/// Home settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HomesConfig {
    /// Enables homes.
    pub enabled: bool,
    /// Default number of homes.
    pub default_limit: u32,
    /// Upper bound used by permission-based limits.
    pub max_limit: u32,
    /// Cooldown between home teleports.
    pub teleport_cooldown_seconds: u64,
    /// Allow homes in other worlds.
    pub allow_cross_world: bool,
}

impl Default for HomesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_limit: 3,
            max_limit: 20,
            teleport_cooldown_seconds: 0,
            allow_cross_world: true,
        }
    }
}

/// Warp settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WarpsConfig {
    /// Enables warps.
    pub enabled: bool,
    /// Cooldown between warp teleports.
    pub teleport_cooldown_seconds: u64,
    /// Require `pumpkin.unified.warp.<name>` for each warp.
    pub per_warp_permissions: bool,
    /// Warps shown per page.
    pub list_per_page: usize,
}

impl Default for WarpsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            teleport_cooldown_seconds: 0,
            per_warp_permissions: false,
            list_per_page: 10,
        }
    }
}

/// Teleport request settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TpaConfig {
    /// Enables teleport requests.
    pub enabled: bool,
    /// How long a request stays valid.
    pub timeout_seconds: u64,
    /// Allow requests across worlds.
    pub cross_world: bool,
    /// Allow `/tpahere`.
    pub allow_tpahere: bool,
}

impl Default for TpaConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout_seconds: 60,
            cross_world: true,
            allow_tpahere: true,
        }
    }
}

/// Kit settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct KitsConfig {
    /// Enables kits.
    pub enabled: bool,
    /// Cooldown used when a kit does not define one.
    pub default_cooldown_seconds: u64,
    /// Announce kit claims to the player only, never globally.
    pub announce: bool,
}

impl Default for KitsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_cooldown_seconds: 300,
            announce: true,
        }
    }
}

/// Moderation settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ModerationConfig {
    /// Enables moderation commands.
    pub enabled: bool,
    /// Default `/tempban` duration.
    pub default_tempban_seconds: u64,
    /// Days after which warnings are removed. Zero keeps them forever.
    pub warn_expire_days: u64,
    /// Broadcast bans to everyone.
    pub broadcast_bans: bool,
    /// Also block commands while muted.
    pub mute_blocks_commands: bool,
    /// Keep inventories on death.
    pub keep_inventory_on_death: bool,
}

impl Default for ModerationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_tempban_seconds: 86_400,
            warn_expire_days: 30,
            broadcast_bans: true,
            mute_blocks_commands: false,
            keep_inventory_on_death: false,
        }
    }
}

/// Chat settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChatConfig {
    /// Enables chat formatting and moderation.
    pub enabled: bool,
    /// Format string. Empty leaves vanilla chat untouched.
    pub format: String,
    /// Cancel the original chat message when formatting.
    pub override_vanilla: bool,
    /// Maximum message length.
    pub max_length: usize,
    /// Words replaced with asterisks.
    pub blocked_words: Vec<String>,
    /// Local chat radius in blocks. Zero means global.
    pub local_range: f64,
}

impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            format: "{prefix}{name}{suffix}&7: &f{message}".to_string(),
            override_vanilla: true,
            max_length: 256,
            blocked_words: Vec::new(),
            local_range: 0.0,
        }
    }
}

/// Tab list settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TabConfig {
    /// Enables the tab list header and footer.
    pub enabled: bool,
    /// Refresh interval in seconds.
    pub update_seconds: u64,
    /// Header template.
    pub header: String,
    /// Footer template.
    pub footer: String,
}

impl Default for TabConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            update_seconds: 5,
            header: "&6Pumpkin &7| &f{online}/{max}".to_string(),
            footer: "&7TPS &a{tps} &8| &7Ping &a{ping}ms".to_string(),
        }
    }
}

/// AFK settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AfkConfig {
    /// Enables automatic AFK detection.
    pub enabled: bool,
    /// Seconds without movement before a player is marked AFK.
    pub timeout_seconds: u64,
    /// Announce AFK changes.
    pub broadcast: bool,
    /// Kick after this many seconds AFK. Zero disables.
    pub kick_after_seconds: u64,
}

impl Default for AfkConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout_seconds: 300,
            broadcast: true,
            kick_after_seconds: 0,
        }
    }
}

/// One scheduled console command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ScheduledTask {
    /// Name used in logs.
    pub name: String,
    /// Seconds between runs.
    pub interval_seconds: u64,
    /// Console command, without a leading slash.
    pub command: String,
    /// Run once when the server starts.
    pub run_immediately: bool,
}

impl Default for ScheduledTask {
    fn default() -> Self {
        Self {
            name: String::new(),
            interval_seconds: 300,
            command: String::new(),
            run_immediately: false,
        }
    }
}

/// Announcements and scheduled commands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SchedulerConfig {
    /// Enables announcements and tasks.
    pub enabled: bool,
    /// Seconds between announcements.
    pub announcement_interval_seconds: u64,
    /// Announcement lines, rotated in order.
    pub announcements: Vec<String>,
    /// Extra console commands.
    pub tasks: Vec<ScheduledTask>,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            announcement_interval_seconds: 300,
            announcements: Vec::new(),
            tasks: Vec::new(),
        }
    }
}

/// Permission engine settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PermissionsConfig {
    /// Enables group-based permission overrides.
    pub enabled: bool,
    /// Also answer checks for vanilla command nodes using group data.
    pub apply_to_vanilla_commands: bool,
    /// Treat `essentials.*` nodes as aliases for `pumpkin.unified.*`.
    pub essentials_aliases: bool,
}

impl Default for PermissionsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            apply_to_vanilla_commands: false,
            essentials_aliases: true,
        }
    }
}

/// Optional build protection.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProtectionConfig {
    /// Cancel block break and place for players without the build node.
    pub enabled: bool,
    /// Node required to build when protection is enabled.
    pub build_permission: String,
}

impl Default for ProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            build_permission: "pumpkin.unified.build".to_string(),
        }
    }
}

/// Floating text display settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HologramsConfig {
    /// Enables `/hologram` and display restoration.
    pub enabled: bool,
    /// Maximum lines per hologram.
    pub max_lines: usize,
    /// Maximum number of holograms.
    pub max_holograms: usize,
    /// Text line width passed to the client.
    pub line_width: u16,
    /// Whether the text is visible through blocks.
    pub see_through: bool,
    /// Whether the text has a drop shadow.
    pub shadow: bool,
}

impl Default for HologramsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_lines: 16,
            max_holograms: 100,
            line_width: 200,
            see_through: false,
            shadow: true,
        }
    }
}

/// Right-click block portal settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PortalsConfig {
    /// Enables portal creation and use.
    pub enabled: bool,
    /// Maximum number of portals.
    pub max_portals: usize,
    /// Cooldown between portal uses per player.
    pub cooldown_seconds: u64,
}

impl Default for PortalsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_portals: 200,
            cooldown_seconds: 3,
        }
    }
}

/// Audit log settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AuditConfig {
    /// Enables the audit log.
    pub enabled: bool,
    /// Maximum retained records.
    pub max_entries: usize,
    /// Record block break and place events.
    pub log_blocks: bool,
    /// Record command use.
    pub log_commands: bool,
    /// Record joins and leaves.
    pub log_joins: bool,
    /// Record economy changes.
    pub log_economy: bool,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_entries: 5_000,
            log_blocks: true,
            log_commands: false,
            log_joins: true,
            log_economy: true,
        }
    }
}

/// Interactive block settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InteractiveConfig {
    /// Enables elevators and command signs.
    pub enabled: bool,
    /// Block that acts as an elevator when right-clicked.
    pub elevator_block: String,
    /// Maximum vertical search distance.
    pub elevator_max_distance: u32,
    /// Enables command signs.
    pub command_signs: bool,
    /// First-line marker that turns a sign into a command sign.
    pub command_sign_prefix: String,
    /// Per-player command-sign cooldown.
    pub command_sign_cooldown_seconds: u64,
}

impl Default for InteractiveConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            elevator_block: "minecraft:emerald_block".to_string(),
            elevator_max_distance: 64,
            command_signs: true,
            command_sign_prefix: "[puc]".to_string(),
            command_sign_cooldown_seconds: 1,
        }
    }
}

/// How serious a configuration problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The value was clamped; the plugin still starts.
    Warning,
    /// The section cannot work as written and is disabled or reset.
    Error,
}

/// One configuration problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
    /// Section or field name.
    pub field: String,
    /// What is wrong.
    pub message: String,
    /// How serious it is.
    pub severity: Severity,
}

impl Config {
    /// Parses a TOML document, filling missing fields from defaults.
    pub fn from_toml(input: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(input)
    }

    /// Serialises the configuration to TOML.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// Clamps values that would otherwise cause arithmetic or scheduling problems.
    pub fn sanitize(&mut self) {
        const MAX_TASK_INTERVAL_SECONDS: u64 = 7 * 24 * 60 * 60;
        fn truncate(value: &mut String, limit: usize) {
            if value.chars().count() > limit {
                *value = value.chars().take(limit).collect();
            }
        }
        truncate(&mut self.general.prefix, 128);
        truncate(&mut self.general.motd, 1024);
        truncate(&mut self.general.join_message, 256);
        truncate(&mut self.general.leave_message, 256);
        self.general.rules.truncate(100);
        for rule in &mut self.general.rules {
            truncate(rule, 256);
        }
        let economy = &mut self.economy;
        if !economy.min_balance.is_finite() {
            economy.min_balance = 0.0;
        }
        // Leaves headroom so converting back to cents still fits in i64.
        let max_units = (i64::MAX / 4 / crate::economy::CENTS_PER_UNIT) as f64;
        economy.min_balance = economy.min_balance.clamp(-max_units, max_units);
        if !economy.max_balance.is_finite() {
            economy.max_balance = economy.min_balance;
        }
        economy.max_balance = economy.max_balance.clamp(-max_units, max_units);
        if economy.max_balance < economy.min_balance {
            economy.max_balance = economy.min_balance;
        }
        if !economy.starting_balance.is_finite() {
            economy.starting_balance = economy.min_balance;
        }
        economy.starting_balance = economy
            .starting_balance
            .clamp(economy.min_balance, economy.max_balance);
        economy.decimals = economy.decimals.min(2);
        if economy.currency_symbol.trim().is_empty() {
            economy.currency_symbol = "$".to_string();
        }
        if !economy.currency_format.contains("{amount}") {
            economy.currency_format = "{symbol}{amount}".to_string();
        }
        truncate(&mut economy.currency_symbol, 8);
        truncate(&mut economy.currency_format, 64);
        if !economy.pay_tax_percent.is_finite() {
            economy.pay_tax_percent = 0.0;
        }
        economy.pay_tax_percent = economy.pay_tax_percent.clamp(0.0, 100.0);

        self.homes.max_limit = self.homes.max_limit.clamp(1, 1000);
        self.homes.default_limit = self.homes.default_limit.clamp(1, self.homes.max_limit);

        self.warps.list_per_page = self.warps.list_per_page.clamp(1, 50);
        self.tpa.timeout_seconds = self.tpa.timeout_seconds.clamp(5, MAX_TASK_INTERVAL_SECONDS);
        self.moderation.default_tempban_seconds = self
            .moderation
            .default_tempban_seconds
            .clamp(1, MAX_TASK_INTERVAL_SECONDS);
        self.moderation.warn_expire_days = self.moderation.warn_expire_days.min(3650);
        self.kits.default_cooldown_seconds = self
            .kits
            .default_cooldown_seconds
            .min(MAX_TASK_INTERVAL_SECONDS);
        self.protection.build_permission = self.protection.build_permission.trim().to_string();
        if self.protection.build_permission.is_empty()
            || self
                .protection
                .build_permission
                .chars()
                .any(char::is_whitespace)
        {
            self.protection.build_permission = "pumpkin.unified.build".to_string();
        }
        truncate(&mut self.protection.build_permission, 128);
        self.storage.autosave_seconds = self.storage.autosave_seconds.clamp(30, 3600);
        self.storage.max_ip_history = self.storage.max_ip_history.clamp(1, 50);

        self.holograms.max_lines = self.holograms.max_lines.clamp(1, 64);
        self.holograms.max_holograms = self.holograms.max_holograms.clamp(1, 1000);
        self.holograms.line_width = self.holograms.line_width.clamp(1, 1000);
        self.portals.max_portals = self.portals.max_portals.clamp(1, 1000);
        self.portals.cooldown_seconds = self.portals.cooldown_seconds.min(3600);
        self.audit.max_entries = self.audit.max_entries.clamp(100, 100_000);
        self.interactive.elevator_block = self.interactive.elevator_block.trim().to_string();
        if !crate::model::valid_resource_id(&self.interactive.elevator_block) {
            self.interactive.elevator_block = "minecraft:emerald_block".to_string();
        }
        self.interactive.elevator_max_distance =
            self.interactive.elevator_max_distance.clamp(1, 256);
        self.interactive.command_sign_prefix =
            self.interactive.command_sign_prefix.trim().to_string();
        if self.interactive.command_sign_prefix.is_empty() {
            self.interactive.command_sign_prefix = "[puc]".to_string();
        }
        truncate(&mut self.interactive.command_sign_prefix, 32);
        self.interactive.command_sign_cooldown_seconds =
            self.interactive.command_sign_cooldown_seconds.min(60);

        self.chat.max_length = self.chat.max_length.clamp(16, 4096);
        truncate(&mut self.chat.format, 512);
        self.chat.blocked_words.truncate(1000);
        for word in &mut self.chat.blocked_words {
            truncate(word, 64);
        }
        if !self.chat.local_range.is_finite() || self.chat.local_range < 0.0 {
            self.chat.local_range = 0.0;
        }
        self.chat.blocked_words = self
            .chat
            .blocked_words
            .iter()
            .map(|word| word.trim().to_ascii_lowercase())
            .filter(|word| !word.is_empty())
            .collect();

        self.tab.update_seconds = self.tab.update_seconds.clamp(1, 300);
        truncate(&mut self.tab.header, 1024);
        truncate(&mut self.tab.footer, 1024);
        self.afk.timeout_seconds = self
            .afk
            .timeout_seconds
            .clamp(30, MAX_TASK_INTERVAL_SECONDS);
        if self.afk.kick_after_seconds > 0 {
            self.afk.timeout_seconds = self
                .afk
                .timeout_seconds
                .min(MAX_TASK_INTERVAL_SECONDS.saturating_sub(30));
            self.afk.kick_after_seconds = self.afk.kick_after_seconds.clamp(
                self.afk.timeout_seconds.saturating_add(30),
                MAX_TASK_INTERVAL_SECONDS,
            );
        }

        self.scheduler.announcement_interval_seconds = self
            .scheduler
            .announcement_interval_seconds
            .clamp(10, MAX_TASK_INTERVAL_SECONDS);
        self.scheduler.announcements.truncate(100);
        for announcement in &mut self.scheduler.announcements {
            truncate(announcement, 512);
        }
        self.scheduler.tasks.truncate(100);
        for task in &mut self.scheduler.tasks {
            task.interval_seconds = task.interval_seconds.clamp(10, MAX_TASK_INTERVAL_SECONDS);
            truncate(&mut task.name, 64);
            task.command = task
                .command
                .replace(['\n', '\r'], " ")
                .trim()
                .trim_start_matches('/')
                .to_string();
            truncate(&mut task.command, 256);
        }
        self.scheduler.tasks.retain(|task| !task.command.is_empty());
    }

    /// Returns problems worth logging. The plugin applies [`Config::sanitize`]
    /// first, so errors here describe values that could not be repaired.
    #[must_use]
    pub fn validate(&self) -> Vec<ConfigIssue> {
        let mut issues = Vec::new();
        let mut push = |field: &str, message: &str, severity: Severity| {
            issues.push(ConfigIssue {
                field: field.to_string(),
                message: message.to_string(),
                severity,
            });
        };

        if self.general.prefix.chars().count() > 128 {
            push(
                "general.prefix",
                "prefix is longer than 128 characters",
                Severity::Warning,
            );
        }
        if self.economy.enabled && self.economy.currency_symbol.is_empty() {
            push(
                "economy.currency_symbol",
                "currency symbol is empty",
                Severity::Warning,
            );
        }
        if !self.economy.currency_format.contains("{amount}") {
            push(
                "economy.currency_format",
                "format does not contain {amount}",
                Severity::Error,
            );
        }
        if self.homes.default_limit > self.homes.max_limit {
            push(
                "homes.default_limit",
                "default limit is above max_limit",
                Severity::Error,
            );
        }
        if self.chat.enabled && self.chat.format.chars().count() > 512 {
            push(
                "chat.format",
                "chat format is longer than 512 characters",
                Severity::Warning,
            );
        }
        if self.tab.enabled && self.tab.update_seconds == 0 {
            push("tab.update_seconds", "must be at least 1", Severity::Error);
        }
        for (index, task) in self.scheduler.tasks.iter().enumerate() {
            if task.command.is_empty() {
                push(
                    &format!("scheduler.tasks[{index}].command"),
                    "command is empty",
                    Severity::Warning,
                );
            }
            if task.interval_seconds == 0 {
                push(
                    &format!("scheduler.tasks[{index}].interval_seconds"),
                    "interval must be at least 10 seconds",
                    Severity::Error,
                );
            }
        }
        if self.afk.kick_after_seconds > 0
            && self.afk.kick_after_seconds <= self.afk.timeout_seconds
        {
            push(
                "afk.kick_after_seconds",
                "kick delay must be longer than the AFK timeout",
                Severity::Error,
            );
        }
        issues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_serialisable() {
        let config = Config::default();
        assert!(
            config
                .validate()
                .iter()
                .all(|issue| issue.severity != Severity::Error)
        );
        let toml = config.to_toml().unwrap();
        let parsed = Config::from_toml(&toml).unwrap();
        assert_eq!(parsed, config);
    }

    #[test]
    fn partial_config_uses_defaults() {
        let config = Config::from_toml(
            r#"
            [economy]
            starting_balance = 500.0
            "#,
        )
        .unwrap();
        assert_eq!(config.economy.starting_balance, 500.0);
        assert_eq!(config.economy.currency_symbol, "$");
        assert_eq!(config.homes.default_limit, 3);
    }

    #[test]
    fn sanitize_clamps_repairable_values() {
        let mut config = Config::from_toml(
            r#"
            [homes]
            default_limit = 50
            max_limit = 5

            [economy]
            starting_balance = 999999999999.0
            max_balance = 1000.0
            min_balance = 0.0
            decimals = 9

            [afk]
            timeout_seconds = 10
            kick_after_seconds = 11
            "#,
        )
        .unwrap();
        config.sanitize();
        assert_eq!(config.homes.default_limit, 5);
        assert_eq!(config.homes.max_limit, 5);
        assert_eq!(config.economy.starting_balance, 1000.0);
        assert_eq!(config.economy.decimals, 2);
        assert_eq!(config.afk.timeout_seconds, 30);
        assert_eq!(config.afk.kick_after_seconds, 60);
    }

    #[test]
    fn validate_catches_unusable_sections() {
        let mut config = Config::default();
        config.economy.currency_format = "{symbol}".to_string();
        config.tab.update_seconds = 0;
        let issues = config.validate();
        assert!(
            issues
                .iter()
                .any(|issue| issue.field == "economy.currency_format")
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.field == "tab.update_seconds")
        );
    }

    #[test]
    fn sanitize_bounds_extreme_intervals() {
        let mut config = Config::default();
        config.storage.autosave_seconds = u64::MAX;
        config.afk.timeout_seconds = u64::MAX;
        config.afk.kick_after_seconds = u64::MAX;
        config.scheduler.announcement_interval_seconds = u64::MAX;
        config.scheduler.tasks = (0..101)
            .map(|index| ScheduledTask {
                name: index.to_string(),
                interval_seconds: u64::MAX,
                command: "say test".to_string(),
                run_immediately: false,
            })
            .collect();
        config.sanitize();
        assert_eq!(config.storage.autosave_seconds, 3600);
        assert_eq!(config.afk.timeout_seconds, 7 * 24 * 60 * 60 - 30);
        assert_eq!(config.afk.kick_after_seconds, 7 * 24 * 60 * 60);
        assert_eq!(
            config.scheduler.announcement_interval_seconds,
            7 * 24 * 60 * 60
        );
        assert_eq!(config.scheduler.tasks.len(), 100);
        assert!(
            config
                .scheduler
                .tasks
                .iter()
                .all(|task| task.interval_seconds == 7 * 24 * 60 * 60)
        );
    }

    #[test]
    fn sanitize_repairs_empty_or_zero_values() {
        let mut config = Config::default();
        config.homes.default_limit = 0;
        config.tpa.timeout_seconds = 0;
        config.protection.build_permission = "  ".to_string();
        config.interactive.elevator_block = "not a block".to_string();
        config.interactive.command_sign_prefix = "  ".to_string();
        config.holograms.max_lines = 0;
        config.audit.max_entries = 0;
        config.scheduler.tasks = vec![ScheduledTask {
            name: "empty".to_string(),
            interval_seconds: 30,
            command: " / ".to_string(),
            run_immediately: false,
        }];
        config.sanitize();
        assert_eq!(config.homes.default_limit, 1);
        assert_eq!(config.tpa.timeout_seconds, 5);
        assert_eq!(config.protection.build_permission, "pumpkin.unified.build");
        assert_eq!(config.interactive.elevator_block, "minecraft:emerald_block");
        assert_eq!(config.interactive.command_sign_prefix, "[puc]");
        assert_eq!(config.holograms.max_lines, 1);
        assert_eq!(config.audit.max_entries, 100);
        assert!(config.scheduler.tasks.is_empty());
    }

    #[test]
    fn sanitized_balance_limits_round_trip_through_money() {
        let mut config = Config::default();
        config.economy.min_balance = f64::MIN;
        config.economy.max_balance = f64::MAX;
        config.economy.starting_balance = f64::MAX;
        config.sanitize();
        assert!(crate::economy::Money::from_units(config.economy.min_balance).is_ok());
        assert!(crate::economy::Money::from_units(config.economy.max_balance).is_ok());
        assert!(crate::economy::Money::from_units(config.economy.starting_balance).is_ok());
    }

    #[test]
    fn blocked_words_are_normalised() {
        let mut config = Config::default();
        config.chat.blocked_words = vec!["  BadWord ".into(), "".into()];
        config.sanitize();
        assert_eq!(config.chat.blocked_words, vec!["badword".to_string()]);
    }
}
