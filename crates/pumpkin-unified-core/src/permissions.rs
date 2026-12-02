//! Permission nodes, registration and the host permission-check hook.
//!
//! Pumpkin asks the plugin about every player permission check through a
//! blocking event. This module answers checks for nodes owned by the plugin
//! from the group data in `permissions.json`, and falls back to the registered
//! default when no group has an opinion.

use std::{collections::BTreeSet, sync::Arc};

use puc_core::config::Config;
use pumpkin_plugin_api::{
    Context,
    events::{EventData, EventHandler, PlayerPermissionCheckEvent},
    permission::{Permission, PermissionDefault, PermissionLevel},
    player::Player,
};

use crate::state::{State, read};

/// Name shown in plugin metadata and used by the host as a command permission prefix.
pub const PLUGIN_DISPLAY_NAME: &str = "Pumpkin Unified Core";
pub(crate) const COMMAND_PERMISSION_PREFIX: &str = "Pumpkin Unified Core:";

/// One permission node owned by the plugin.
pub struct PermissionSpec {
    /// Canonical node.
    pub node: &'static str,
    /// Description shown by permission tooling.
    pub description: &'static str,
    /// Default when no group or user entry exists.
    pub default: PermissionDefault,
    /// Compatibility aliases (EssentialsX, CMI).
    pub aliases: &'static [&'static str],
}

const OP2: PermissionDefault = PermissionDefault::Op(PermissionLevel::Two);
const OP3: PermissionDefault = PermissionDefault::Op(PermissionLevel::Three);
const OP4: PermissionDefault = PermissionDefault::Op(PermissionLevel::Four);
const ALLOW: PermissionDefault = PermissionDefault::Allow;

/// Every permission node the plugin registers.
pub const SPECS: &[PermissionSpec] = &[
    PermissionSpec {
        node: "pumpkin.unified.spawn",
        description: "Use /spawn",
        default: ALLOW,
        aliases: &["essentials.spawn", "cmi.command.spawn"],
    },
    PermissionSpec {
        node: "pumpkin.unified.spawn.set",
        description: "Set the server spawn",
        default: OP2,
        aliases: &["essentials.setspawn", "cmi.command.setspawn"],
    },
    PermissionSpec {
        node: "pumpkin.unified.info",
        description: "Show plugin information",
        default: ALLOW,
        aliases: &["essentials.help", "cmi.command.cmi"],
    },
    PermissionSpec {
        node: "pumpkin.unified.home",
        description: "Use /home",
        default: ALLOW,
        aliases: &["essentials.home", "cmi.command.home"],
    },
    PermissionSpec {
        node: "pumpkin.unified.home.set",
        description: "Create homes",
        default: ALLOW,
        aliases: &["essentials.sethome", "cmi.command.sethome"],
    },
    PermissionSpec {
        node: "pumpkin.unified.home.delete",
        description: "Delete homes",
        default: ALLOW,
        aliases: &["essentials.delhome", "cmi.command.delhome"],
    },
    PermissionSpec {
        node: "pumpkin.unified.home.list",
        description: "List homes",
        default: ALLOW,
        aliases: &["essentials.homes", "cmi.command.homes"],
    },
    PermissionSpec {
        node: "pumpkin.unified.home.others",
        description: "View other players' homes",
        default: OP3,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.warp",
        description: "Use /warp",
        default: ALLOW,
        aliases: &["essentials.warp", "cmi.command.warp"],
    },
    PermissionSpec {
        node: "pumpkin.unified.warp.set",
        description: "Create warps",
        default: OP2,
        aliases: &["essentials.setwarp", "cmi.command.setwarp"],
    },
    PermissionSpec {
        node: "pumpkin.unified.warp.delete",
        description: "Delete warps",
        default: OP2,
        aliases: &["essentials.delwarp", "cmi.command.delwarp"],
    },
    PermissionSpec {
        node: "pumpkin.unified.warp.list",
        description: "List warps",
        default: ALLOW,
        aliases: &["essentials.warps", "cmi.command.warps"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tpa",
        description: "Send teleport requests",
        default: ALLOW,
        aliases: &["essentials.tpa", "cmi.command.tpa"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tpahere",
        description: "Ask players to teleport to you",
        default: ALLOW,
        aliases: &["essentials.tpahere", "cmi.command.tpahere"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tpaccept",
        description: "Accept teleport requests",
        default: ALLOW,
        aliases: &["essentials.tpaccept", "cmi.command.tpaccept"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tpdeny",
        description: "Deny teleport requests",
        default: ALLOW,
        aliases: &["essentials.tpdeny", "cmi.command.tpdeny"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tptoggle",
        description: "Toggle incoming teleport requests",
        default: ALLOW,
        aliases: &["essentials.tptoggle", "cmi.command.tptoggle"],
    },
    PermissionSpec {
        node: "pumpkin.unified.back",
        description: "Return to the previous location",
        default: ALLOW,
        aliases: &["essentials.back", "cmi.command.back"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tp",
        description: "Teleport yourself or another player",
        default: OP2,
        aliases: &["essentials.tp", "cmi.command.tp"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tp.others",
        description: "Teleport a player other than yourself",
        default: OP3,
        aliases: &["essentials.tp.others"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tphere",
        description: "Teleport a player to you",
        default: OP2,
        aliases: &["essentials.tphere", "cmi.command.tphere"],
    },
    PermissionSpec {
        node: "pumpkin.unified.tppos",
        description: "Teleport to coordinates",
        default: OP2,
        aliases: &["essentials.tppos", "cmi.command.tppos"],
    },
    PermissionSpec {
        node: "pumpkin.unified.near",
        description: "List nearby players",
        default: ALLOW,
        aliases: &["essentials.near", "cmi.command.near"],
    },
    PermissionSpec {
        node: "pumpkin.unified.kill",
        description: "Kill yourself",
        default: OP2,
        aliases: &["essentials.kill", "cmi.command.kill"],
    },
    PermissionSpec {
        node: "pumpkin.unified.kill.others",
        description: "Kill another player",
        default: OP3,
        aliases: &["essentials.kill.others"],
    },
    PermissionSpec {
        node: "pumpkin.unified.economy.balance",
        description: "Check balances",
        default: ALLOW,
        aliases: &["essentials.balance", "cmi.command.balance"],
    },
    PermissionSpec {
        node: "pumpkin.unified.economy.pay",
        description: "Pay other players",
        default: ALLOW,
        aliases: &["essentials.pay", "cmi.command.pay"],
    },
    PermissionSpec {
        node: "pumpkin.unified.economy.baltop",
        description: "View the balance leaderboard",
        default: ALLOW,
        aliases: &["essentials.baltop", "cmi.command.baltop"],
    },
    PermissionSpec {
        node: "pumpkin.unified.economy.admin",
        description: "Give, take and set balances",
        default: OP3,
        aliases: &["essentials.eco", "cmi.command.eco"],
    },
    PermissionSpec {
        node: "pumpkin.unified.kit",
        description: "Claim kits",
        default: ALLOW,
        aliases: &["essentials.kit", "cmi.command.kit"],
    },
    PermissionSpec {
        node: "pumpkin.unified.kit.admin",
        description: "Create and delete kits",
        default: OP2,
        aliases: &["essentials.createkit", "cmi.command.createkit"],
    },
    PermissionSpec {
        node: "pumpkin.unified.gamemode",
        description: "Change your own game mode",
        default: OP2,
        aliases: &["essentials.gamemode", "cmi.command.gamemode"],
    },
    PermissionSpec {
        node: "pumpkin.unified.gamemode.others",
        description: "Change another player's game mode",
        default: OP3,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.fly",
        description: "Toggle flight",
        default: OP2,
        aliases: &["essentials.fly", "cmi.command.fly"],
    },
    PermissionSpec {
        node: "pumpkin.unified.fly.others",
        description: "Toggle flight for other players",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.god",
        description: "Toggle damage immunity",
        default: OP3,
        aliases: &["essentials.god", "cmi.command.god"],
    },
    PermissionSpec {
        node: "pumpkin.unified.god.others",
        description: "Toggle damage immunity for other players",
        default: OP3,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.heal",
        description: "Heal players",
        default: OP2,
        aliases: &["essentials.heal", "cmi.command.heal"],
    },
    PermissionSpec {
        node: "pumpkin.unified.heal.others",
        description: "Heal other players",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.feed",
        description: "Feed players",
        default: OP2,
        aliases: &["essentials.feed", "cmi.command.feed"],
    },
    PermissionSpec {
        node: "pumpkin.unified.feed.others",
        description: "Feed other players",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.speed",
        description: "Change walk and fly speed",
        default: OP2,
        aliases: &["essentials.speed", "cmi.command.speed"],
    },
    PermissionSpec {
        node: "pumpkin.unified.speed.others",
        description: "Change another player's speed",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.vanish",
        description: "Hide from other players",
        default: OP2,
        aliases: &["essentials.vanish", "cmi.command.vanish"],
    },
    PermissionSpec {
        node: "pumpkin.unified.vanish.see",
        description: "See vanished players in the world",
        default: OP2,
        aliases: &["essentials.vanish.see"],
    },
    PermissionSpec {
        node: "pumpkin.unified.kick",
        description: "Kick players",
        default: OP3,
        aliases: &["essentials.kick", "cmi.command.kick"],
    },
    PermissionSpec {
        node: "pumpkin.unified.ban",
        description: "Ban players",
        default: OP3,
        aliases: &["essentials.ban", "cmi.command.ban"],
    },
    PermissionSpec {
        node: "pumpkin.unified.unban",
        description: "Remove bans",
        default: OP3,
        aliases: &["essentials.unban", "cmi.command.unban"],
    },
    PermissionSpec {
        node: "pumpkin.unified.mute",
        description: "Mute and unmute players",
        default: OP2,
        aliases: &["essentials.mute", "cmi.command.mute"],
    },
    PermissionSpec {
        node: "pumpkin.unified.warn",
        description: "Warn players",
        default: OP2,
        aliases: &["essentials.warn", "cmi.command.warn"],
    },
    PermissionSpec {
        node: "pumpkin.unified.warnings",
        description: "View your own warnings",
        default: ALLOW,
        aliases: &["essentials.warnings", "cmi.command.warnings"],
    },
    PermissionSpec {
        node: "pumpkin.unified.warnings.others",
        description: "View another player's warnings",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.msg",
        description: "Send private messages",
        default: ALLOW,
        aliases: &["essentials.msg", "cmi.command.msg"],
    },
    PermissionSpec {
        node: "pumpkin.unified.broadcast",
        description: "Broadcast messages",
        default: OP2,
        aliases: &["essentials.broadcast", "cmi.command.broadcast"],
    },
    PermissionSpec {
        node: "pumpkin.unified.list",
        description: "List online players",
        default: ALLOW,
        aliases: &["essentials.list", "cmi.command.list"],
    },
    PermissionSpec {
        node: "pumpkin.unified.whois",
        description: "Inspect player details",
        default: OP2,
        aliases: &["essentials.whois", "cmi.command.whois"],
    },
    PermissionSpec {
        node: "pumpkin.unified.whois.ip",
        description: "See IP addresses in /whois",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.ping",
        description: "Check your ping",
        default: ALLOW,
        aliases: &["essentials.ping", "cmi.command.ping"],
    },
    PermissionSpec {
        node: "pumpkin.unified.seen",
        description: "Check when a player was last online",
        default: ALLOW,
        aliases: &["essentials.seen", "cmi.command.seen"],
    },
    PermissionSpec {
        node: "pumpkin.unified.playtime",
        description: "Check playtime",
        default: ALLOW,
        aliases: &["essentials.playtime", "cmi.command.playtime"],
    },
    PermissionSpec {
        node: "pumpkin.unified.afk",
        description: "Toggle AFK",
        default: ALLOW,
        aliases: &["essentials.afk", "cmi.command.afk"],
    },
    PermissionSpec {
        node: "pumpkin.unified.motd",
        description: "Show the server MOTD",
        default: ALLOW,
        aliases: &["essentials.motd", "cmi.command.motd"],
    },
    PermissionSpec {
        node: "pumpkin.unified.rules",
        description: "Show the server rules",
        default: ALLOW,
        aliases: &["essentials.rules", "cmi.command.rules"],
    },
    PermissionSpec {
        node: "pumpkin.unified.admin",
        description: "Reload the plugin and manage groups",
        default: OP4,
        aliases: &["essentials.reload", "cmi.command.reload"],
    },
    PermissionSpec {
        node: "pumpkin.unified.hologram.admin",
        description: "Create and edit holograms",
        default: OP2,
        aliases: &["cmi.command.hologram"],
    },
    PermissionSpec {
        node: "pumpkin.unified.portal.admin",
        description: "Create and edit portals",
        default: OP2,
        aliases: &["cmi.command.portal"],
    },
    PermissionSpec {
        node: "pumpkin.unified.portal.use",
        description: "Use block portals",
        default: ALLOW,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.audit",
        description: "Read the audit log",
        default: OP3,
        aliases: &["cmi.command.audit"],
    },
    PermissionSpec {
        node: "pumpkin.unified.elevator",
        description: "Use elevator blocks",
        default: ALLOW,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.sign.use",
        description: "Use command signs",
        default: ALLOW,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.build",
        description: "Build when protection is enabled",
        default: ALLOW,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.chat.color",
        description: "Use colour codes in chat",
        default: OP2,
        aliases: &[],
    },
    PermissionSpec {
        node: "pumpkin.unified.chat.bypass",
        description: "Bypass chat filtering",
        default: OP2,
        aliases: &[],
    },
];

/// Registers every permission node, plus compatibility aliases when enabled.
pub fn register_all(context: &Context, config: &Config, state: &State) -> Result<(), String> {
    for spec in SPECS {
        let host_permission = Permission {
            node: format!("{COMMAND_PERMISSION_PREFIX}{}", spec.node),
            description: spec.description.to_string(),
            default: spec.default,
            children: Vec::new(),
        };
        if let Err(error) = context.register_permission(&host_permission) {
            tracing::warn!(
                "could not register permission {}: {error}",
                host_permission.node
            );
        }
        if config.permissions.essentials_aliases {
            for alias in spec.aliases {
                let permission = Permission {
                    node: format!("{COMMAND_PERMISSION_PREFIX}{alias}"),
                    description: spec.description.to_string(),
                    default: spec.default,
                    children: Vec::new(),
                };
                if let Err(error) = context.register_permission(&permission) {
                    tracing::warn!("could not register permission alias {alias}: {error}");
                }
            }
        }
    }

    for limit in 1..=config.homes.max_limit {
        let node = format!("pumpkin.unified.homes.{limit}");
        register_dynamic(context, node.clone(), format!("Allow up to {limit} homes"));
        state.mark_content_permission(&node);
    }

    let mut content_nodes = BTreeSet::new();
    for kit in state.kits_snapshot().values() {
        if let Some(permission) = &kit.permission {
            content_nodes.insert(permission.clone());
        }
    }
    for (name, warp) in state.warps_snapshot() {
        content_nodes.insert(
            warp.permission
                .unwrap_or_else(|| format!("pumpkin.unified.warp.{name}")),
        );
    }
    for node in content_nodes {
        register_dynamic(context, node.clone(), "Use this kit or warp".to_string());
        state.mark_content_permission(&node);
    }
    Ok(())
}

fn register_dynamic(context: &Context, node: String, description: String) {
    let permission = Permission {
        node: format!("{COMMAND_PERMISSION_PREFIX}{node}"),
        description,
        default: PermissionDefault::Deny,
        children: Vec::new(),
    };
    if let Err(error) = context.register_permission(&permission) {
        tracing::warn!("could not register {}: {error}", permission.node);
    }
}

/// Removes the host command permission prefix from a node.
#[must_use]
pub fn canonical_node(node: &str) -> &str {
    const PREFIXES: &[&str] = &[
        COMMAND_PERMISSION_PREFIX,
        "pumpkin-unified-core:",
        "pumpkin_unified_core:",
    ];
    for prefix in PREFIXES {
        if let Some(rest) = node.strip_prefix(prefix) {
            return rest;
        }
    }
    node
}

/// Finds the spec for a canonical node or one of its aliases.
#[must_use]
pub fn find_spec(node: &str) -> Option<&'static PermissionSpec> {
    SPECS
        .iter()
        .find(|spec| spec.node == node || spec.aliases.contains(&node))
}

/// Handles the host's blocking permission-check event.
pub struct PermissionHandler {
    /// Shared plugin state.
    pub state: Arc<State>,
}

impl EventHandler<PlayerPermissionCheckEvent> for PermissionHandler {
    fn handle(
        &self,
        _server: pumpkin_plugin_api::Server,
        mut event: EventData<PlayerPermissionCheckEvent>,
    ) -> EventData<PlayerPermissionCheckEvent> {
        let config = self.state.config();
        if !config.permissions.enabled {
            return event;
        }
        let uuid = event.player.get_id().to_string();
        let node = canonical_node(&event.permission).to_string();
        let spec = find_spec(&node);
        let alias = spec.is_some_and(|spec| spec.node != node);
        if alias && !config.permissions.essentials_aliases {
            return event;
        }
        let owned = node.starts_with("pumpkin.unified.")
            || node.starts_with("essentials.")
            || node.starts_with("cmi.command.")
            || node == config.protection.build_permission
            || self.state.is_content_permission(&node);
        if spec.is_none() && !owned && !config.permissions.apply_to_vanilla_commands {
            return event;
        }

        let explicit = {
            let perms = read(&self.state.perms);
            let mut nodes = Vec::new();
            if let Some(spec) = spec {
                // A canonical deny must not be bypassed by a permissive alias.
                nodes.push(spec.node);
                if node != spec.node {
                    nodes.push(node.as_str());
                }
                if config.permissions.essentials_aliases {
                    nodes.extend(spec.aliases.iter().copied());
                }
            } else {
                nodes.push(node.as_str());
            }
            nodes.iter().find_map(|node| perms.resolve(&uuid, node))
        };

        if let Some(value) = explicit {
            event.permission_result = value;
            return event;
        }
        if let Some(spec) = spec {
            event.permission_result = default_decision(spec.default, &event.player);
        }
        event
    }
}

fn default_decision(default: PermissionDefault, player: &Player) -> bool {
    match default {
        PermissionDefault::Allow => true,
        PermissionDefault::Deny => false,
        PermissionDefault::Op(required) => {
            level_value(player.get_permission_level()) >= level_value(required)
        }
    }
}

const fn level_value(level: PermissionLevel) -> u8 {
    match level {
        PermissionLevel::Zero => 0,
        PermissionLevel::One => 1,
        PermissionLevel::Two => 2,
        PermissionLevel::Three => 3,
        PermissionLevel::Four => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::canonical_node;

    #[test]
    fn strips_the_host_command_prefix() {
        assert_eq!(
            canonical_node("Pumpkin Unified Core:pumpkin.unified.spawn"),
            "pumpkin.unified.spawn"
        );
        assert_eq!(
            canonical_node("pumpkin.unified.spawn"),
            "pumpkin.unified.spawn"
        );
        assert_eq!(canonical_node("essentials.spawn"), "essentials.spawn");
        assert_eq!(
            canonical_node("some_plugin_name:pumpkin.unified.spawn"),
            "some_plugin_name:pumpkin.unified.spawn"
        );
        assert_eq!(
            canonical_node("pumpkin-unified-core:pumpkin.unified.spawn"),
            "pumpkin.unified.spawn"
        );
        assert_eq!(
            canonical_node("OtherPlugin:essentials.spawn"),
            "OtherPlugin:essentials.spawn"
        );
    }
}
