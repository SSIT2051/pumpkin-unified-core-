//! `/audit` log viewer.

use std::sync::Arc;

use puc_core::{
    model::paginate,
    time::{format_datetime, format_relative, now_unix},
};
use pumpkin_plugin_api::{
    Context,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs},
};

use crate::{
    commands::{command, handler, register_command},
    state::State,
    text,
    util::{arg_i64, fail},
};

/// Registers the audit viewer.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let page_state = Arc::clone(state);
    let command = command(&["audit"], "Show the recent staff audit log")
        .execute(handler(move |sender, _server, args| {
            show(&page_state, &sender, &args)
        }))
        .then(
            CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(10_000)))).execute(
                handler({
                    let state = Arc::clone(state);
                    move |sender, _server, args| show(&state, &sender, &args)
                }),
            ),
        );
    register_command(context, command, "pumpkin.unified.audit");
    Ok(())
}

fn show(state: &State, sender: &CommandSender, args: &ConsumedArgs) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.audit.enabled {
        return Err(fail(state, "The audit log is disabled."));
    }
    let page = arg_i64(args, "page").unwrap_or(1).max(1) as usize;
    let mut entries = state.audit_snapshot().entries;
    entries.reverse();
    let (page_entries, page, total) = paginate(&entries, page, 10);
    text::send(
        sender,
        state,
        &format!(
            "&6Audit log &7(page {page}/{total}, {} records)",
            entries.len()
        ),
    );
    let now = now_unix();
    for entry in page_entries {
        let location = if entry.world.is_empty() {
            String::new()
        } else {
            format!(
                " &8@ &7{} {:.0},{:.0},{:.0}",
                entry.world, entry.x, entry.y, entry.z
            )
        };
        text::send(
            sender,
            state,
            &format!(
                "&8{} &e{} &f{} &7{}{}",
                format_datetime(entry.at),
                entry.kind,
                entry.actor,
                entry.detail,
                location
            ),
        );
        text::send(
            sender,
            state,
            &format!("&8  {}", format_relative(entry.at, now)),
        );
    }
    Ok(0)
}
