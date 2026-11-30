//! Player state commands: game mode, flight, god mode, healing and vanish.

use std::sync::Arc;

use puc_core::model::GameMode as CoreGameMode;
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs},
    player::Player,
};

use crate::{
    commands::{command, handler, register_command},
    state::{State, read, write},
    text,
    util::{
        arg_f64, arg_gamemode, arg_player, fail, player_uuid, require_permission, require_player,
        to_wit_gamemode,
    },
};

/// Registers player state commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    register_gamemode(context, state);
    register_target(
        context,
        state,
        "fly",
        "Toggle flight",
        "pumpkin.unified.fly",
        fly,
    );
    register_target(
        context,
        state,
        "god",
        "Toggle damage immunity",
        "pumpkin.unified.god",
        god,
    );
    register_target(
        context,
        state,
        "heal",
        "Restore health",
        "pumpkin.unified.heal",
        heal,
    );
    register_target(
        context,
        state,
        "feed",
        "Restore hunger",
        "pumpkin.unified.feed",
        feed,
    );
    register_speed(context, state);
    register_vanish(context, state);
    Ok(())
}

fn register_gamemode(context: &Context, state: &Arc<State>) {
    let player_arg = || CommandNode::argument("player", &ArgumentType::Players);

    let mode_state = Arc::clone(state);
    let gamemode_command = command(&["gamemode", "gm"], "Change a game mode").then(
        CommandNode::argument("mode", &ArgumentType::Gamemode)
            .execute(handler(move |sender, server, args| {
                set_gamemode(&mode_state, &sender, &server, &args, None)
            }))
            .then(player_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| set_gamemode(&state, &sender, &server, &args, None)
            }))),
    );
    register_command(context, gamemode_command, "pumpkin.unified.gamemode");

    for (name, mode) in [
        ("gmc", CoreGameMode::Creative),
        ("gms", CoreGameMode::Survival),
        ("gma", CoreGameMode::Adventure),
        ("gmsp", CoreGameMode::Spectator),
    ] {
        let first_state = Arc::clone(state);
        let second_state = Arc::clone(state);
        let shortcut = command(&[name], "Change a game mode")
            .execute(handler(move |sender, server, args| {
                set_gamemode(&first_state, &sender, &server, &args, Some(mode))
            }))
            .then(player_arg().execute(handler(move |sender, server, args| {
                set_gamemode(&second_state, &sender, &server, &args, Some(mode))
            })));
        register_command(context, shortcut, "pumpkin.unified.gamemode");
    }
}

fn register_target<F>(
    context: &Context,
    state: &Arc<State>,
    name: &str,
    description: &str,
    permission: &str,
    apply: F,
) where
    F: Fn(&State, &CommandSender, &Server, &Player) -> Result<i32, CommandError>
        + Clone
        + Send
        + Sync
        + 'static,
{
    let self_state = Arc::clone(state);
    let self_apply = apply.clone();
    let other_state = Arc::clone(state);
    let command = command(&[name], description)
        .execute(handler(move |sender, server, _args| {
            let player = require_player(&self_state, &sender)?;
            self_apply(&self_state, &sender, &server, &player)
        }))
        .then(
            CommandNode::argument("player", &ArgumentType::Players).execute(handler(
                move |sender, server, args| {
                    let target = arg_player(&args, "player")
                        .ok_or_else(|| fail(&other_state, "That player is not online."))?;
                    apply(&other_state, &sender, &server, &target)
                },
            )),
        );
    register_command(context, command, permission);
}

fn register_speed(context: &Context, state: &Arc<State>) {
    let player_arg = || CommandNode::argument("player", &ArgumentType::Players);
    let state_for_self = Arc::clone(state);
    let state_for_other = Arc::clone(state);
    let command = command(&["speed"], "Change walk or fly speed").then(
        CommandNode::argument("value", &ArgumentType::Float((Some(0.0), Some(10.0))))
            .execute(handler(move |sender, server, args| {
                speed(&state_for_self, &sender, &server, &args)
            }))
            .then(player_arg().execute(handler(move |sender, server, args| {
                speed(&state_for_other, &sender, &server, &args)
            }))),
    );
    register_command(context, command, "pumpkin.unified.speed");
}

fn register_vanish(context: &Context, state: &Arc<State>) {
    let state = Arc::clone(state);
    register_command(
        context,
        command(&["vanish", "v"], "Hide from other players").execute(handler(
            move |sender, server, _args| vanish(&state, &sender, &server),
        )),
        "pumpkin.unified.vanish",
    );
}

fn set_gamemode(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
    fixed: Option<CoreGameMode>,
) -> Result<i32, CommandError> {
    let mode = match fixed {
        Some(mode) => mode,
        None => arg_gamemode(args, "mode")
            .ok_or_else(|| fail(state, "Usage: /gamemode <mode> [player]"))?,
    };
    let target = arg_player(args, "player")
        .or_else(|| sender.as_player())
        .ok_or_else(|| fail(state, "Usage: /gamemode <mode> <player>"))?;
    if !sender_is_target(sender, &target) {
        require_permission(state, sender, server, "pumpkin.unified.gamemode.others")?;
    }
    let wit_mode = to_wit_gamemode(mode);
    if target.get_gamemode() != wit_mode && !target.set_gamemode(wit_mode) {
        return Err(fail(state, "That game mode could not be applied."));
    }
    text::send_player_msg(
        &target,
        state,
        &format!("&7Game mode set to &a{}&7.", mode.as_str()),
    );
    if !sender_is_target(sender, &target) {
        text::send(
            sender,
            state,
            &format!(
                "&aSet {}'s game mode to {}.",
                target.get_name(),
                mode.as_str()
            ),
        );
    }
    Ok(0)
}

fn sender_is_target(sender: &CommandSender, target: &Player) -> bool {
    sender
        .as_player()
        .is_some_and(|player| player_uuid(&player) == player_uuid(target))
}

fn require_other_permission(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    target: &Player,
    node: &str,
) -> Result<(), CommandError> {
    if !sender_is_target(sender, target) && !sender.has_permission(server, node) {
        return Err(fail(state, "You cannot change another player."));
    }
    Ok(())
}

fn fly(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    target: &Player,
) -> Result<i32, CommandError> {
    require_other_permission(state, sender, server, target, "pumpkin.unified.fly.others")?;
    let uuid = player_uuid(target);
    let enabled = !read(&state.runtime).flying.contains(&uuid);
    if enabled {
        target.set_allow_flight(true);
        target.set_flying(true);
    } else {
        target.set_flying(false);
        if !matches!(
            target.get_gamemode(),
            pumpkin_plugin_api::player::GameMode::Creative
                | pumpkin_plugin_api::player::GameMode::Spectator
        ) {
            target.set_allow_flight(false);
        }
    }
    {
        let mut runtime = write(&state.runtime);
        if enabled {
            runtime.flying.insert(uuid);
        } else {
            runtime.flying.remove(&uuid);
        }
    }
    text::send_player_msg(
        target,
        state,
        if enabled {
            "&aFlight enabled."
        } else {
            "&7Flight disabled."
        },
    );
    if !sender_is_target(sender, target) {
        text::send(
            sender,
            state,
            &format!(
                "&7Flight {} for &f{}&7.",
                if enabled { "enabled" } else { "disabled" },
                target.get_name()
            ),
        );
    }
    Ok(0)
}

fn god(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    target: &Player,
) -> Result<i32, CommandError> {
    require_other_permission(state, sender, server, target, "pumpkin.unified.god.others")?;
    let uuid = player_uuid(target);
    let enabled = !read(&state.runtime).god.contains(&uuid);
    target.set_invulnerable(enabled);
    {
        let mut runtime = write(&state.runtime);
        if enabled {
            runtime.god.insert(uuid);
        } else {
            runtime.god.remove(&uuid);
        }
    }
    text::send_player_msg(
        target,
        state,
        if enabled {
            "&aDamage immunity enabled."
        } else {
            "&7Damage immunity disabled."
        },
    );
    if !sender_is_target(sender, target) {
        text::send(
            sender,
            state,
            &format!(
                "&7God mode {} for &f{}&7.",
                if enabled { "enabled" } else { "disabled" },
                target.get_name()
            ),
        );
    }
    Ok(0)
}

fn heal(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    target: &Player,
) -> Result<i32, CommandError> {
    require_other_permission(state, sender, server, target, "pumpkin.unified.heal.others")?;
    target.set_health(target.get_max_health());
    target.set_food_level(20);
    target.set_saturation(20.0);
    text::send_player_msg(target, state, "&aYou have been healed.");
    if !sender_is_target(sender, target) {
        text::send(
            sender,
            state,
            &format!("&aHealed &f{}&a.", target.get_name()),
        );
    }
    Ok(0)
}

fn feed(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    target: &Player,
) -> Result<i32, CommandError> {
    require_other_permission(state, sender, server, target, "pumpkin.unified.feed.others")?;
    target.set_food_level(20);
    target.set_saturation(20.0);
    text::send_player_msg(target, state, "&aYou have been fed.");
    if !sender_is_target(sender, target) {
        text::send(sender, state, &format!("&aFed &f{}&a.", target.get_name()));
    }
    Ok(0)
}

fn speed(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target = arg_player(args, "player")
        .or_else(|| sender.as_player())
        .ok_or_else(|| fail(state, "Usage: /speed <0-10> <player>"))?;
    if !sender_is_target(sender, &target)
        && !sender.has_permission(server, "pumpkin.unified.speed.others")
    {
        return Err(fail(state, "You cannot change another player."));
    }
    let value = arg_f64(args, "value")
        .ok_or_else(|| fail(state, "Usage: /speed <0-10> [player]"))?
        .clamp(0.0, 10.0);
    if target.is_flying() {
        target.set_fly_speed(value as f32 * 0.05);
    } else {
        target.set_walk_speed(value as f32 * 0.1);
    }
    text::send_player_msg(&target, state, &format!("&7Speed set to &a{value:.1}&7."));
    if !sender_is_target(sender, &target) {
        text::send(
            sender,
            state,
            &format!("&7Set {}'s speed to &a{value:.1}&7.", target.get_name()),
        );
    }
    Ok(0)
}

fn can_see_vanished(player: &Player) -> bool {
    player.has_permission("pumpkin.unified.vanish.see")
}

fn vanish(state: &State, sender: &CommandSender, server: &Server) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let uuid = player_uuid(&player);
    let vanished = !read(&state.runtime).vanished.contains(&uuid);
    for other in server.get_all_players() {
        if player_uuid(&other) == player_uuid(&player) {
            continue;
        }
        let Some(self_handle) = server.get_player_by_name(&player.get_name()) else {
            continue;
        };
        if !vanished || !can_see_vanished(&other) {
            if vanished {
                other.hide_player(self_handle);
            } else {
                other.show_player(self_handle);
            }
        }
    }
    player.set_tab_list_listed(!vanished);
    {
        let mut runtime = write(&state.runtime);
        if vanished {
            runtime.vanished.insert(uuid);
        } else {
            runtime.vanished.remove(&uuid);
        }
    }
    text::send_player_msg(
        &player,
        state,
        if vanished {
            "&7You are now &avanished&7."
        } else {
            "&7You are now &avisible&7."
        },
    );
    Ok(0)
}
