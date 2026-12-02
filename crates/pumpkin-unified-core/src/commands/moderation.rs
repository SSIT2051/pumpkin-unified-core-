//! Kick, ban, mute and warning commands.

use std::sync::Arc;

use puc_core::{
    model::Warning,
    time::{format_datetime, format_duration, format_relative, now_unix, parse_duration},
};
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
};

use crate::{
    commands::{command, handler, register_command},
    state::State,
    text,
    util::{
        arg_string, ban_player, fail, find_player, kick_player, player_uuid, require_player,
        resolve_profile, unban_player,
    },
};

/// Registers moderation commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    register_kick(context, state);
    register_ban(context, state);
    register_mute(context, state);
    register_warnings(context, state);
    Ok(())
}

fn require_enabled(state: &State) -> Result<(), CommandError> {
    if state.config().moderation.enabled {
        Ok(())
    } else {
        Err(fail(state, "Moderation commands are disabled."))
    }
}

fn player_arg() -> CommandNode {
    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
}

fn reason_arg() -> CommandNode {
    CommandNode::argument("reason", &ArgumentType::String(StringType::Greedy))
}

fn duration_arg() -> CommandNode {
    CommandNode::argument("duration", &ArgumentType::String(StringType::SingleWord))
}

fn register_kick(context: &Context, state: &Arc<State>) {
    let state_for_reason = Arc::clone(state);
    let command = command(&["kick"], "Kick a player").then(
        player_arg()
            .execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| kick(&state, &sender, &server, &args)
            }))
            .then(reason_arg().execute(handler(move |sender, server, args| {
                kick(&state_for_reason, &sender, &server, &args)
            }))),
    );
    register_command(context, command, "pumpkin.unified.kick");
}

fn register_ban(context: &Context, state: &Arc<State>) {
    let ban_state = Arc::clone(state);
    let temp_state = Arc::clone(state);
    let unban_state = Arc::clone(state);

    let ban = command(&["ban"], "Ban a player").then(
        player_arg()
            .execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| ban(&state, &sender, &server, &args, None)
            }))
            .then(reason_arg().execute(handler(move |sender, server, args| {
                ban(&ban_state, &sender, &server, &args, None)
            }))),
    );
    register_command(context, ban, "pumpkin.unified.ban");

    let tempban = command(&["tempban"], "Temporarily ban a player").then(
        player_arg()
            .execute(handler({
                let state = Arc::clone(&temp_state);
                move |sender, server, args| temporary_ban(&state, &sender, &server, &args)
            }))
            .then(
                duration_arg()
                    .execute(handler({
                        let state = Arc::clone(&temp_state);
                        move |sender, server, args| temporary_ban(&state, &sender, &server, &args)
                    }))
                    .then(reason_arg().execute(handler(move |sender, server, args| {
                        temporary_ban(&temp_state, &sender, &server, &args)
                    }))),
            ),
    );
    register_command(context, tempban, "pumpkin.unified.ban");

    let unban = command(&["unban", "pardon"], "Remove a ban").then(player_arg().execute(handler(
        move |sender, server, args| unban_command(&unban_state, &sender, &server, &args),
    )));
    register_command(context, unban, "pumpkin.unified.unban");
}

fn register_mute(context: &Context, state: &Arc<State>) {
    let mute_state = Arc::clone(state);
    let unmute_state = Arc::clone(state);

    let mute = command(&["mute"], "Mute a player").then(
        player_arg()
            .execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| mute(&state, &sender, &server, &args)
            }))
            .then(
                duration_arg()
                    .execute(handler(move |sender, server, args| {
                        mute(&mute_state, &sender, &server, &args)
                    }))
                    .then(reason_arg().execute(handler({
                        let state = Arc::clone(state);
                        move |sender, server, args| mute(&state, &sender, &server, &args)
                    }))),
            ),
    );
    register_command(context, mute, "pumpkin.unified.mute");

    let unmute = command(&["unmute"], "Unmute a player").then(player_arg().execute(handler(
        move |sender, server, args| unmute_command(&unmute_state, &sender, &server, &args),
    )));
    register_command(context, unmute, "pumpkin.unified.mute");
}

fn register_warnings(context: &Context, state: &Arc<State>) {
    let warn_state = Arc::clone(state);
    let list_state = Arc::clone(state);

    let warn = command(&["warn"], "Warn a player").then(player_arg().then(reason_arg().execute(
        handler(move |sender, server, args| warn(&warn_state, &sender, &server, &args)),
    )));
    register_command(context, warn, "pumpkin.unified.warn");

    let warnings = command(&["warnings"], "View warnings")
        .execute(handler(move |sender, server, args| {
            list_warnings(&list_state, &sender, &server, &args)
        }))
        .then(player_arg().execute(handler({
            let state = Arc::clone(state);
            move |sender, server, args| list_warnings(&state, &sender, &server, &args)
        })));
    register_command(context, warnings, "pumpkin.unified.warnings");
}

fn kick(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    require_enabled(state)?;
    let name =
        arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /kick <player> [reason]"))?;
    let target =
        find_player(server, &name).ok_or_else(|| fail(state, "That player is not online."))?;
    let reason = puc_core::args::truncate(
        &arg_string(args, "reason").unwrap_or_else(|| "Kicked by an operator".to_string()),
        256,
    );
    kick_player(&target, &reason);
    text::send(
        sender,
        state,
        &format!("&aKicked &f{}&a: {reason}", target.get_name()),
    );
    Ok(0)
}

fn ban(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
    duration: Option<u64>,
) -> Result<i32, CommandError> {
    ban_with_reason(state, sender, server, args, duration, None)
}

fn ban_with_reason(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
    duration: Option<u64>,
    reason_override: Option<&str>,
) -> Result<i32, CommandError> {
    require_enabled(state)?;
    let name =
        arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /ban <player> [reason]"))?;
    let profile = resolve_profile(state, &name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    let reason = reason_override
        .map(str::to_string)
        .or_else(|| arg_string(args, "reason"))
        .map(|reason| puc_core::args::truncate(&reason, 256));
    ban_player(server, &profile, reason.as_deref(), duration)
        .map_err(|error| fail(state, &error))?;
    if let Some(target) = find_player(server, &profile.name) {
        kick_player(&target, reason.as_deref().unwrap_or("Banned"));
    }
    text::send(sender, state, &format!("&aBanned &f{}&a.", profile.name));
    if state.config().moderation.broadcast_bans {
        text::broadcast_msg(server, state, &format!("&c{} was banned.", profile.name));
    }
    Ok(0)
}

fn temporary_ban(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let mut reason_override = None;
    let duration = match arg_string(args, "duration") {
        Some(text) => match parse_duration(&text) {
            Ok(0) => return Err(fail(state, "The duration must be at least one second.")),
            Ok(seconds) => seconds,
            Err(_) if text.chars().next().is_some_and(|ch| ch.is_ascii_digit()) => {
                return Err(fail(
                    state,
                    "That duration is not valid. Use forms like 30m, 2h or 7d.",
                ));
            }
            Err(_) => {
                reason_override = Some(match arg_string(args, "reason") {
                    Some(reason) => format!("{text} {reason}"),
                    None => text,
                });
                state.config().moderation.default_tempban_seconds
            }
        },
        None => state.config().moderation.default_tempban_seconds,
    };
    if duration == 0 {
        return Err(fail(state, "The duration must be at least one second."));
    }
    ban_with_reason(
        state,
        sender,
        server,
        args,
        Some(duration),
        reason_override.as_deref(),
    )
}

fn unban_command(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let name = arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /unban <player>"))?;
    let uuid = state
        .profile_by_name(&name)
        .map(|profile| profile.uuid)
        .or_else(|| {
            server
                .get_ban_manager()
                .list_player_bans()
                .into_iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(&name))
                .map(|entry| entry.uuid.to_string())
        })
        .ok_or_else(|| fail(state, &format!("No ban found for '{name}'.")))?;
    if !unban_player(server, &uuid) {
        return Err(fail(state, &format!("No ban found for '{name}'.")));
    }
    text::send(sender, state, &format!("&aUnbanned &f{name}&a."));
    Ok(0)
}

fn mute(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    require_enabled(state)?;
    let name = arg_string(args, "player")
        .ok_or_else(|| fail(state, "Usage: /mute <player> [duration] [reason]"))?;
    let profile = resolve_profile(state, &name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    let now = now_unix();
    let mut reason = arg_string(args, "reason");
    let duration_text = arg_string(args, "duration");
    let duration = match duration_text {
        Some(text) => match parse_duration(&text) {
            Ok(0) => return Err(fail(state, "The duration must be at least one second.")),
            Ok(seconds) => Some(seconds),
            Err(_) if text.chars().next().is_some_and(|ch| ch.is_ascii_digit()) => {
                return Err(fail(
                    state,
                    "That duration is not valid. Use forms like 30m, 2h or 7d.",
                ));
            }
            Err(_) => {
                reason = Some(match reason {
                    Some(reason) => format!("{text} {reason}"),
                    None => text,
                });
                None
            }
        },
        None => None,
    };
    let until = duration.map_or(i64::MAX, |seconds| {
        now.saturating_add(i64::try_from(seconds).unwrap_or(i64::MAX))
    });
    state.mutate_profile(&profile.uuid, |profile| {
        profile.muted_until = Some(until);
    });
    let duration_text = duration.map_or_else(|| "permanently".to_string(), format_duration);
    if let Some(reason) = &mut reason {
        *reason = puc_core::args::truncate(reason, 256);
    }
    text::send(
        sender,
        state,
        &format!("&aMuted &f{}&a {duration_text}.", profile.name),
    );
    if let Some(target) = find_player(server, &profile.name) {
        let suffix = reason.map_or_else(String::new, |reason| format!(" Reason: {reason}"));
        text::send_player_msg(
            &target,
            state,
            &format!("&cYou have been muted {duration_text}.{suffix}"),
        );
    }
    Ok(0)
}

fn unmute_command(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let name = arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /unmute <player>"))?;
    let profile = resolve_profile(state, &name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    state.mutate_profile(&profile.uuid, |profile| {
        profile.muted_until = None;
    });
    text::send(sender, state, &format!("&aUnmuted &f{}&a.", profile.name));
    if let Some(target) = find_player(server, &profile.name) {
        text::send_player_msg(&target, state, "&aYou are no longer muted.");
    }
    Ok(0)
}

fn warn(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    require_enabled(state)?;
    let name =
        arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /warn <player> <reason>"))?;
    let reason =
        arg_string(args, "reason").ok_or_else(|| fail(state, "Usage: /warn <player> <reason>"))?;
    let profile = resolve_profile(state, &name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    let issued_by = puc_core::args::truncate(&sender.get_name(), 64);
    let reason = puc_core::args::truncate(&reason, 256);
    let count = state
        .mutate_profile(&profile.uuid, |profile| {
            profile.warnings.push(Warning {
                reason: reason.clone(),
                issued_by: issued_by.clone(),
                issued_at: now_unix(),
            });
            const MAX_WARNINGS: usize = 100;
            if profile.warnings.len() > MAX_WARNINGS {
                let excess = profile.warnings.len() - MAX_WARNINGS;
                profile.warnings.drain(..excess);
            }
            profile.warnings.len()
        })
        .unwrap_or(0);
    text::send(
        sender,
        state,
        &format!(
            "&aWarned &f{}&a. They now have {count} warning(s).",
            profile.name
        ),
    );
    if let Some(target) = find_player(server, &profile.name) {
        text::send_player_msg(
            &target,
            state,
            &format!("&cYou received a warning: &f{reason}"),
        );
    }
    Ok(0)
}

fn list_warnings(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target_name = arg_string(args, "player");
    let (profile, label) = if let Some(name) = target_name {
        let own_name = sender.as_player().map(|player| player.get_name());
        if !own_name.is_some_and(|own| name.eq_ignore_ascii_case(&own))
            && !sender.has_permission(server, "pumpkin.unified.warnings.others")
        {
            return Err(fail(state, "You cannot view other players' warnings."));
        }
        let profile = resolve_profile(state, &name)
            .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
        (profile, name)
    } else {
        let player = require_player(state, sender)?;
        let uuid = player_uuid(&player);
        let profile = state
            .profile(&uuid)
            .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
        (profile, player.get_name())
    };
    if profile.warnings.is_empty() {
        text::send(sender, state, &format!("&7{label} has no warnings."));
        return Ok(0);
    }
    let now = now_unix();
    text::send(
        sender,
        state,
        &format!("&6Warnings for &f{label} &7({})", profile.warnings.len()),
    );
    for warning in profile.warnings.iter().rev().take(10) {
        text::send(
            sender,
            state,
            &format!(
                "&e{} &7by &f{} &8({}, {})",
                warning.reason,
                warning.issued_by,
                format_datetime(warning.issued_at),
                format_relative(warning.issued_at, now)
            ),
        );
    }
    Ok(0)
}
