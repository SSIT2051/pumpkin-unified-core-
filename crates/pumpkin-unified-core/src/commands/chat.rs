//! Chat, messaging, player information and quality-of-life commands.

use std::sync::Arc;

use puc_core::time::{format_duration, format_relative, now_unix};
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
};

use crate::{
    commands::{command, handler, register_command},
    state::{State, read, write},
    text::{self, escape_codes, parse},
    util::{
        arg_string, fail, find_player, format_money, player_uuid, require_player, resolve_profile,
    },
};

/// Registers chat and player information commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    register_messages(context, state);
    register_chat(context, state);
    Ok(())
}

fn player_arg() -> CommandNode {
    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
}

fn message_arg() -> CommandNode {
    CommandNode::argument("message", &ArgumentType::String(StringType::Greedy))
}

fn register_messages(context: &Context, state: &Arc<State>) {
    let msg_state = Arc::clone(state);
    let reply_state = Arc::clone(state);
    let broadcast_state = Arc::clone(state);

    let msg = command(&["msg", "tell", "whisper", "w"], "Send a private message").then(
        player_arg().then(message_arg().execute(handler(move |sender, server, args| {
            message(&msg_state, &sender, &server, &args)
        }))),
    );
    register_command(context, msg, "pumpkin.unified.msg");

    let reply =
        command(&["reply", "r"], "Reply to the last private message").then(message_arg().execute(
            handler(move |sender, server, args| reply_to(&reply_state, &sender, &server, &args)),
        ));
    register_command(context, reply, "pumpkin.unified.msg");

    let broadcast =
        command(&["broadcast", "bc"], "Broadcast a message").then(message_arg().execute(handler(
            move |sender, server, args| broadcast(&broadcast_state, &sender, &server, &args),
        )));
    register_command(context, broadcast, "pumpkin.unified.broadcast");
}

fn register_chat(context: &Context, state: &Arc<State>) {
    register_simple(
        context,
        state,
        &["list", "who"],
        "List online players",
        "pumpkin.unified.list",
        false,
        list,
    );
    register_simple(
        context,
        state,
        &["whois"],
        "Inspect a player",
        "pumpkin.unified.whois",
        true,
        whois,
    );
    register_simple(
        context,
        state,
        &["seen"],
        "Show when a player was last online",
        "pumpkin.unified.seen",
        true,
        seen,
    );
    register_simple(
        context,
        state,
        &["ping"],
        "Show latency",
        "pumpkin.unified.ping",
        true,
        ping,
    );
    register_simple(
        context,
        state,
        &["playtime"],
        "Show playtime",
        "pumpkin.unified.playtime",
        true,
        playtime,
    );
    register_simple(
        context,
        state,
        &["afk"],
        "Toggle AFK",
        "pumpkin.unified.afk",
        false,
        afk,
    );
    register_simple(
        context,
        state,
        &["motd"],
        "Show the MOTD",
        "pumpkin.unified.motd",
        false,
        motd,
    );
    register_simple(
        context,
        state,
        &["rules"],
        "Show the server rules",
        "pumpkin.unified.rules",
        false,
        rules,
    );
}

fn register_simple(
    context: &Context,
    state: &Arc<State>,
    names: &[&str],
    description: &str,
    permission: &str,
    with_player: bool,
    apply: fn(&State, &CommandSender, &Server, &ConsumedArgs) -> Result<i32, CommandError>,
) {
    let state_self = Arc::clone(state);
    let command = command(names, description).execute(handler(move |sender, server, args| {
        apply(&state_self, &sender, &server, &args)
    }));
    let command = if with_player {
        let state_other = Arc::clone(state);
        command.then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord)).execute(
                handler(move |sender, server, args| apply(&state_other, &sender, &server, &args)),
            ),
        )
    } else {
        command
    };
    register_command(context, command, permission);
}

fn chat_key(sender: &CommandSender) -> String {
    sender.as_player().map_or_else(
        || format!("console:{}", sender.get_name()),
        |player| player_uuid(&player),
    )
}

fn can_use_colour(sender: &CommandSender) -> bool {
    sender
        .as_player()
        .is_none_or(|player| player.has_permission("pumpkin.unified.chat.color"))
}

fn ensure_message_length(state: &State, message: &str) -> Result<(), CommandError> {
    let limit = state.config().chat.max_length;
    if message.chars().count() > limit {
        return Err(fail(
            state,
            &format!("That message is longer than {limit} characters."),
        ));
    }
    Ok(())
}

fn ensure_not_muted(state: &State, sender: &CommandSender) -> Result<(), CommandError> {
    if let Some(player) = sender.as_player()
        && state
            .profile(&player_uuid(&player))
            .is_some_and(|profile| profile.is_muted(now_unix()))
    {
        return Err(fail(state, "You are muted and cannot send messages."));
    }
    Ok(())
}

fn message(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target_name =
        arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /msg <player> <message>"))?;
    let message =
        arg_string(args, "message").ok_or_else(|| fail(state, "Usage: /msg <player> <message>"))?;
    ensure_message_length(state, &message)?;
    ensure_not_muted(state, sender)?;
    let target = find_player(server, &target_name)
        .ok_or_else(|| fail(state, "That player is not online."))?;
    if sender
        .as_player()
        .is_some_and(|player| player_uuid(&player) == player_uuid(&target))
    {
        return Err(fail(state, "You cannot message yourself."));
    }
    let sender_name = sender.get_name();
    let target_key = player_uuid(&target);
    let body = if can_use_colour(sender) {
        message
    } else {
        escape_codes(&message)
    };
    text::send_player(
        &target,
        parse(&format!("&7[&f{sender_name} &7-> &fyou&7] &f{body}")),
    );
    if let Some(player) = sender.as_player() {
        text::send_player(
            &player,
            parse(&format!(
                "&7[&fyou &7-> &f{}&7] &f{body}",
                target.get_name()
            )),
        );
    } else {
        text::send(
            sender,
            state,
            &format!("&7[&fyou &7-> &f{}&7] &f{body}", target.get_name()),
        );
    }
    let mut chat = state
        .chat
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    chat.reply.insert(target_key, sender_name);
    chat.reply.insert(chat_key(sender), target.get_name());
    Ok(0)
}

fn reply_to(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let message =
        arg_string(args, "message").ok_or_else(|| fail(state, "Usage: /reply <message>"))?;
    ensure_message_length(state, &message)?;
    ensure_not_muted(state, sender)?;
    let key = chat_key(sender);
    let target_name = {
        let chat = state
            .chat
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        chat.reply.get(&key).cloned()
    }
    .ok_or_else(|| fail(state, "You have nobody to reply to."))?;
    let target = find_player(server, &target_name)
        .ok_or_else(|| fail(state, "That player is not online."))?;
    let sender_name = sender.get_name();
    let body = if can_use_colour(sender) {
        message
    } else {
        escape_codes(&message)
    };
    text::send_player(
        &target,
        parse(&format!("&7[&f{sender_name} &7-> &fyou&7] &f{body}")),
    );
    if let Some(player) = sender.as_player() {
        text::send_player(
            &player,
            parse(&format!(
                "&7[&fyou &7-> &f{}&7] &f{body}",
                target.get_name()
            )),
        );
    }
    let mut chat = state
        .chat
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    chat.reply.insert(player_uuid(&target), sender_name);
    chat.reply.insert(key, target.get_name());
    Ok(0)
}

fn broadcast(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let message =
        arg_string(args, "message").ok_or_else(|| fail(state, "Usage: /broadcast <message>"))?;
    ensure_message_length(state, &message)?;
    let message = if can_use_colour(sender) {
        message
    } else {
        escape_codes(&message)
    };
    text::broadcast_msg(server, state, &message);
    Ok(0)
}

fn list(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    _args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let vanished = read(&state.runtime).vanished.clone();
    let can_see = sender.has_permission(server, "pumpkin.unified.vanish.see");
    let players: Vec<_> = server
        .get_all_players()
        .into_iter()
        .filter(|player| can_see || !vanished.contains(&player_uuid(player)))
        .collect();
    let names: Vec<String> = players
        .iter()
        .map(|player| {
            if state.is_afk(&player_uuid(player)) {
                format!("{} &7(AFK)", player.get_name())
            } else {
                player.get_name()
            }
        })
        .collect();
    text::send(
        sender,
        state,
        &format!(
            "&6Online &7({}/{})&f: {}",
            players.len(),
            server.get_max_players(),
            names.join("&7, &f")
        ),
    );
    Ok(0)
}

fn whois(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let name = arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /whois <player>"))?;
    let profile = resolve_profile(state, &name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    let online = find_player(server, &profile.name);
    let now = now_unix();
    let group = state.primary_group(&profile.uuid);
    let ip = online
        .as_ref()
        .map(|player| player.get_ip())
        .or_else(|| profile.ip_history.last().map(|record| record.ip.clone()))
        .unwrap_or_else(|| "unknown".to_string());
    text::send(sender, state, &format!("&6Player &f{}", profile.name));
    text::send(sender, state, &format!("&7UUID: &f{}", profile.uuid));
    text::send(
        sender,
        state,
        &format!(
            "&7Group: &f{group} &7| Balance: &a{}",
            format_money(state, profile.balance_cents)
        ),
    );
    text::send(
        sender,
        state,
        &format!(
            "&7First join: &f{} &7| Last seen: &f{}",
            puc_core::time::format_datetime(profile.first_join),
            format_relative(profile.last_seen, now)
        ),
    );
    text::send(
        sender,
        state,
        &format!(
            "&7Playtime: &f{} &7| Homes: &f{} &7| Warnings: &f{}",
            format_duration(profile.playtime_seconds),
            profile.homes.len(),
            profile.warnings.len()
        ),
    );
    if sender.has_permission(server, "pumpkin.unified.whois.ip") {
        text::send(sender, state, &format!("&7IP: &f{ip}"));
    }
    if let Some(player) = online {
        text::send(
            sender,
            state,
            &format!(
                "&7Online in &f{} &7at &f{:.1}, {:.1}, {:.1} &7(ping {} ms)",
                player.get_world().get_id(),
                player.get_position().0,
                player.get_position().1,
                player.get_position().2,
                player.get_ping()
            ),
        );
    }
    Ok(0)
}

fn seen(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let name = arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /seen <player>"))?;
    let profile = resolve_profile(state, &name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    if find_player(server, &profile.name).is_some() {
        text::send(sender, state, &format!("&e{} &7is online.", profile.name));
    } else {
        text::send(
            sender,
            state,
            &format!(
                "&e{} &7was last seen {}.",
                profile.name,
                format_relative(profile.last_seen, now_unix())
            ),
        );
    }
    Ok(0)
}

fn ping(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target = if let Some(name) = arg_string(args, "player") {
        find_player(server, &name).ok_or_else(|| fail(state, "That player is not online."))?
    } else {
        require_player(state, sender)?
    };
    text::send(
        sender,
        state,
        &format!("&7{}'s ping: &a{} ms", target.get_name(), target.get_ping()),
    );
    Ok(0)
}

fn playtime(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target_name = arg_string(args, "player");
    let (profile, label, online) = if let Some(name) = target_name {
        let profile = resolve_profile(state, &name)
            .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
        let online = find_player(server, &profile.name);
        (profile, name, online)
    } else {
        let player = require_player(state, sender)?;
        let uuid = player_uuid(&player);
        let profile = state
            .profile(&uuid)
            .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
        (profile, player.get_name(), Some(player))
    };
    let mut seconds = profile.playtime_seconds;
    if let Some(player) = online {
        let started = state
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&player_uuid(&player))
            .copied();
        if let Some(started) = started {
            seconds = seconds.saturating_add((now_unix() - started).max(0) as u64);
        }
    }
    text::send(
        sender,
        state,
        &format!("&7{label} has played for &f{}.", format_duration(seconds)),
    );
    Ok(0)
}

fn afk(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    _args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().afk.enabled {
        return Err(fail(state, "AFK is disabled."));
    }
    let player = require_player(state, sender)?;
    let uuid = player_uuid(&player);
    let now = now_unix();
    let was_afk = state.is_afk(&uuid);
    state.set_afk(&uuid, !was_afk, now);
    write(&state.runtime)
        .last_activity
        .insert(uuid.clone(), now);
    if state.config().afk.broadcast {
        if was_afk {
            text::broadcast_msg(
                server,
                state,
                &format!("&e{} &7is no longer AFK.", player.get_name()),
            );
        } else {
            text::broadcast_msg(
                server,
                state,
                &format!("&e{} &7is now AFK.", player.get_name()),
            );
        }
    } else {
        text::send_player_msg(
            &player,
            state,
            if was_afk {
                "&aYou are no longer AFK."
            } else {
                "&eYou are now AFK."
            },
        );
    }
    Ok(0)
}

fn motd(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    _args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    let motd = if config.general.motd.is_empty() {
        server.get_motd()
    } else {
        config.general.motd
    };
    text::send(sender, state, &motd);
    Ok(0)
}

fn rules(
    state: &State,
    sender: &CommandSender,
    _server: &Server,
    _args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let rules = state.config().general.rules;
    if rules.is_empty() {
        text::send(sender, state, "&7No rules are configured.");
        return Ok(0);
    }
    text::send(sender, state, "&6Server rules");
    for (index, rule) in rules.iter().enumerate() {
        text::send(sender, state, &format!("&e{}. &f{rule}", index + 1));
    }
    Ok(0)
}
