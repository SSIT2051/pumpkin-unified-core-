//! `/puc` administration root.

use std::sync::Arc;

use puc_core::time::{format_duration, now_unix};
use pumpkin_plugin_api::{
    Context, Server,
    command::{CommandError, CommandSender, ConsumedArgs},
};

use crate::{
    commands::{command, handler, literal, register_command},
    state::State,
    text,
    util::require_permission,
};

/// Registers `/puc` and its aliases.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let info_state = Arc::clone(state);
    let reload_state = Arc::clone(state);
    let help_state = Arc::clone(state);
    let root_state = Arc::clone(state);

    let command = command(
        &["puc", "pumpkinunified", "unified", "cmi"],
        "Pumpkin Unified Core",
    )
    .execute(handler(move |sender, server, args| {
        info(&root_state, sender, &server, args)
    }))
    .then(
        literal("info").execute(handler(move |sender, server, args| {
            info(&info_state, sender, &server, args)
        })),
    )
    .then(literal("version").execute(handler({
        let state = Arc::clone(state);
        move |sender, _server, _args| {
            text::send(
                &sender,
                &state,
                &format!(
                    "&6Pumpkin Unified Core &fv{} &7(core {})",
                    env!("CARGO_PKG_VERSION"),
                    puc_core::VERSION
                ),
            );
            Ok(0)
        }
    })))
    .then(
        literal("reload").execute(handler(move |sender, server, _args| {
            reload(&reload_state, &sender, &server)
        })),
    )
    .then(
        literal("help").execute(handler(move |sender, _server, _args| {
            help(&help_state, &sender)
        })),
    );

    register_command(context, command, "pumpkin.unified.info");
    Ok(())
}

fn info(
    state: &State,
    sender: CommandSender,
    server: &Server,
    _args: ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    let (groups, users) = {
        let perms = crate::state::read(&state.perms);
        (perms.groups.len(), perms.users.len())
    };
    let warps = crate::state::read(&state.warps).len();
    let kits = state.kits_snapshot().len();
    let holograms = state.holograms_snapshot().len();
    let portals = state.portals_snapshot().len();
    let audit = state.audit_snapshot().entries.len();
    let profiles = crate::state::read(&state.profiles).len();
    let uptime = now_unix().saturating_sub(state.started_at).max(0);
    let mut lines = vec![
        format!("&6Pumpkin Unified Core &fv{}", env!("CARGO_PKG_VERSION")),
        format!(
            "&7Online: &f{} &7| Profiles: &f{} &7| Warps: &f{} &7| Kits: &f{}",
            server.get_player_count(),
            profiles,
            warps,
            kits
        ),
        format!("&7Holograms: &f{holograms} &7| Portals: &f{portals} &7| Audit: &f{audit}"),
        format!(
            "&7TPS: &f{:.2} &7| MSPT: &f{:.2} &7| Uptime: &f{}",
            server.get_tps(),
            server.get_mspt(),
            format_duration(uptime as u64)
        ),
        format!("&7Groups: &f{groups} &7| Users: &f{users}"),
        format!(
            "&7Storage autosave: &f{}s &7| Chat: &f{} &7| Tab: &f{}",
            config.storage.autosave_seconds,
            if config.chat.enabled { "on" } else { "off" },
            if config.tab.enabled { "on" } else { "off" }
        ),
    ];
    if sender.has_permission(server, "pumpkin.unified.admin") {
        lines.push(format!("&7Data: &f{}", state.data_dir.display()));
    }
    lines.push("&7Use &f/puc help &7for the command list.".to_string());
    for line in lines {
        text::send(&sender, state, &line);
    }
    Ok(0)
}

fn reload(
    state: &Arc<State>,
    sender: &CommandSender,
    server: &Server,
) -> Result<i32, CommandError> {
    require_permission(state, sender, server, "pumpkin.unified.admin")?;
    let mut problems = Vec::new();
    if let Err(error) = state.reload_config() {
        problems.push(format!("config: {error}"));
    }
    if let Err(error) = state.reload_permissions() {
        problems.push(format!("permissions: {error}"));
    }
    if let Err(error) = state.reload_warps() {
        problems.push(format!("warps: {error}"));
    }
    if let Err(error) = state.reload_kits() {
        problems.push(format!("kits: {error}"));
    }
    if let Err(error) = state.reload_spawn() {
        problems.push(format!("spawn: {error}"));
    }
    if let Err(error) = state.reload_holograms() {
        problems.push(format!("holograms: {error}"));
    }
    if let Err(error) = state.reload_portals() {
        problems.push(format!("portals: {error}"));
    }
    if let Err(error) = state.reload_audit() {
        problems.push(format!("audit: {error}"));
    }
    state.register_content_permissions();
    crate::holograms::remove_all(state, server);
    crate::holograms::restore_all(state, server);
    crate::tab::update_all(state, server);
    crate::tasks::reload(state);
    if problems.is_empty() {
        text::send(sender, state, "&aConfiguration and data reloaded.");
        tracing::info!("configuration reloaded");
    } else {
        text::send_error(
            sender,
            state,
            &format!("&cReload finished with problems: {}", problems.join("; ")),
        );
    }
    Ok(0)
}

fn help(state: &State, sender: &CommandSender) -> Result<i32, CommandError> {
    let lines = [
        "&6Pumpkin Unified Core commands",
        "&eTeleport &7/spawn /setspawn /home /sethome /delhome /homes /warp /setwarp /delwarp /warps /tpa /tpahere /tpaccept /tpdeny /tptoggle /back /tp /tphere /tppos /near /kill",
        "&eEconomy &7/balance /pay /baltop /eco give|take|set",
        "&eKits &7/kit /kits /createkit /delkit",
        "&ePlayer &7/gamemode /gmc /gms /gma /gmsp /fly /god /heal /feed /speed /vanish",
        "&eModeration &7/kick /ban /tempban /unban /mute /unmute /warn /warnings",
        "&eChat &7/msg /reply /broadcast /list /whois /ping /seen /playtime /afk /motd /rules",
        "&ePermissions &7/perm group|user ...",
        "&eWorld tools &7/hologram create|addline|setline|removeline|delete|list|movehere",
        "&eWorld tools &7/portal create|link|permission|delete|list",
        "&eStaff &7/audit [page]",
        "&7Aliases include EssentialsX and CMI names where they do not clash.",
    ];
    for line in lines {
        text::send(sender, state, line);
    }
    Ok(0)
}
