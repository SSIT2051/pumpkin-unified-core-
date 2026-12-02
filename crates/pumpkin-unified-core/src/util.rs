//! Shared helpers for command handlers.

use puc_core::{
    model::{GameMode as CoreGameMode, Location, PlayerProfile},
    time::now_unix,
};
use pumpkin_plugin_api::{
    Server,
    command::{Arg, CommandError, CommandSender, ConsumedArgs},
    command_wit::Number,
    common::GameMode,
    player::{BanPlayerOptions, JavaKickOptions, Player},
    uuid,
};

use crate::{
    state::{State, write},
    text::{msg, parse},
};

/// Returns a player's UUID as a canonical string.
#[must_use]
pub fn player_uuid(player: &Player) -> String {
    player.get_id().to_string()
}

/// Returns a player's current location.
#[must_use]
pub fn location_of(player: &Player) -> Location {
    let (x, y, z) = player.get_position();
    Location {
        world: player.get_world().get_id(),
        x,
        y,
        z,
        yaw: player.get_yaw(),
        pitch: player.get_pitch(),
    }
}

/// Formats a location for chat.
#[must_use]
pub fn format_location(location: &Location) -> String {
    format!(
        "{:.1}, {:.1}, {:.1} in {}",
        location.x, location.y, location.z, location.world
    )
}

/// Finds an online player by exact or case-insensitive name.
#[must_use]
pub fn find_player(server: &Server, name: &str) -> Option<Player> {
    if let Some(player) = server.get_player_by_name(name) {
        return Some(player);
    }
    server
        .get_all_players()
        .into_iter()
        .find(|player| player.get_name().eq_ignore_ascii_case(name))
}

/// Resolves an online player by UUID.
#[must_use]
pub fn find_player_by_uuid(server: &Server, uuid: &str) -> Option<Player> {
    server
        .get_all_players()
        .into_iter()
        .find(|player| player_uuid(player) == uuid)
}

/// Resolves an online player or a known offline profile by name.
#[must_use]
pub fn resolve_profile(state: &State, name: &str) -> Option<PlayerProfile> {
    state.profile_by_name(name).or_else(|| {
        crate::state::read(&state.profiles)
            .values()
            .find(|profile| profile.name.eq_ignore_ascii_case(name))
            .cloned()
    })
}

/// Teleports a player, optionally recording the previous location for `/back`.
pub fn teleport(
    state: &State,
    server: &Server,
    player: &Player,
    destination: &Location,
    remember: bool,
) -> Result<(), String> {
    if !destination.is_valid() {
        return Err("the destination is not valid".to_string());
    }
    let world = if destination.world == player.get_world().get_id() {
        player.get_world()
    } else {
        server
            .get_world_by_name(&destination.world)
            .ok_or_else(|| format!("world '{}' is not loaded", destination.world))?
    };
    let previous = if remember && state.config().general.back_on_teleport {
        Some(location_of(player))
    } else {
        None
    };
    player.teleport(
        (destination.x, destination.y, destination.z),
        Some(destination.yaw),
        Some(destination.pitch),
        world,
    );
    if let Some(previous) = previous {
        let uuid = player_uuid(player);
        state.mutate_profile(&uuid, |profile| {
            profile.last_location = Some(previous);
        });
    }
    let now = now_unix();
    state.set_afk(&player_uuid(player), false, now);
    write(&state.runtime)
        .last_activity
        .insert(player_uuid(player), now);
    Ok(())
}

/// Builds a command failure that is shown to the sender.
#[must_use]
pub fn fail(state: &State, message: &str) -> CommandError {
    CommandError::CommandFailed(msg(state, message))
}

/// Requires the sender to hold a permission node.
pub fn require_permission(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    node: &str,
) -> Result<(), CommandError> {
    if sender.has_permission(server, node) {
        Ok(())
    } else {
        Err(fail(state, "You do not have permission to do that."))
    }
}

/// Returns the sender as a player or a friendly error.
pub fn require_player(state: &State, sender: &CommandSender) -> Result<Player, CommandError> {
    sender
        .as_player()
        .ok_or_else(|| fail(state, "Only players can use this command."))
}

/// Returns a string argument, treating an absent argument as `None`.
#[must_use]
pub fn arg_string(args: &ConsumedArgs, key: &str) -> Option<String> {
    let value = match args.get_value(key) {
        Arg::Simple(value)
        | Arg::Msg(value)
        | Arg::Item(value)
        | Arg::ItemPredicate(value)
        | Arg::ResourceLocation(value)
        | Arg::Block(value)
        | Arg::BlockPredicate(value)
        | Arg::Particle(value)
        | Arg::DamageType(value)
        | Arg::Effect(value)
        | Arg::Enchantment(value)
        | Arg::Advancement(value) => value,
        _ => return None,
    };
    let value = value.trim().to_string();
    (!value.is_empty()).then_some(value)
}

/// Returns a string argument or `default`.
#[must_use]
pub fn arg_string_or(args: &ConsumedArgs, key: &str, default: &str) -> String {
    arg_string(args, key).unwrap_or_else(|| default.to_string())
}

/// Returns an integer argument.
#[must_use]
pub fn arg_i64(args: &ConsumedArgs, key: &str) -> Option<i64> {
    match args.get_value(key) {
        Arg::Num(Ok(Number::Int32(value))) => Some(i64::from(value)),
        Arg::Num(Ok(Number::Int64(value))) => Some(value),
        Arg::Num(Ok(Number::Float32(value))) => {
            value.is_finite().then_some(i64::from(value as i32))
        }
        Arg::Num(Ok(Number::Float64(value))) => value.is_finite().then_some(value as i64),
        Arg::Time(value) => Some(i64::from(value)),
        _ => arg_string(args, key).and_then(|value| puc_core::args::parse_i64(&value)),
    }
}

/// Returns a floating-point argument.
#[must_use]
pub fn arg_f64(args: &ConsumedArgs, key: &str) -> Option<f64> {
    match args.get_value(key) {
        Arg::Num(Ok(Number::Float64(value))) => value.is_finite().then_some(value),
        Arg::Num(Ok(Number::Float32(value))) => value.is_finite().then_some(f64::from(value)),
        Arg::Num(Ok(Number::Int32(value))) => Some(f64::from(value)),
        Arg::Num(Ok(Number::Int64(value))) => Some(value as f64),
        _ => arg_string(args, key).and_then(|value| puc_core::args::parse_f64(&value)),
    }
}

/// Returns a game mode argument.
#[must_use]
pub fn arg_gamemode(args: &ConsumedArgs, key: &str) -> Option<CoreGameMode> {
    match args.get_value(key) {
        Arg::Gamemode(mode) => Some(from_wit_gamemode(mode)),
        _ => arg_string(args, key).and_then(|value| CoreGameMode::parse(&value)),
    }
}

/// Returns the first player from a player-selector argument.
#[must_use]
pub fn arg_player(args: &ConsumedArgs, key: &str) -> Option<Player> {
    match args.get_value(key) {
        Arg::Players(players) => players.into_iter().next(),
        _ => None,
    }
}

/// Converts a core game mode to the host enum.
#[must_use]
pub const fn to_wit_gamemode(mode: CoreGameMode) -> GameMode {
    match mode {
        CoreGameMode::Survival => GameMode::Survival,
        CoreGameMode::Creative => GameMode::Creative,
        CoreGameMode::Adventure => GameMode::Adventure,
        CoreGameMode::Spectator => GameMode::Spectator,
    }
}

/// Converts a host game mode to the core enum.
#[must_use]
pub const fn from_wit_gamemode(mode: GameMode) -> CoreGameMode {
    match mode {
        GameMode::Survival => CoreGameMode::Survival,
        GameMode::Creative => CoreGameMode::Creative,
        GameMode::Adventure => CoreGameMode::Adventure,
        GameMode::Spectator => CoreGameMode::Spectator,
    }
}

/// Formats a balance using the configured symbol and template.
#[must_use]
pub fn format_money(state: &State, cents: i64) -> String {
    let economy = state.config().economy;
    puc_core::economy::Money::from_cents(cents).format(
        &economy.currency_symbol,
        &economy.currency_format,
        economy.decimals,
    )
}

/// Kicks a player on the edition they connected with.
pub fn kick_player(player: &Player, reason: &str) {
    if let Some(java) = player.as_java() {
        java.kick(JavaKickOptions::new(parse(reason)));
    } else if let Some(bedrock) = player.as_bedrock() {
        bedrock.kick(&pumpkin_plugin_api::player::BedrockKickOptions::new(
            pumpkin_plugin_api::player::BedrockDisconnectReason::Kicked,
            reason,
        ));
    }
}

/// Bans a player by UUID and name.
pub fn ban_player(
    server: &Server,
    profile: &PlayerProfile,
    reason: Option<&str>,
    duration_seconds: Option<u64>,
) -> Result<(), String> {
    let id = uuid::parse(&profile.uuid).ok_or_else(|| "invalid player UUID".to_string())?;
    let reason = reason
        .map(|reason| puc_core::args::truncate(reason, 256))
        .map(|reason| parse(&reason));
    let options = match duration_seconds {
        Some(seconds) => BanPlayerOptions::temporary(reason, seconds),
        None => BanPlayerOptions::new(reason),
    };
    server
        .get_ban_manager()
        .ban_player(&profile.name, id, options);
    Ok(())
}

/// Removes a player ban.
#[must_use]
pub fn unban_player(server: &Server, uuid_string: &str) -> bool {
    uuid::parse(uuid_string).is_some_and(|id| server.get_ban_manager().unban_player(id))
}
