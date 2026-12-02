//! Elevators and command signs driven by right-click block interactions.

use puc_core::{
    model::Location,
    time::{format_duration, now_unix},
};
use pumpkin_plugin_api::{
    Server, block_entity::BlockEntityType, common::BlockPos, events::InteractAction,
    player::Player, server::CommandSender as ServerCommandSender,
};

use crate::{
    audit,
    state::State,
    text,
    util::{location_of, player_uuid, teleport},
};

/// Handles an elevator or command-sign interaction.
///
/// Returns `true` when the interaction was consumed and the original event
/// should be cancelled.
pub fn handle(
    state: &State,
    server: &Server,
    player: &Player,
    action: InteractAction,
    clicked_pos: Option<BlockPos>,
    block: &str,
) -> bool {
    if !matches!(action, InteractAction::RightClickBlock) {
        return false;
    }
    let Some(pos) = clicked_pos else {
        return false;
    };
    let config = state.config().interactive;
    if !config.enabled {
        return false;
    }
    if same_block(block, &config.elevator_block) {
        return elevator(state, server, player, pos);
    }
    if config.command_signs && block.contains("sign") {
        return command_sign(state, server, player, pos, &config.command_sign_prefix);
    }
    false
}

fn same_block(left: &str, right: &str) -> bool {
    let normalize = |value: &str| {
        value
            .trim()
            .strip_prefix("minecraft:")
            .unwrap_or(value.trim())
            .to_ascii_lowercase()
    };
    normalize(left) == normalize(right)
}

fn elevator(state: &State, server: &Server, player: &Player, pos: BlockPos) -> bool {
    if !player.has_permission("pumpkin.unified.elevator") {
        text::send_player_msg(
            player,
            state,
            "&cYou do not have permission to use elevators.",
        );
        return true;
    }
    let config = state.config().interactive;
    let uuid = player_uuid(player);
    let now = now_unix();
    let remaining = state.cooldown_remaining(&uuid, "elevator", now);
    if remaining > 0 {
        text::send_player_msg(
            player,
            state,
            &format!(
                "&7Please wait {} before using the elevator again.",
                format_duration(remaining as u64)
            ),
        );
        return true;
    }
    let world = player.get_world();
    let (x, y, z) = player.get_position();
    let direction = if player.as_entity().is_sneaking() {
        -1
    } else {
        1
    };
    let max_distance = i32::try_from(config.elevator_max_distance).unwrap_or(64);
    let max_y = world.get_top_block_y(pos.x, pos.z);
    let mut destination = None;
    let start = pos.y + direction;
    for offset in 0..=max_distance {
        let y = start + offset * direction;
        if y < world.get_min_y() || y > max_y {
            break;
        }
        let candidate = BlockPos {
            x: pos.x,
            y,
            z: pos.z,
        };
        if same_block(&world.get_block(candidate).name, &config.elevator_block) {
            destination = Some(y);
            break;
        }
    }
    let Some(destination_y) = destination else {
        text::send_player_msg(
            player,
            state,
            "&7No elevator block was found in that direction.",
        );
        return true;
    };
    let target = Location {
        world: world.get_id(),
        x: f64::from(pos.x) + 0.5,
        y: f64::from(destination_y) + 1.0,
        z: f64::from(pos.z) + 0.5,
        yaw: player.get_yaw(),
        pitch: player.get_pitch(),
    };
    if let Err(error) = teleport(state, server, player, &target, true) {
        text::send_player_msg(player, state, &format!("&cElevator failed: {error}"));
        return true;
    }
    state.set_cooldown(&uuid, "elevator", 1, now);
    audit::record(
        state,
        "elevator",
        &player.get_name(),
        &uuid,
        &format!("used elevator at {x:.1},{y:.1},{z:.1}"),
        Some(&location_of(player)),
    );
    true
}

fn command_sign(
    state: &State,
    server: &Server,
    player: &Player,
    pos: BlockPos,
    prefix: &str,
) -> bool {
    if !player.has_permission("pumpkin.unified.sign.use") {
        text::send_player_msg(
            player,
            state,
            "&cYou do not have permission to use command signs.",
        );
        return true;
    }
    let world = player.get_world();
    let Some(BlockEntityType::SignBlockEntity(sign)) = world.get_block_entity(pos) else {
        return false;
    };
    let mut lines = sign.get_front_text().messages;
    if lines.is_empty() {
        lines = sign.get_back_text().messages;
    }
    let Some(marker) = lines.first() else {
        return false;
    };
    if !marker.trim().eq_ignore_ascii_case(prefix) {
        return false;
    }
    let uuid = player_uuid(player);
    let now = now_unix();
    let remaining = state.cooldown_remaining(&uuid, "command_sign", now);
    if remaining > 0 {
        text::send_player_msg(
            player,
            state,
            &format!(
                "&7Please wait {} before using this sign again.",
                format_duration(remaining as u64)
            ),
        );
        return true;
    }
    let commands: Vec<String> = lines
        .into_iter()
        .skip(1)
        .map(|line| line.trim().trim_start_matches('/').to_string())
        .filter(|line| !line.is_empty())
        .take(4)
        .collect();
    if commands.is_empty() {
        text::send_player_msg(player, state, "&7That command sign has no command on it.");
        return true;
    }
    for command in commands {
        let command = command
            .replace("{player}", &player.get_name())
            .replace("{uuid}", &uuid);
        let Some(owned_player) = server.get_player_by_name(&player.get_name()) else {
            text::send_player_msg(
                player,
                state,
                "&cThat command sign could not find your player.",
            );
            return true;
        };
        server.execute_command(&command, ServerCommandSender::Player(owned_player));
    }
    state.set_cooldown(
        &uuid,
        "command_sign",
        state.config().interactive.command_sign_cooldown_seconds,
        now,
    );
    audit::record(
        state,
        "sign_command",
        &player.get_name(),
        &uuid,
        &format!("used command sign at {}, {}, {}", pos.x, pos.y, pos.z),
        Some(&location_of(player)),
    );
    true
}
