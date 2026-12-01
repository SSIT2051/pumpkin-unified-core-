//! Spawn, homes, warps, teleport requests and `/back`.

use std::sync::Arc;

use puc_core::{
    model::{Home, Location, Warp, normalize_key, paginate},
    time::{format_duration, now_unix},
};
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    player::Player,
};

use crate::{
    commands::{command, handler, register_command},
    state::{State, read, write},
    text,
    util::{
        arg_f64, arg_i64, arg_player, arg_string, arg_string_or, fail, find_player,
        find_player_by_uuid, format_location, location_of, player_uuid, require_permission,
        require_player, teleport,
    },
};

/// Upper bound for pending requests so one player cannot grow the queue without limit.
const MAX_PENDING_TPA_REQUESTS: usize = 50;
/// Matches the loader cap so the in-memory warp table cannot grow past it.
const MAX_WARPS: usize = 1_000;

/// Registers teleport commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    register_spawn(context, state);
    register_homes(context, state);
    register_warps(context, state);
    register_tpa(context, state);
    register_admin_teleports(context, state);
    Ok(())
}

fn register_spawn(context: &Context, state: &Arc<State>) {
    let spawn_state = Arc::clone(state);
    register_command(
        context,
        command(&["spawn"], "Teleport to the server spawn").execute(handler(
            move |sender, server, _args| spawn(&spawn_state, &sender, &server),
        )),
        "pumpkin.unified.spawn",
    );

    let set_state = Arc::clone(state);
    register_command(
        context,
        command(&["setspawn"], "Set the server spawn").execute(handler(
            move |sender, _server, _args| set_spawn(&set_state, &sender),
        )),
        "pumpkin.unified.spawn.set",
    );
}

fn register_homes(context: &Context, state: &Arc<State>) {
    let set_state = Arc::clone(state);
    let home_state = Arc::clone(state);
    let del_state = Arc::clone(state);
    let list_state = Arc::clone(state);

    let name_arg = || CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord));

    register_command(
        context,
        command(&["sethome"], "Create a home")
            .execute(handler(move |sender, _server, args| {
                set_home(&set_state, &sender, &args)
            }))
            .then(name_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, _server, args| set_home(&state, &sender, &args)
            }))),
        "pumpkin.unified.home.set",
    );

    register_command(
        context,
        command(&["home"], "Teleport to a home")
            .execute(handler(move |sender, server, args| {
                home(&home_state, &sender, &server, &args)
            }))
            .then(name_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| home(&state, &sender, &server, &args)
            }))),
        "pumpkin.unified.home",
    );

    register_command(
        context,
        command(&["delhome"], "Delete a home")
            .execute(handler(move |sender, _server, args| {
                del_home(&del_state, &sender, &args)
            }))
            .then(name_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, _server, args| del_home(&state, &sender, &args)
            }))),
        "pumpkin.unified.home.delete",
    );

    register_command(
        context,
        command(&["homes"], "List homes")
            .execute(handler(move |sender, server, args| {
                list_homes(&list_state, &sender, &server, &args)
            }))
            .then(
                CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                    .execute(handler({
                        let state = Arc::clone(state);
                        move |sender, server, args| list_homes(&state, &sender, &server, &args)
                    })),
            ),
        "pumpkin.unified.home.list",
    );
}

fn register_warps(context: &Context, state: &Arc<State>) {
    let warp_state = Arc::clone(state);
    let set_state = Arc::clone(state);
    let del_state = Arc::clone(state);
    let list_state = Arc::clone(state);

    let name_arg = || CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord));

    register_command(
        context,
        command(&["warp"], "Teleport to a warp")
            .execute(handler(move |sender, server, args| {
                warp(&warp_state, &sender, &server, &args)
            }))
            .then(name_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| warp(&state, &sender, &server, &args)
            }))),
        "pumpkin.unified.warp",
    );

    register_command(
        context,
        command(&["setwarp"], "Create a warp").then(
            name_arg()
                .execute(handler(move |sender, _server, args| {
                    set_warp(&set_state, &sender, &args)
                }))
                .then(
                    CommandNode::argument("description", &ArgumentType::String(StringType::Greedy))
                        .execute(handler({
                            let state = Arc::clone(state);
                            move |sender, _server, args| set_warp(&state, &sender, &args)
                        })),
                ),
        ),
        "pumpkin.unified.warp.set",
    );

    register_command(
        context,
        command(&["delwarp"], "Delete a warp").then(name_arg().execute(handler(
            move |sender, _server, args| del_warp(&del_state, &sender, &args),
        ))),
        "pumpkin.unified.warp.delete",
    );

    register_command(
        context,
        command(&["warps"], "List warps")
            .execute(handler(move |sender, server, args| {
                list_warps(&list_state, &sender, &server, &args)
            }))
            .then(
                CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(100))))
                    .execute(handler({
                        let state = Arc::clone(state);
                        move |sender, server, args| list_warps(&state, &sender, &server, &args)
                    })),
            ),
        "pumpkin.unified.warp.list",
    );
}

fn register_tpa(context: &Context, state: &Arc<State>) {
    let tpa_state = Arc::clone(state);
    let here_state = Arc::clone(state);
    let accept_state = Arc::clone(state);
    let deny_state = Arc::clone(state);
    let toggle_state = Arc::clone(state);
    let back_state = Arc::clone(state);

    let player_arg = || CommandNode::argument("player", &ArgumentType::Players);

    register_command(
        context,
        command(&["tpa"], "Request to teleport to a player").then(player_arg().execute(handler(
            move |sender, _server, args| request_teleport(&tpa_state, &sender, &args, false),
        ))),
        "pumpkin.unified.tpa",
    );

    register_command(
        context,
        command(&["tpahere"], "Ask a player to teleport to you").then(player_arg().execute(
            handler(move |sender, _server, args| {
                request_teleport(&here_state, &sender, &args, true)
            }),
        )),
        "pumpkin.unified.tpahere",
    );

    register_command(
        context,
        command(&["tpaccept"], "Accept a teleport request")
            .execute(handler(move |sender, server, args| {
                accept(&accept_state, &sender, &server, &args)
            }))
            .then(player_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| accept(&state, &sender, &server, &args)
            }))),
        "pumpkin.unified.tpaccept",
    );

    register_command(
        context,
        command(&["tpdeny"], "Deny a teleport request")
            .execute(handler(move |sender, server, args| {
                deny(&deny_state, &sender, &server, &args)
            }))
            .then(player_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| deny(&state, &sender, &server, &args)
            }))),
        "pumpkin.unified.tpdeny",
    );

    register_command(
        context,
        command(&["tptoggle"], "Toggle incoming teleport requests").execute(handler(
            move |sender, _server, _args| toggle(&toggle_state, &sender),
        )),
        "pumpkin.unified.tptoggle",
    );

    register_command(
        context,
        command(&["back"], "Return to your previous location").execute(handler(
            move |sender, server, _args| back(&back_state, &sender, &server),
        )),
        "pumpkin.unified.back",
    );
}

fn register_admin_teleports(context: &Context, state: &Arc<State>) {
    let tp_state = Arc::clone(state);
    let here_state = Arc::clone(state);
    let pos_state = Arc::clone(state);
    let near_state = Arc::clone(state);
    let kill_state = Arc::clone(state);

    let target_arg = || CommandNode::argument("target", &ArgumentType::Players);
    let source_arg = || CommandNode::argument("source", &ArgumentType::Players);

    register_command(
        context,
        command(&["tp", "teleport"], "Teleport to a player").then(
            target_arg()
                .execute(handler(move |sender, server, args| {
                    tp(&tp_state, &sender, &server, &args, false)
                }))
                .then(source_arg().then(target_arg().execute(handler({
                    let state = Arc::clone(state);
                    move |sender, server, args| tp(&state, &sender, &server, &args, true)
                })))),
        ),
        "pumpkin.unified.tp",
    );

    register_command(
        context,
        command(&["tphere"], "Teleport a player to you").then(target_arg().execute(handler(
            move |sender, server, args| tphere(&here_state, &sender, &server, &args),
        ))),
        "pumpkin.unified.tphere",
    );

    register_command(
        context,
        command(&["tppos"], "Teleport to coordinates").then(
            CommandNode::argument("x", &ArgumentType::Float((None, None))).then(
                CommandNode::argument("y", &ArgumentType::Float((None, None))).then(
                    CommandNode::argument("z", &ArgumentType::Float((None, None))).execute(
                        handler(move |sender, server, args| {
                            tppos(&pos_state, &sender, &server, &args)
                        }),
                    ),
                ),
            ),
        ),
        "pumpkin.unified.tppos",
    );

    register_command(
        context,
        command(&["near"], "List nearby players")
            .execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| near(&state, &sender, &server, &args)
            }))
            .then(
                CommandNode::argument("radius", &ArgumentType::Float((Some(1.0), Some(1000.0))))
                    .execute(handler(move |sender, server, args| {
                        near(&near_state, &sender, &server, &args)
                    })),
            ),
        "pumpkin.unified.near",
    );

    register_command(
        context,
        command(&["kill", "suicide"], "Kill a player")
            .execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| kill(&state, &sender, &server, &args)
            }))
            .then(target_arg().execute(handler(move |sender, server, args| {
                kill(&kill_state, &sender, &server, &args)
            }))),
        "pumpkin.unified.kill",
    );
}

fn tp(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
    explicit_source: bool,
) -> Result<i32, CommandError> {
    let mover = if explicit_source {
        arg_player(args, "source")
            .ok_or_else(|| fail(state, "That source player is not online."))?
    } else {
        require_player(state, sender)?
    };
    let mover_is_sender = sender
        .as_player()
        .is_some_and(|player| player_uuid(&player) == player_uuid(&mover));
    if explicit_source && !mover_is_sender {
        require_permission(state, sender, server, "pumpkin.unified.tp.others")?;
    }
    let target = arg_player(args, "target")
        .ok_or_else(|| fail(state, "That target player is not online."))?;
    let destination = location_of(&target);
    teleport(state, server, &mover, &destination, true).map_err(|error| fail(state, &error))?;
    if player_uuid(&mover) != player_uuid(&target) {
        text::send_player_msg(
            &mover,
            state,
            &format!("&aTeleported to &f{}.", target.get_name()),
        );
    }
    if !mover_is_sender {
        text::send(
            sender,
            state,
            &format!(
                "&aTeleported &f{} &ato &f{}&a.",
                mover.get_name(),
                target.get_name()
            ),
        );
    }
    Ok(0)
}

fn tphere(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let target =
        arg_player(args, "target").ok_or_else(|| fail(state, "That player is not online."))?;
    if player_uuid(&target) == player_uuid(&player) {
        return Err(fail(state, "You are already here."));
    }
    let destination = location_of(&player);
    teleport(state, server, &target, &destination, true).map_err(|error| fail(state, &error))?;
    text::send_player_msg(
        &target,
        state,
        &format!("&aTeleported to &f{}.", player.get_name()),
    );
    text::send(
        sender,
        state,
        &format!("&aTeleported &f{} &ato you.", target.get_name()),
    );
    Ok(0)
}

fn tppos(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let x = arg_f64(args, "x").ok_or_else(|| fail(state, "Usage: /tppos <x> <y> <z>"))?;
    let y = arg_f64(args, "y").ok_or_else(|| fail(state, "Usage: /tppos <x> <y> <z>"))?;
    let z = arg_f64(args, "z").ok_or_else(|| fail(state, "Usage: /tppos <x> <y> <z>"))?;
    let destination = Location {
        world: player.get_world().get_id(),
        x,
        y,
        z,
        yaw: player.get_yaw(),
        pitch: player.get_pitch(),
    };
    teleport(state, server, &player, &destination, true).map_err(|error| fail(state, &error))?;
    text::send_player_msg(
        &player,
        state,
        &format!("&aTeleported to {}.", format_location(&destination)),
    );
    Ok(0)
}

fn near(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let radius = arg_f64(args, "radius").unwrap_or(100.0).clamp(1.0, 1000.0);
    let origin = location_of(&player);
    let vanished = read(&state.runtime).vanished.clone();
    let can_see_vanished = player.has_permission("pumpkin.unified.vanish.see");
    let mut nearby: Vec<(f64, String)> = server
        .get_all_players()
        .into_iter()
        .filter(|other| player_uuid(other) != player_uuid(&player))
        .filter(|other| can_see_vanished || !vanished.contains(&player_uuid(other)))
        .filter_map(|other| {
            let distance = location_of(&other).distance_squared(&origin)?;
            (distance <= radius * radius).then(|| (distance.sqrt(), other.get_name()))
        })
        .collect();
    nearby.sort_by(|left, right| left.0.total_cmp(&right.0));
    if nearby.is_empty() {
        text::send(sender, state, "&7No players are nearby.");
        return Ok(0);
    }
    text::send(
        sender,
        state,
        &format!("&6Nearby players &7(radius {radius:.0})"),
    );
    for (distance, name) in nearby {
        text::send(
            sender,
            state,
            &format!("&e{name} &7- &f{distance:.1} blocks"),
        );
    }
    Ok(0)
}

fn kill(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target = match arg_player(args, "target") {
        Some(target) => {
            if sender
                .as_player()
                .is_none_or(|player| player_uuid(&player) != player_uuid(&target))
            {
                require_permission(state, sender, server, "pumpkin.unified.kill.others")?;
            }
            target
        }
        None => require_player(state, sender)?,
    };
    target.set_health(0.0);
    text::send_player_msg(&target, state, "&cYou were killed.");
    if sender
        .as_player()
        .is_none_or(|player| player_uuid(&player) != player_uuid(&target))
    {
        text::send(
            sender,
            state,
            &format!("&aKilled &f{}&a.", target.get_name()),
        );
    }
    Ok(0)
}

fn spawn(state: &State, sender: &CommandSender, server: &Server) -> Result<i32, CommandError> {
    require_permission(state, sender, server, "pumpkin.unified.spawn")?;
    let player = require_player(state, sender)?;
    let destination = default_spawn(state, server, &player);
    teleport(state, server, &player, &destination, true).map_err(|error| fail(state, &error))?;
    text::send_player_msg(&player, state, "&aTeleported to spawn.");
    Ok(0)
}

fn set_spawn(state: &State, sender: &CommandSender) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let location = location_of(&player);
    if !location.is_valid() {
        return Err(fail(
            state,
            "Your current location cannot be used as spawn.",
        ));
    }
    *write(&state.spawn) = Some(location.clone());
    state.save_spawn();
    text::send_player_msg(
        &player,
        state,
        &format!("&aSpawn set to {}.", format_location(&location)),
    );
    Ok(0)
}

fn default_spawn(state: &State, server: &Server, player: &Player) -> Location {
    if let Some(location) = read(&state.spawn).clone()
        && location.is_valid()
    {
        return location;
    }
    let world = server
        .get_world_by_name("minecraft:overworld")
        .unwrap_or_else(|| player.get_world());
    let spawn = world.get_spawn_location();
    Location {
        world: world.get_id(),
        x: f64::from(spawn.pos.x) + 0.5,
        y: f64::from(spawn.pos.y),
        z: f64::from(spawn.pos.z) + 0.5,
        yaw: spawn.yaw,
        pitch: spawn.pitch,
    }
}

fn set_home(
    state: &State,
    sender: &CommandSender,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let config = state.config();
    if !config.homes.enabled {
        return Err(fail(state, "Homes are disabled."));
    }
    let raw = arg_string_or(args, "name", "home");
    let name = normalize_key(&raw).ok_or_else(|| {
        fail(
            state,
            "Home names may only contain letters, numbers, _ - and .",
        )
    })?;
    let uuid = player_uuid(&player);
    let profile = state
        .profile(&uuid)
        .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
    let limit = home_limit(state, &player);
    if !profile.homes.contains_key(&name) && profile.homes.len() >= limit as usize {
        return Err(fail(
            state,
            &format!("You already have {limit} homes. Delete one first."),
        ));
    }
    let location = location_of(&player);
    if !location.is_valid() {
        return Err(fail(
            state,
            "Your current location cannot be used as a home.",
        ));
    }
    let count = state
        .mutate_profile(&uuid, |profile| {
            profile.homes.insert(
                name.clone(),
                Home {
                    location,
                    created_at: now_unix(),
                },
            );
            profile.homes.len()
        })
        .unwrap_or(0);
    text::send_player_msg(
        &player,
        state,
        &format!("&aHome '&f{name}&a' saved. &7({count}/{limit})"),
    );
    Ok(0)
}

fn home(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    require_permission(state, sender, server, "pumpkin.unified.home")?;
    let player = require_player(state, sender)?;
    let config = state.config();
    if !config.homes.enabled {
        return Err(fail(state, "Homes are disabled."));
    }
    let raw = arg_string_or(args, "name", "home");
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid home name."))?;
    let uuid = player_uuid(&player);
    let profile = state
        .profile(&uuid)
        .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
    let home = profile
        .homes
        .get(&name)
        .ok_or_else(|| fail(state, &format!("You do not have a home named '{name}'.")))?;
    if !config.homes.allow_cross_world && home.location.world != player.get_world().get_id() {
        return Err(fail(state, "That home is in another world."));
    }
    let now = now_unix();
    let remaining = state.cooldown_remaining(&uuid, "home", now);
    if remaining > 0 {
        return Err(fail(
            state,
            &format!(
                "Wait {} before using /home again.",
                format_duration(remaining as u64)
            ),
        ));
    }
    teleport(state, server, &player, &home.location, true).map_err(|error| fail(state, &error))?;
    state.set_cooldown(&uuid, "home", config.homes.teleport_cooldown_seconds, now);
    text::send_player_msg(&player, state, &format!("&aWelcome home, &f{name}&a."));
    Ok(0)
}

fn del_home(
    state: &State,
    sender: &CommandSender,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let raw = arg_string_or(args, "name", "home");
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid home name."))?;
    let uuid = player_uuid(&player);
    let removed = state
        .mutate_profile(&uuid, |profile| profile.homes.remove(&name).is_some())
        .unwrap_or(false);
    if !removed {
        return Err(fail(
            state,
            &format!("You do not have a home named '{name}'."),
        ));
    }
    text::send_player_msg(&player, state, &format!("&aDeleted home '&f{name}&a'."));
    Ok(0)
}

fn list_homes(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let target_name = arg_string(args, "player");
    let (profile, label) = if let Some(name) = target_name {
        let own_name = sender.as_player().map(|player| player.get_name());
        if !own_name.is_some_and(|own| name.eq_ignore_ascii_case(&own))
            && !sender.has_permission(server, "pumpkin.unified.home.others")
        {
            return Err(fail(state, "You cannot view other players' homes."));
        }
        let profile = state
            .profile_by_name(&name)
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
    if profile.homes.is_empty() {
        text::send(sender, state, &format!("&7{label} has no homes."));
        return Ok(0);
    }
    text::send(
        sender,
        state,
        &format!("&6Homes of &f{label} &7({})", profile.homes.len()),
    );
    for (name, home) in &profile.homes {
        text::send(
            sender,
            state,
            &format!("&e{name} &7- {}", format_location(&home.location)),
        );
    }
    Ok(0)
}

fn home_limit(state: &State, player: &Player) -> u32 {
    let config = state.config();
    let mut limit = config.homes.default_limit;
    for candidate in (1..=config.homes.max_limit).rev() {
        if player.has_permission(&format!("pumpkin.unified.homes.{candidate}")) {
            limit = limit.max(candidate);
            break;
        }
    }
    limit
}

fn warp(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let Some(raw) = arg_string(args, "name") else {
        return list_warps(state, sender, server, args);
    };
    require_permission(state, sender, server, "pumpkin.unified.warp")?;
    let player = require_player(state, sender)?;
    let config = state.config();
    if !config.warps.enabled {
        return Err(fail(state, "Warps are disabled."));
    }
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid warp name."))?;
    let warp = read(&state.warps)
        .get(&name)
        .cloned()
        .ok_or_else(|| fail(state, &format!("No warp named '{name}'.")))?;
    if let Some(node) = warp_permission(&name, &warp, config.warps.per_warp_permissions)
        && !player.has_permission(&node)
    {
        return Err(fail(state, "You do not have permission to use that warp."));
    }
    let uuid = player_uuid(&player);
    let now = now_unix();
    let remaining = state.cooldown_remaining(&uuid, "warp", now);
    if remaining > 0 {
        return Err(fail(
            state,
            &format!(
                "Wait {} before using /warp again.",
                format_duration(remaining as u64)
            ),
        ));
    }
    teleport(state, server, &player, &warp.location, true).map_err(|error| fail(state, &error))?;
    state.set_cooldown(&uuid, "warp", config.warps.teleport_cooldown_seconds, now);
    text::send_player_msg(&player, state, &format!("&aWelcome to &f{name}&a."));
    Ok(0)
}

fn warp_permission(name: &str, warp: &Warp, per_warp_permissions: bool) -> Option<String> {
    warp.permission
        .clone()
        .or_else(|| per_warp_permissions.then(|| format!("pumpkin.unified.warp.{name}")))
}

fn set_warp(
    state: &State,
    sender: &CommandSender,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let raw = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /setwarp <name> [description]"))?;
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid warp name."))?;
    let description = arg_string(args, "description").unwrap_or_default();
    if description.chars().count() > 128 {
        return Err(fail(
            state,
            "Warp descriptions are limited to 128 characters.",
        ));
    }
    let description = if description.is_empty() {
        read(&state.warps)
            .get(&name)
            .map(|warp| warp.description.clone())
            .unwrap_or_default()
    } else {
        description
    };
    let location = location_of(&player);
    if !location.is_valid() {
        return Err(fail(
            state,
            "Your current location cannot be used as a warp.",
        ));
    }
    let warp = Warp {
        name: name.clone(),
        location,
        permission: None,
        description,
        created_by: player.get_name(),
        created_at: now_unix(),
    };
    {
        let mut warps = write(&state.warps);
        if !warps.contains_key(&name) && warps.len() >= MAX_WARPS {
            return Err(fail(state, "The warp limit has been reached."));
        }
        let permission = warps.get(&name).and_then(|warp| warp.permission.clone());
        warps.insert(name.clone(), Warp { permission, ..warp });
    }
    state.save_warps();
    state.register_content_permission(&format!("pumpkin.unified.warp.{name}"), "Use this warp");
    text::send_player_msg(&player, state, &format!("&aWarp '&f{name}&a' created."));
    Ok(0)
}

fn del_warp(
    state: &State,
    sender: &CommandSender,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let raw = arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /delwarp <name>"))?;
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid warp name."))?;
    let removed = write(&state.warps).remove(&name).is_some();
    if !removed {
        return Err(fail(state, &format!("No warp named '{name}'.")));
    }
    state.save_warps();
    text::send(sender, state, &format!("&aWarp '&f{name}&a' deleted."));
    Ok(0)
}

fn list_warps(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.warps.enabled {
        return Err(fail(state, "Warps are disabled."));
    }
    let page = arg_i64(args, "page").unwrap_or(1).max(1) as usize;
    let entries: Vec<(String, Warp)> = read(&state.warps)
        .iter()
        .filter(|(name, warp)| {
            warp_permission(name, warp, config.warps.per_warp_permissions)
                .is_none_or(|node| sender.has_permission(server, &node))
        })
        .map(|(name, warp)| (name.clone(), warp.clone()))
        .collect();
    if entries.is_empty() {
        text::send(sender, state, "&7No warps are available to you.");
        return Ok(0);
    }
    let (page_entries, page, total) = paginate(&entries, page, config.warps.list_per_page);
    text::send(sender, state, &format!("&6Warps &7(page {page}/{total})"));
    for (name, warp) in page_entries {
        let suffix = if warp.description.is_empty() {
            String::new()
        } else {
            format!(" &8- &7{}", warp.description)
        };
        text::send(sender, state, &format!("&e{name}{suffix}"));
    }
    Ok(0)
}

fn request_teleport(
    state: &State,
    sender: &CommandSender,
    args: &ConsumedArgs,
    here: bool,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.tpa.enabled {
        return Err(fail(state, "Teleport requests are disabled."));
    }
    if here && !config.tpa.allow_tpahere {
        return Err(fail(state, "/tpahere is disabled."));
    }
    let player = require_player(state, sender)?;
    let target =
        arg_player(args, "player").ok_or_else(|| fail(state, "That player is not online."))?;
    if player_uuid(&target) == player_uuid(&player) {
        return Err(fail(state, "You cannot send a request to yourself."));
    }
    let uuid = player_uuid(&player);
    let target_uuid = player_uuid(&target);
    {
        let tpa = state
            .tpa
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if tpa.disabled.contains(&target_uuid) {
            return Err(fail(
                state,
                "That player is not accepting teleport requests.",
            ));
        }
    }
    if !config.tpa.cross_world && player.get_world().get_id() != target.get_world().get_id() {
        return Err(fail(state, "Teleport requests across worlds are disabled."));
    }
    let now = now_unix();
    let expires = now.saturating_add(i64::try_from(config.tpa.timeout_seconds).unwrap_or(i64::MAX));
    {
        let mut tpa = state
            .tpa
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tpa.prune(now);
        tpa.requests
            .retain(|request| request.from != uuid || request.to != target_uuid);
        if tpa.requests.len() >= MAX_PENDING_TPA_REQUESTS {
            return Err(fail(state, "There are too many pending teleport requests."));
        }
        tpa.requests.push(crate::state::TpaRequest {
            from: uuid,
            from_name: player.get_name(),
            to: target_uuid,
            here,
            expires,
        });
    }
    if here {
        text::send_player_msg(
            &target,
            state,
            &format!(
                "&e{} &7asked you to teleport to them. &f/tpaccept &7or &f/tpdeny",
                player.get_name()
            ),
        );
    } else {
        text::send_player_msg(
            &target,
            state,
            &format!(
                "&e{} &7wants to teleport to you. &f/tpaccept &7or &f/tpdeny",
                player.get_name()
            ),
        );
    }
    text::send_player_msg(&player, state, "&aRequest sent.");
    Ok(0)
}

fn accept(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let uuid = player_uuid(&player);
    let from = arg_player(args, "player").map(|target| player_uuid(&target));
    let now = now_unix();
    let request = {
        let mut tpa = state
            .tpa
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tpa.prune(now);
        tpa.take(&uuid, from.as_deref())
    }
    .ok_or_else(|| fail(state, "You have no pending teleport request."))?;
    let requester = find_player_by_uuid(server, &request.from)
        .or_else(|| find_player(server, &request.from_name))
        .ok_or_else(|| fail(state, "The requesting player is no longer online."))?;
    let (mover, destination) = if request.here {
        (&player, &requester)
    } else {
        (&requester, &player)
    };
    if !state.config().tpa.cross_world
        && mover.get_world().get_id() != destination.get_world().get_id()
    {
        return Err(fail(state, "Teleport requests across worlds are disabled."));
    }
    if request.here {
        teleport(state, server, &player, &location_of(&requester), true)
            .map_err(|error| fail(state, &error))?;
        text::send_player_msg(
            &player,
            state,
            &format!("&aTeleported to &f{}.", requester.get_name()),
        );
        text::send_player_msg(
            &requester,
            state,
            &format!("&a{} accepted your teleport request.", player.get_name()),
        );
    } else {
        teleport(state, server, &requester, &location_of(&player), true)
            .map_err(|error| fail(state, &error))?;
        text::send_player_msg(
            &requester,
            state,
            &format!("&a{} accepted your teleport request.", player.get_name()),
        );
        text::send_player_msg(&player, state, "&aRequest accepted.");
    }
    Ok(0)
}

fn deny(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let uuid = player_uuid(&player);
    let from = arg_player(args, "player").map(|target| player_uuid(&target));
    let request = {
        let mut tpa = state
            .tpa
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tpa.prune(now_unix());
        tpa.take(&uuid, from.as_deref())
    }
    .ok_or_else(|| fail(state, "You have no pending teleport request."))?;
    if let Some(requester) = find_player(server, &request.from_name) {
        text::send_player_msg(
            &requester,
            state,
            &format!("&c{} denied your teleport request.", player.get_name()),
        );
    }
    text::send_player_msg(&player, state, "&aRequest denied.");
    Ok(0)
}

fn toggle(state: &State, sender: &CommandSender) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let uuid = player_uuid(&player);
    let disabled = {
        let mut tpa = state
            .tpa
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if tpa.disabled.contains(&uuid) {
            tpa.disabled.remove(&uuid);
            false
        } else {
            tpa.disabled.insert(uuid);
            true
        }
    };
    text::send_player_msg(
        &player,
        state,
        if disabled {
            "&7Incoming teleport requests are now &cdisabled&7."
        } else {
            "&7Incoming teleport requests are now &aenabled&7."
        },
    );
    Ok(0)
}

fn back(state: &State, sender: &CommandSender, server: &Server) -> Result<i32, CommandError> {
    require_permission(state, sender, server, "pumpkin.unified.back")?;
    let player = require_player(state, sender)?;
    let uuid = player_uuid(&player);
    let profile = state
        .profile(&uuid)
        .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
    let destination = profile
        .death_location
        .clone()
        .or(profile.last_location.clone())
        .ok_or_else(|| fail(state, "There is nowhere to go back to."))?;
    let previous = location_of(&player);
    teleport(state, server, &player, &destination, false).map_err(|error| fail(state, &error))?;
    state.mutate_profile(&uuid, |profile| {
        profile.death_location = None;
        profile.last_location = Some(previous);
    });
    text::send_player_msg(&player, state, "&aTeleported back.");
    Ok(0)
}
