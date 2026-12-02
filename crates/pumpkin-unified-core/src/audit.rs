//! Audit log helpers shared by commands and event handlers.

use puc_core::{
    args::truncate,
    model::{AuditEntry, Location},
    time::now_unix,
};

use crate::state::State;

/// Appends one record. Coordinates are zero when no location is available.
pub fn record(
    state: &State,
    kind: &str,
    actor: &str,
    actor_uuid: &str,
    detail: &str,
    location: Option<&Location>,
) {
    let (world, x, y, z) = location.map_or_else(
        || (String::new(), 0.0, 0.0, 0.0),
        |location| (location.world.clone(), location.x, location.y, location.z),
    );
    state.audit(AuditEntry {
        at: now_unix(),
        kind: truncate(kind, 32),
        actor: truncate(actor, 64),
        actor_uuid: truncate(actor_uuid, 64),
        detail: truncate(detail, 256),
        world: truncate(&world, 128),
        x,
        y,
        z,
    });
}
