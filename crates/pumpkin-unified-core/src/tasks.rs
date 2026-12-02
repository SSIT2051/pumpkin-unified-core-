//! Repeating server tasks: tab list, announcements, autosave, AFK and commands.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use puc_core::time::now_unix;
use pumpkin_plugin_api::{
    Context, Server, scheduler::SchedulerExt, server::CommandSender as ServerCommandSender,
};

use crate::{
    state::{State, read, write},
    tab, text,
    util::{kick_player, player_uuid},
};

const TICKS_PER_SECOND: u64 = 20;

/// Cancels every task registered by this plugin instance.
pub fn cancel_all(state: &State) {
    for id in state.take_tasks() {
        pumpkin_plugin_api::scheduler::cancel_task(id);
    }
}

fn repeating<F>(context: &Context, state: &State, delay: u64, period: u64, handler: F)
where
    F: Fn(Server) + Send + Sync + 'static,
{
    let id = context.schedule_repeating_task(delay, period, handler);
    state.track_task(id);
}

fn delayed<F>(context: &Context, state: &State, delay: u64, handler: F)
where
    F: Fn(Server) + Send + Sync + 'static,
{
    let id = context.schedule_delayed_task(delay, handler);
    state.track_task(id);
}

/// Cancels and re-registers every task from the current configuration.
pub fn reload(state: &Arc<State>) {
    state.with_context(|context| {
        cancel_all(state);
        register(context, state);
    });
}

/// Registers every repeating task.
pub fn register(context: &Context, state: &Arc<State>) {
    let config = state.config();
    if config.tab.enabled {
        let state = Arc::clone(state);
        let task_state = Arc::clone(&state);
        let seconds = config.tab.update_seconds.max(1);
        repeating(
            context,
            &state,
            20,
            seconds * TICKS_PER_SECOND,
            move |server| {
                tab::update_all(&task_state, &server);
            },
        );
    }

    let state_for_save = Arc::clone(state);
    let seconds = config.storage.autosave_seconds.max(30);
    repeating(
        context,
        state,
        20 * TICKS_PER_SECOND,
        seconds * TICKS_PER_SECOND,
        move |_server| {
            state_for_save.save_all_profiles();
            state_for_save.save_audit();
        },
    );

    if config.scheduler.enabled && !config.scheduler.announcements.is_empty() {
        let state = Arc::clone(state);
        let task_state = Arc::clone(&state);
        let index = Arc::new(AtomicUsize::new(0));
        let seconds = config.scheduler.announcement_interval_seconds.max(10);
        repeating(
            context,
            &state,
            seconds * TICKS_PER_SECOND,
            seconds * TICKS_PER_SECOND,
            move |server| {
                let config = task_state.config();
                if !config.scheduler.enabled || config.scheduler.announcements.is_empty() {
                    return;
                }
                let position =
                    index.fetch_add(1, Ordering::Relaxed) % config.scheduler.announcements.len();
                let message = &config.scheduler.announcements[position];
                text::broadcast_msg(&server, &task_state, message);
            },
        );
    }

    if config.scheduler.enabled {
        for task in &config.scheduler.tasks {
            if task.command.is_empty() {
                continue;
            }
            let command = task.command.clone();
            let name = task.name.clone();
            if task.run_immediately {
                let command = command.clone();
                let name = name.clone();
                let state = Arc::clone(state);
                let task_state = Arc::clone(&state);
                delayed(context, &state, 20, move |server| {
                    if task_is_active(&task_state, &name, &command) {
                        run_command(&server, &command);
                    }
                });
            }
            let state = Arc::clone(state);
            let task_state = Arc::clone(&state);
            repeating(
                context,
                &state,
                task.interval_seconds.max(10) * TICKS_PER_SECOND,
                task.interval_seconds.max(10) * TICKS_PER_SECOND,
                move |server| {
                    if !task_is_active(&task_state, &name, &command) {
                        return;
                    }
                    tracing::debug!("scheduled task '{name}'");
                    run_command(&server, &command);
                },
            );
        }
    }

    if config.afk.enabled {
        let state = Arc::clone(state);
        let task_state = Arc::clone(&state);
        repeating(
            context,
            &state,
            20 * TICKS_PER_SECOND,
            10 * TICKS_PER_SECOND,
            move |server| {
                check_afk(&task_state, &server);
            },
        );
    }
}

fn task_is_active(state: &State, name: &str, command: &str) -> bool {
    let config = state.config();
    config.scheduler.enabled
        && config
            .scheduler
            .tasks
            .iter()
            .any(|task| task.name == name && task.command == command)
}

fn run_command(server: &Server, command: &str) {
    let command = command.trim().trim_start_matches('/');
    if command.is_empty() {
        return;
    }
    server.execute_command(command, ServerCommandSender::Console);
}

fn check_afk(state: &State, server: &Server) {
    let config = state.config();
    if !config.afk.enabled {
        return;
    }
    let now = now_unix();
    let timeout = i64::try_from(config.afk.timeout_seconds).unwrap_or(i64::MAX);
    let kick_after = i64::try_from(config.afk.kick_after_seconds).unwrap_or(0);

    for player in server.get_all_players() {
        let uuid = player_uuid(&player);
        let position = player.get_position();
        let name = player.get_name();
        let (moved, was_afk, afk_since) = {
            let mut runtime = write(&state.runtime);
            let previous = runtime.last_positions.insert(uuid.clone(), position);
            let moved = previous.is_none_or(|(x, y, z)| {
                (x - position.0).abs() > 0.1
                    || (y - position.1).abs() > 0.1
                    || (z - position.2).abs() > 0.1
            });
            if moved {
                runtime.last_activity.insert(uuid.clone(), now);
            } else {
                runtime.last_activity.entry(uuid.clone()).or_insert(now);
            }
            let was_afk = runtime.afk_since.contains_key(&uuid);
            let since = runtime.afk_since.get(&uuid).copied();
            (moved, was_afk, since)
        };

        if moved {
            if was_afk {
                state.set_afk(&uuid, false, now);
                if config.afk.broadcast {
                    text::broadcast_msg(server, state, &format!("&e{name} &7is no longer AFK."));
                }
            }
            continue;
        }

        let idle = now
            - read(&state.runtime)
                .last_activity
                .get(&uuid)
                .copied()
                .unwrap_or(now);
        if !was_afk && idle >= timeout {
            state.set_afk(&uuid, true, now);
            if config.afk.broadcast {
                text::broadcast_msg(server, state, &format!("&e{name} &7is now AFK."));
            }
        }
        if kick_after > 0 && was_afk && afk_since.is_some_and(|since| now - since >= kick_after) {
            kick_player(&player, "&cKicked for being AFK.");
        }
    }
}
