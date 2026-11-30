//! Tab list header and footer rendering.

use pumpkin_plugin_api::{Server, player::Player};

use crate::{
    state::{State, read},
    text::{parse, replace},
};

/// Updates one player's tab list header and footer.
pub fn update_player(state: &State, server: &Server, player: &Player) {
    let config = state.config();
    if !config.tab.enabled {
        return;
    }
    let online = server.get_player_count().to_string();
    let max = server.get_max_players().to_string();
    let tps = format!("{:.1}", server.get_tps());
    let ping = player.get_ping().to_string();
    let name = player.get_name();
    let uuid = player.get_id().to_string();
    let mut playtime = state
        .profile(&uuid)
        .map_or(0, |profile| profile.playtime_seconds);
    if let Some(started) = state
        .sessions
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&uuid)
        .copied()
    {
        playtime = playtime.saturating_add(
            u64::try_from(puc_core::time::now_unix().saturating_sub(started).max(0)).unwrap_or(0),
        );
    }
    let playtime = puc_core::time::format_duration(playtime);
    let group = read(&state.perms).primary_group(&uuid).unwrap_or_default();
    let pairs = [
        ("online", online.as_str()),
        ("max", max.as_str()),
        ("tps", tps.as_str()),
        ("ping", ping.as_str()),
        ("player", name.as_str()),
        ("playtime", playtime.as_str()),
        ("group", group.as_str()),
    ];
    let header = parse(&replace(&config.tab.header, &pairs));
    let footer = parse(&replace(&config.tab.footer, &pairs));
    player.set_tab_list_header_footer(header, footer);
}

/// Updates every online player's tab list.
pub fn update_all(state: &State, server: &Server) {
    if !state.config().tab.enabled {
        return;
    }
    for player in server.get_all_players() {
        update_player(state, server, &player);
    }
}
