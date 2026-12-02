//! Right-click block portals.

use puc_core::{
    model::Portal,
    time::{format_duration, now_unix},
};
use pumpkin_plugin_api::{Server, player::Player};

use crate::{
    audit,
    state::{State, read},
    text,
    util::{player_uuid, teleport},
};

/// Returns the portal whose trigger block is at the clicked position.
#[must_use]
pub fn at(state: &State, world: &str, x: i32, y: i32, z: i32) -> Option<Portal> {
    if !state.config().portals.enabled {
        return None;
    }
    read(&state.portals)
        .values()
        .find(|portal| {
            portal.location.world == world
                && portal.location.x.floor() as i32 == x
                && portal.location.y.floor() as i32 == y
                && portal.location.z.floor() as i32 == z
        })
        .cloned()
}

/// Handles a right-click on a portal block.
pub fn use_portal(state: &State, server: &Server, player: &Player, portal: &Portal) {
    let config = state.config();
    if !config.portals.enabled {
        return;
    }
    if !player.has_permission("pumpkin.unified.portal.use") {
        text::send_player_msg(
            player,
            state,
            "&cYou do not have permission to use portals.",
        );
        return;
    }
    if let Some(node) = &portal.permission
        && !player.has_permission(node)
    {
        text::send_player_msg(
            player,
            state,
            "&cYou do not have permission to use that portal.",
        );
        return;
    }
    let uuid = player_uuid(player);
    let now = now_unix();
    let remaining = state.cooldown_remaining(&uuid, "portal", now);
    if remaining > 0 {
        text::send_player_msg(
            player,
            state,
            &format!(
                "&7Please wait {} before using a portal again.",
                format_duration(remaining as u64)
            ),
        );
        return;
    }
    if let Err(error) = teleport(state, server, player, &portal.destination, true) {
        text::send_player_msg(player, state, &format!("&cPortal failed: {error}"));
        return;
    }
    state.set_cooldown(&uuid, "portal", config.portals.cooldown_seconds, now);
    audit::record(
        state,
        "portal",
        &player.get_name(),
        &uuid,
        &format!("used portal '{}'", portal.name),
        Some(&portal.location),
    );
    text::send_player_msg(
        player,
        state,
        &format!("&aEntered portal &f{}&a.", portal.name),
    );
}
