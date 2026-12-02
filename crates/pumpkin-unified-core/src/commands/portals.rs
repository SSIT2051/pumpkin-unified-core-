//! `/portal` management commands.

use std::sync::Arc;

use puc_core::{
    model::{Location, Portal, normalize_key},
    time::now_unix,
};
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
};

use crate::{
    audit,
    commands::{command, handler, literal, register_command},
    state::{State, read, write},
    text,
    util::{arg_string, fail, location_of, player_uuid, require_player},
};

/// Registers portal commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let create_state = Arc::clone(state);
    let link_state = Arc::clone(state);
    let delete_state = Arc::clone(state);
    let list_state = Arc::clone(state);
    let permission_state = Arc::clone(state);

    let name = || CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord));
    let warp = || CommandNode::argument("warp", &ArgumentType::String(StringType::SingleWord));

    let command = command(&["portal", "portals"], "Manage right-click block portals")
        .then(literal("create").then(name().then(warp().execute(handler(
            move |sender, server, args| create(&create_state, &sender, &server, &args),
        )))))
        .then(literal("link").then(name().then(warp().execute(handler(
            move |sender, server, args| link(&link_state, &sender, &server, &args),
        )))))
        .then(literal("permission").then(name().then(
            CommandNode::argument("node", &ArgumentType::String(StringType::SingleWord)).execute(
                handler(move |sender, server, args| {
                    set_permission(&permission_state, &sender, &server, &args)
                }),
            ),
        )))
        .then(
            literal("delete").then(name().execute(handler(move |sender, server, args| {
                delete(&delete_state, &sender, &server, &args)
            }))),
        )
        .then(
            literal("list").execute(handler(move |sender, _server, _args| {
                list(&list_state, &sender)
            })),
        );
    register_command(context, command, "pumpkin.unified.portal.admin");
    Ok(())
}

fn create(
    state: &State,
    sender: &CommandSender,
    _server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.portals.enabled {
        return Err(fail(state, "Portals are disabled."));
    }
    let player = require_player(state, sender)?;
    let raw = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /portal create <name> <warp>"))?;
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid portal name."))?;
    let warp_name = arg_string(args, "warp")
        .ok_or_else(|| fail(state, "Usage: /portal create <name> <warp>"))?;
    let destination = warp_destination(state, &warp_name)?;
    let Some(target) = player.get_target_block_exact(6.0, false) else {
        return Err(fail(
            state,
            "Look at the block that should trigger the portal.",
        ));
    };
    let location = Location {
        world: player.get_world().get_id(),
        x: f64::from(target.pos.x) + 0.5,
        y: f64::from(target.pos.y),
        z: f64::from(target.pos.z) + 0.5,
        yaw: 0.0,
        pitch: 0.0,
    };
    let portal = Portal {
        name: name.clone(),
        location,
        destination,
        permission: None,
        created_by: player.get_name(),
        created_at: now_unix(),
    };
    {
        let mut portals = write(&state.portals);
        if !portals.contains_key(&name) && portals.len() >= config.portals.max_portals {
            return Err(fail(state, "The portal limit has been reached."));
        }
        if portals.values().any(|existing| {
            existing.location.world == portal.location.world
                && existing.location.x.floor() == portal.location.x.floor()
                && existing.location.y.floor() == portal.location.y.floor()
                && existing.location.z.floor() == portal.location.z.floor()
        }) {
            return Err(fail(state, "That block is already a portal."));
        }
        portals.insert(name.clone(), portal);
    }
    state.save_portals();
    state.register_content_permission(&format!("pumpkin.unified.portal.{name}"), "Use this portal");
    audit::record(
        state,
        "portal",
        &player.get_name(),
        &player_uuid(&player),
        &format!("created portal '{name}' to warp '{warp_name}'"),
        Some(&location_of(&player)),
    );
    text::send_player_msg(
        &player,
        state,
        &format!("&aCreated portal '&f{name}&a' to warp '&f{warp_name}&a'."),
    );
    Ok(0)
}

fn link(
    state: &State,
    sender: &CommandSender,
    _server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().portals.enabled {
        return Err(fail(state, "Portals are disabled."));
    }
    let name =
        arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /portal link <name> <warp>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid portal name."))?;
    let warp_name =
        arg_string(args, "warp").ok_or_else(|| fail(state, "Usage: /portal link <name> <warp>"))?;
    let destination = warp_destination(state, &warp_name)?;
    let mut portals = write(&state.portals);
    let portal = portals
        .get_mut(&name)
        .ok_or_else(|| fail(state, &format!("No portal named '{name}'.")))?;
    portal.destination = destination;
    drop(portals);
    state.save_portals();
    text::send(
        sender,
        state,
        &format!("&aPortal '&f{name}&a' now links to '&f{warp_name}&a'."),
    );
    Ok(0)
}

fn set_permission(
    state: &State,
    sender: &CommandSender,
    _server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().portals.enabled {
        return Err(fail(state, "Portals are disabled."));
    }
    let name = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /portal permission <name> <node|none>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid portal name."))?;
    let node = arg_string(args, "node")
        .ok_or_else(|| fail(state, "Usage: /portal permission <name> <node|none>"))?;
    let permission = if node.eq_ignore_ascii_case("none") {
        None
    } else {
        if node.chars().any(char::is_whitespace) {
            return Err(fail(state, "A permission node cannot contain spaces."));
        }
        Some(node)
    };
    let mut portals = write(&state.portals);
    let portal = portals
        .get_mut(&name)
        .ok_or_else(|| fail(state, &format!("No portal named '{name}'.")))?;
    portal.permission = permission;
    drop(portals);
    state.save_portals();
    text::send(
        sender,
        state,
        &format!("&aPermission updated for portal '&f{name}&a'."),
    );
    Ok(0)
}

fn delete(
    state: &State,
    sender: &CommandSender,
    _server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let name =
        arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /portal delete <name>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid portal name."))?;
    if write(&state.portals).remove(&name).is_none() {
        return Err(fail(state, &format!("No portal named '{name}'.")));
    }
    state.save_portals();
    text::send(sender, state, &format!("&aDeleted portal '&f{name}&a'."));
    Ok(0)
}

fn list(state: &State, sender: &CommandSender) -> Result<i32, CommandError> {
    let portals = state.portals_snapshot();
    if portals.is_empty() {
        text::send(sender, state, "&7No portals are defined.");
        return Ok(0);
    }
    text::send(sender, state, &format!("&6Portals &7({})", portals.len()));
    for (name, portal) in portals {
        text::send(
            sender,
            state,
            &format!(
                "&e{name} &7at {} &8-> &7{}",
                crate::util::format_location(&portal.location),
                crate::util::format_location(&portal.destination)
            ),
        );
    }
    Ok(0)
}

fn warp_destination(state: &State, name: &str) -> Result<Location, CommandError> {
    let name = normalize_key(name).ok_or_else(|| fail(state, "Invalid warp name."))?;
    read(&state.warps)
        .get(&name)
        .map(|warp| warp.location.clone())
        .ok_or_else(|| fail(state, &format!("No warp named '{name}'.")))
}
