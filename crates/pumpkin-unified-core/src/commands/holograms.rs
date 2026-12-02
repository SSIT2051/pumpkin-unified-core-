//! `/hologram` management commands.

use std::sync::Arc;

use puc_core::{
    model::{Hologram, normalize_key},
    time::now_unix,
};
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
};

use crate::{
    audit,
    commands::{command, handler, literal, register_command},
    holograms,
    state::{State, read, write},
    text,
    util::{arg_i64, arg_string, fail, location_of, player_uuid, require_player},
};

/// Registers hologram commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let create_state = Arc::clone(state);
    let add_state = Arc::clone(state);
    let set_state = Arc::clone(state);
    let remove_state = Arc::clone(state);
    let delete_state = Arc::clone(state);
    let list_state = Arc::clone(state);
    let move_state = Arc::clone(state);

    let name = || CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord));
    let body = || CommandNode::argument("text", &ArgumentType::String(StringType::Greedy));
    let index = || CommandNode::argument("line", &ArgumentType::Integer((Some(1), Some(64))));

    let command = command(&["hologram", "holo"], "Manage floating text displays")
        .then(literal("create").then(name().then(body().execute(handler(
            move |sender, server, args| create(&create_state, &sender, &server, &args),
        )))))
        .then(literal("addline").then(name().then(body().execute(handler(
            move |sender, server, args| add_line(&add_state, &sender, &server, &args),
        )))))
        .then(
            literal("setline").then(name().then(index().then(body().execute(handler(
                move |sender, server, args| set_line(&set_state, &sender, &server, &args),
            ))))),
        )
        .then(
            literal("removeline").then(name().then(index().execute(handler(
                move |sender, server, args| remove_line(&remove_state, &sender, &server, &args),
            )))),
        )
        .then(
            literal("delete").then(name().execute(handler(move |sender, server, args| {
                delete(&delete_state, &sender, &server, &args)
            }))),
        )
        .then(
            literal("movehere").then(name().execute(handler(move |sender, server, args| {
                move_here(&move_state, &sender, &server, &args)
            }))),
        )
        .then(
            literal("list").execute(handler(move |sender, _server, _args| {
                list(&list_state, &sender)
            })),
        );
    register_command(context, command, "pumpkin.unified.hologram.admin");
    Ok(())
}

fn create(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.holograms.enabled {
        return Err(fail(state, "Holograms are disabled."));
    }
    let player = require_player(state, sender)?;
    let raw = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /hologram create <name> <text>"))?;
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid hologram name."))?;
    let line = arg_string(args, "text")
        .ok_or_else(|| fail(state, "Usage: /hologram create <name> <text>"))?;
    let mut location = location_of(&player);
    location.y += 2.2;
    let hologram = Hologram {
        name: name.clone(),
        location,
        lines: vec![line],
        created_by: player.get_name(),
        created_at: now_unix(),
        entity_uuid: None,
    };
    {
        let mut holograms = write(&state.holograms);
        if !holograms.contains_key(&name) && holograms.len() >= config.holograms.max_holograms {
            return Err(fail(state, "The hologram limit has been reached."));
        }
        holograms.insert(name.clone(), hologram);
    }
    refresh(state, server, &name);
    state.save_holograms();
    audit::record(
        state,
        "hologram",
        &player.get_name(),
        &player_uuid(&player),
        &format!("created hologram '{name}'"),
        Some(&location_of(&player)),
    );
    text::send_player_msg(&player, state, &format!("&aCreated hologram '&f{name}&a'."));
    Ok(0)
}

fn add_line(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().holograms.enabled {
        return Err(fail(state, "Holograms are disabled."));
    }
    let name = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /hologram addline <name> <text>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid hologram name."))?;
    let line = arg_string(args, "text")
        .ok_or_else(|| fail(state, "Usage: /hologram addline <name> <text>"))?;
    let max_lines = state.config().holograms.max_lines;
    {
        let mut holograms = write(&state.holograms);
        let hologram = holograms
            .get_mut(&name)
            .ok_or_else(|| fail(state, &format!("No hologram named '{name}'.")))?;
        if hologram.lines.len() >= max_lines {
            return Err(fail(
                state,
                &format!("A hologram can have at most {max_lines} lines."),
            ));
        }
        hologram.lines.push(line);
    }
    refresh(state, server, &name);
    state.save_holograms();
    text::send(sender, state, &format!("&aLine added to '&f{name}&a'."));
    Ok(0)
}

fn set_line(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().holograms.enabled {
        return Err(fail(state, "Holograms are disabled."));
    }
    let name = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /hologram setline <name> <line> <text>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid hologram name."))?;
    let line_number = arg_i64(args, "line").ok_or_else(|| fail(state, "Invalid line number."))?;
    let text_value = arg_string(args, "text").ok_or_else(|| fail(state, "Missing line text."))?;
    {
        let mut holograms = write(&state.holograms);
        let hologram = holograms
            .get_mut(&name)
            .ok_or_else(|| fail(state, &format!("No hologram named '{name}'.")))?;
        let index = usize::try_from(line_number.saturating_sub(1))
            .map_err(|_| fail(state, "Invalid line number."))?;
        let line = hologram
            .lines
            .get_mut(index)
            .ok_or_else(|| fail(state, "That line does not exist."))?;
        *line = text_value;
    }
    refresh(state, server, &name);
    state.save_holograms();
    text::send(sender, state, &format!("&aLine updated on '&f{name}&a'."));
    Ok(0)
}

fn remove_line(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().holograms.enabled {
        return Err(fail(state, "Holograms are disabled."));
    }
    let name = arg_string(args, "name")
        .ok_or_else(|| fail(state, "Usage: /hologram removeline <name> <line>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid hologram name."))?;
    let line_number = arg_i64(args, "line").ok_or_else(|| fail(state, "Invalid line number."))?;
    {
        let mut holograms = write(&state.holograms);
        let hologram = holograms
            .get_mut(&name)
            .ok_or_else(|| fail(state, &format!("No hologram named '{name}'.")))?;
        if hologram.lines.len() <= 1 {
            return Err(fail(state, "A hologram needs at least one line."));
        }
        let index = usize::try_from(line_number.saturating_sub(1))
            .map_err(|_| fail(state, "Invalid line number."))?;
        if index >= hologram.lines.len() {
            return Err(fail(state, "That line does not exist."));
        }
        hologram.lines.remove(index);
    }
    refresh(state, server, &name);
    state.save_holograms();
    text::send(sender, state, &format!("&aLine removed from '&f{name}&a'."));
    Ok(0)
}

fn delete(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let name =
        arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /hologram delete <name>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid hologram name."))?;
    let hologram = write(&state.holograms)
        .remove(&name)
        .ok_or_else(|| fail(state, &format!("No hologram named '{name}'.")))?;
    holograms::remove_entity(server, hologram.entity_uuid.as_deref());
    state.save_holograms();
    text::send(sender, state, &format!("&aDeleted hologram '&f{name}&a'."));
    Ok(0)
}

fn move_here(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    if !state.config().holograms.enabled {
        return Err(fail(state, "Holograms are disabled."));
    }
    let player = require_player(state, sender)?;
    let name =
        arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /hologram movehere <name>"))?;
    let name = normalize_key(&name).ok_or_else(|| fail(state, "Invalid hologram name."))?;
    {
        let mut holograms = write(&state.holograms);
        let hologram = holograms
            .get_mut(&name)
            .ok_or_else(|| fail(state, &format!("No hologram named '{name}'.")))?;
        hologram.location = location_of(&player);
        hologram.location.y += 2.2;
    }
    refresh(state, server, &name);
    state.save_holograms();
    text::send_player_msg(&player, state, &format!("&aMoved hologram '&f{name}&a'."));
    Ok(0)
}

fn list(state: &State, sender: &CommandSender) -> Result<i32, CommandError> {
    let holograms = state.holograms_snapshot();
    if holograms.is_empty() {
        text::send(sender, state, "&7No holograms are defined.");
        return Ok(0);
    }
    text::send(
        sender,
        state,
        &format!("&6Holograms &7({})", holograms.len()),
    );
    for (name, hologram) in holograms {
        text::send(
            sender,
            state,
            &format!(
                "&e{name} &7- {} line(s) at {}",
                hologram.lines.len(),
                crate::util::format_location(&hologram.location)
            ),
        );
    }
    Ok(0)
}

fn refresh(state: &State, server: &Server, name: &str) {
    let Some(hologram) = read(&state.holograms).get(name).cloned() else {
        return;
    };
    holograms::remove_entity(server, hologram.entity_uuid.as_deref());
    match holograms::spawn(state, server, &hologram) {
        Ok(uuid) => {
            if let Some(stored) = write(&state.holograms).get_mut(name) {
                stored.entity_uuid = Some(uuid);
            }
        }
        Err(error) => tracing::warn!("could not spawn hologram '{name}': {error}"),
    }
}
