//! Gameplay event handlers.

use std::sync::Arc;

use puc_core::time::now_unix;
use pumpkin_plugin_api::{
    Context, Server,
    events::{
        BlockBreakEvent, BlockPlaceEvent, EventData, EventHandler, EventPriority, FromIntoEvent,
        InteractAction, PlayerChatEvent, PlayerCommandPreprocessEvent, PlayerInteractEvent,
        PlayerJoinEvent, PlayerLeaveEvent,
    },
    events_wit::{Event, EventType, PlayerDeathEventData},
};

use crate::{
    audit, interactive,
    permissions::PermissionHandler,
    portals,
    state::{State, read, write},
    tab,
    text::{self, escape_codes, parse, replace},
    util::{location_of, player_uuid},
};

/// Registers every event handler.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    context
        .register_event_handler(
            JoinHandler {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            MuteCommandGuard {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            LeaveHandler {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            ChatHandler {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            PermissionHandler {
                state: Arc::clone(state),
            },
            EventPriority::Highest,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            DeathHandler {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            BuildProtection {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            PlaceProtection {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    context
        .register_event_handler(
            InteractHandler {
                state: Arc::clone(state),
            },
            EventPriority::Normal,
            true,
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn mark_activity(state: &State, server: &Server, player: &pumpkin_plugin_api::player::Player) {
    let uuid = player_uuid(player);
    let now = now_unix();
    write(&state.runtime)
        .last_activity
        .insert(uuid.clone(), now);
    if state.is_afk(&uuid) {
        state.set_afk(&uuid, false, now);
        if state.config().afk.broadcast {
            text::broadcast_msg(
                server,
                state,
                &format!("&e{} &7is no longer AFK.", player.get_name()),
            );
        }
    }
}

struct JoinHandler {
    state: Arc<State>,
}

impl EventHandler<PlayerJoinEvent> for JoinHandler {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerJoinEvent>,
    ) -> EventData<PlayerJoinEvent> {
        let player = &event.player;
        let uuid = player_uuid(player);
        let name = player.get_name();
        let now = now_unix();
        let ip = player.get_ip();
        let config = self.state.config();

        self.state.ensure_profile(&uuid, &name);
        self.state.mutate_profile(&uuid, |profile| {
            profile.record_join(&name, now);
            profile.record_ip(&ip, now, config.storage.max_ip_history);
            profile.prune_cooldowns(now);
            if config.moderation.warn_expire_days > 0 {
                let cutoff = now.saturating_sub(
                    i64::try_from(config.moderation.warn_expire_days)
                        .unwrap_or(i64::MAX)
                        .saturating_mul(86_400),
                );
                profile.prune_warnings(cutoff);
            }
        });
        self.state
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(uuid.clone(), now);

        let vanished = read(&self.state.runtime).vanished.clone();
        if vanished.contains(&uuid) {
            event.join_message = parse("");
        } else if !config.general.join_message.is_empty() {
            let online = server.get_player_count().to_string();
            let max = server.get_max_players().to_string();
            event.join_message = parse(&replace(
                &config.general.join_message,
                &[
                    ("player", name.as_str()),
                    ("online", online.as_str()),
                    ("max", max.as_str()),
                ],
            ));
        }

        tab::update_player(&self.state, &server, player);
        if vanished.contains(&uuid) {
            player.set_tab_list_listed(false);
        }
        let can_see = player.has_permission("pumpkin.unified.vanish.see");
        for other in server.get_all_players() {
            let other_uuid = player_uuid(&other);
            if other_uuid == uuid {
                continue;
            }
            let other_vanished = vanished.contains(&other_uuid);
            let other_can_see = other.has_permission("pumpkin.unified.vanish.see");
            if vanished.contains(&uuid)
                && !other_can_see
                && let Some(handle) = server.get_player_by_name(&name)
            {
                other.hide_player(handle);
            }
            if other_vanished {
                if can_see {
                    player.show_player(other);
                } else {
                    player.hide_player(other);
                }
            }
        }
        if config.audit.log_joins {
            audit::record(
                &self.state,
                "join",
                &name,
                &uuid,
                &format!("joined from {}", player.get_ip()),
                Some(&location_of(player)),
            );
        }
        tracing::info!("{name} joined ({})", player.get_ip());
        event
    }
}

struct MuteCommandGuard {
    state: Arc<State>,
}

impl EventHandler<PlayerCommandPreprocessEvent> for MuteCommandGuard {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerCommandPreprocessEvent>,
    ) -> EventData<PlayerCommandPreprocessEvent> {
        let config = self.state.config();
        let uuid = player_uuid(&event.player);
        let now = now_unix();
        write(&self.state.runtime)
            .last_activity
            .insert(uuid.clone(), now);
        let command = event
            .command
            .trim_start()
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if config.audit.log_commands {
            audit::record(
                &self.state,
                "command",
                &event.player.get_name(),
                &uuid,
                event.command.trim(),
                Some(&location_of(&event.player)),
            );
        }
        if command != "afk" && self.state.is_afk(&uuid) {
            self.state.set_afk(&uuid, false, now);
            if config.afk.broadcast {
                text::broadcast_msg(
                    &server,
                    &self.state,
                    &format!("&e{} &7is no longer AFK.", event.player.get_name()),
                );
            }
        }
        if !config.moderation.mute_blocks_commands {
            return event;
        }
        if !self
            .state
            .profile(&uuid)
            .is_some_and(|profile| profile.is_muted(now))
        {
            return event;
        }
        const ALLOWED: &[&str] = &[
            "help", "rules", "motd", "ping", "afk", "list", "puc", "login", "register",
        ];
        if !ALLOWED.contains(&command.as_str()) {
            event.cancelled = true;
            text::send_player_msg(
                &event.player,
                &self.state,
                "&cYou are muted and cannot use commands.",
            );
        }
        event
    }
}

struct LeaveHandler {
    state: Arc<State>,
}

impl EventHandler<PlayerLeaveEvent> for LeaveHandler {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerLeaveEvent>,
    ) -> EventData<PlayerLeaveEvent> {
        let player = &event.player;
        let uuid = player_uuid(player);
        let name = player.get_name();
        let now = now_unix();
        let was_vanished = read(&self.state.runtime).vanished.contains(&uuid);
        let was_flying = read(&self.state.runtime).flying.contains(&uuid);
        if was_flying
            && !matches!(
                player.get_gamemode(),
                pumpkin_plugin_api::player::GameMode::Creative
                    | pumpkin_plugin_api::player::GameMode::Spectator
            )
        {
            player.set_flying(false);
            player.set_allow_flight(false);
        }
        let session = self
            .state
            .sessions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&uuid)
            .unwrap_or(now);
        self.state.mutate_profile(&uuid, |profile| {
            profile.record_leave(session, now);
            profile.last_seen = now;
        });

        {
            let mut runtime = write(&self.state.runtime);
            runtime.god.remove(&uuid);
            runtime.vanished.remove(&uuid);
            runtime.flying.remove(&uuid);
            runtime.afk_since.remove(&uuid);
            runtime.last_positions.remove(&uuid);
            runtime.last_activity.remove(&uuid);
            runtime.cooldowns.remove(&uuid);
        }
        {
            let mut chat = self
                .state
                .chat
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            chat.reply.remove(&uuid);
            chat.reply
                .retain(|_, target| !target.eq_ignore_ascii_case(&name));
        }
        {
            let mut tpa = self
                .state
                .tpa
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            tpa.requests
                .retain(|request| request.from != uuid && request.to != uuid);
            tpa.disabled.remove(&uuid);
        }

        let config = self.state.config();
        if config.audit.log_joins {
            audit::record(
                &self.state,
                "leave",
                &name,
                &uuid,
                "left the server",
                Some(&location_of(player)),
            );
        }
        if was_vanished {
            event.leave_message = parse("");
        } else if !config.general.leave_message.is_empty() {
            event.leave_message = parse(&replace(
                &config.general.leave_message,
                &[("player", name.as_str())],
            ));
        }
        tracing::info!("{name} left");
        event
    }
}

struct ChatHandler {
    state: Arc<State>,
}

impl EventHandler<PlayerChatEvent> for ChatHandler {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerChatEvent>,
    ) -> EventData<PlayerChatEvent> {
        let player = &event.player;
        let uuid = player_uuid(player);
        let now = now_unix();
        let config = self.state.config();

        if let Some(profile) = self.state.profile(&uuid)
            && profile.is_muted(now)
        {
            event.cancelled = true;
            player.send_system_message(
                text::msg(&self.state, "You are muted and cannot chat."),
                false,
            );
            return event;
        }

        if !config.chat.enabled {
            return event;
        }
        mark_activity(&self.state, &server, player);
        if event.message.chars().count() > config.chat.max_length {
            event.cancelled = true;
            player.send_system_message(
                text::msg(
                    &self.state,
                    &format!(
                        "That message is longer than {} characters.",
                        config.chat.max_length
                    ),
                ),
                false,
            );
            return event;
        }

        let bypass = player.has_permission("pumpkin.unified.chat.bypass");
        if !bypass && !config.chat.blocked_words.is_empty() {
            event.message = censor(&event.message, &config.chat.blocked_words);
        }

        if config.chat.format.is_empty() || !config.chat.override_vanilla {
            return event;
        }

        let name = player.get_name();
        let group = self.state.primary_group(&uuid);
        let (prefix, suffix) = {
            let perms = read(&self.state.perms);
            (perms.resolve_prefix(&uuid), perms.resolve_suffix(&uuid))
        };
        let can_colour = player.has_permission("pumpkin.unified.chat.color");
        let message = if can_colour {
            event.message.clone()
        } else {
            escape_codes(&event.message)
        };
        let online = server.get_player_count().to_string();
        let max = server.get_max_players().to_string();
        let world = player.get_world().get_id();
        let formatted = replace(
            &config.chat.format,
            &[
                ("name", name.as_str()),
                ("display", name.as_str()),
                ("group", group.as_str()),
                ("prefix", prefix.as_str()),
                ("suffix", suffix.as_str()),
                ("message", message.as_str()),
                ("world", world.as_str()),
                ("online", online.as_str()),
                ("max", max.as_str()),
            ],
        );
        event.cancelled = true;

        let origin = location_of(player);
        let recipients = if event.recipients.is_empty() {
            server.get_all_players()
        } else {
            std::mem::take(&mut event.recipients)
        };
        for recipient in recipients {
            if config.chat.local_range > 0.0 {
                let distance = location_of(&recipient)
                    .distance_squared(&origin)
                    .map_or(f64::MAX, f64::sqrt);
                if distance > config.chat.local_range
                    && player_uuid(&recipient) != player_uuid(player)
                {
                    continue;
                }
            }
            recipient.send_system_message(parse(&formatted), false);
        }
        event
    }
}

fn censor(input: &str, words: &[String]) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut index = 0;
    while index < chars.len() {
        let matched = words.iter().find_map(|word| {
            let mut length = 0;
            for (offset, expected) in word.chars().enumerate() {
                let actual = chars.get(index + offset)?;
                if !actual.eq_ignore_ascii_case(&expected) {
                    return None;
                }
                length = offset + 1;
            }
            (length > 0).then_some(length)
        });
        if let Some(length) = matched {
            out.push_str("***");
            index += length;
        } else {
            out.push(chars[index]);
            index += 1;
        }
    }
    out
}

/// The API does not expose a marker for this event yet, so the plugin declares one.
struct PlayerDeath;

impl FromIntoEvent for PlayerDeath {
    const EVENT_TYPE: EventType = EventType::PlayerDeathEvent;
    type Data = PlayerDeathEventData;

    #[expect(clippy::panic, reason = "the host only sends the matching variant")]
    fn data_from_event(event: Event) -> Self::Data {
        match event {
            Event::PlayerDeathEvent(data) => data,
            _ => panic!("unexpected event"),
        }
    }

    fn data_into_event(data: Self::Data) -> Event {
        Event::PlayerDeathEvent(data)
    }
}

struct DeathHandler {
    state: Arc<State>,
}

impl EventHandler<PlayerDeath> for DeathHandler {
    fn handle(&self, _server: Server, mut event: EventData<PlayerDeath>) -> EventData<PlayerDeath> {
        let config = self.state.config();
        if config.moderation.keep_inventory_on_death {
            event.keep_inventory = true;
        }
        if config.general.back_on_death {
            let location = location_of(&event.player);
            let uuid = player_uuid(&event.player);
            self.state.mutate_profile(&uuid, |profile| {
                profile.death_location = Some(location);
            });
        }
        event
    }
}

struct BuildProtection {
    state: Arc<State>,
}

impl EventHandler<BlockBreakEvent> for BuildProtection {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<BlockBreakEvent>,
    ) -> EventData<BlockBreakEvent> {
        if let Some(player) = &event.player {
            mark_activity(&self.state, &server, player);
        }
        let config = self.state.config();
        if config.audit.log_blocks
            && let Some(player) = &event.player
        {
            audit::record(
                &self.state,
                "block_break",
                &player.get_name(),
                &player_uuid(player),
                &format!(
                    "broke {} at {}, {}, {}",
                    event.block, event.block_pos.x, event.block_pos.y, event.block_pos.z
                ),
                Some(&location_of(player)),
            );
        }
        if !config.protection.enabled {
            return event;
        }
        if let Some(player) = &event.player
            && !player.has_permission(&config.protection.build_permission)
        {
            event.cancelled = true;
        }
        event
    }
}

struct PlaceProtection {
    state: Arc<State>,
}

impl EventHandler<BlockPlaceEvent> for PlaceProtection {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<BlockPlaceEvent>,
    ) -> EventData<BlockPlaceEvent> {
        mark_activity(&self.state, &server, &event.player);
        let config = self.state.config();
        if config.audit.log_blocks {
            audit::record(
                &self.state,
                "block_place",
                &event.player.get_name(),
                &player_uuid(&event.player),
                &format!(
                    "placed {} at {}, {}, {}",
                    event.block_placed, event.block_pos.x, event.block_pos.y, event.block_pos.z
                ),
                Some(&location_of(&event.player)),
            );
        }
        if config.protection.enabled
            && !event
                .player
                .has_permission(&config.protection.build_permission)
        {
            event.cancelled = true;
        }
        event
    }
}

struct InteractHandler {
    state: Arc<State>,
}

impl EventHandler<PlayerInteractEvent> for InteractHandler {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerInteractEvent>,
    ) -> EventData<PlayerInteractEvent> {
        if !matches!(event.action, InteractAction::RightClickBlock) {
            return event;
        }
        mark_activity(&self.state, &server, &event.player);
        let Some(pos) = event.clicked_pos else {
            return event;
        };
        let world = event.player.get_world().get_id();
        if let Some(portal) = portals::at(&self.state, &world, pos.x, pos.y, pos.z) {
            event.cancelled = true;
            portals::use_portal(&self.state, &server, &event.player, &portal);
            return event;
        }
        if interactive::handle(
            &self.state,
            &server,
            &event.player,
            event.action,
            Some(pos),
            &event.block,
        ) {
            event.cancelled = true;
        }
        event
    }
}
