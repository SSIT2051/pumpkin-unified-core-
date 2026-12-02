//! Persistent text and item display holograms.

use pumpkin_plugin_api::{
    EntityType, ItemStack, Server,
    display::{
        BillboardMode, DisplayEntityExt, EntityDisplayExt, ItemDisplayEntityExt, ItemDisplayMode,
    },
};

use crate::{
    state::{State, write},
    text,
};

/// Removes the display entities this plugin owns and respawns every stored hologram.
///
/// This also runs after a reload. The stored entity UUID is only a hint: if the
/// world was edited or the entity was removed, a fresh display is created.
pub fn restore_all(state: &State, server: &Server) {
    if !state.config().holograms.enabled {
        return;
    }
    let holograms = state.holograms_snapshot();
    for (name, hologram) in holograms {
        remove_entity(server, hologram.entity_uuid.as_deref());
        match spawn(state, server, &hologram) {
            Ok(uuid) => {
                if let Some(stored) = write(&state.holograms).get_mut(&name) {
                    stored.entity_uuid = Some(uuid);
                }
            }
            Err(error) => tracing::warn!("could not restore hologram '{name}': {error}"),
        }
    }
    state.save_holograms();
}

/// Removes every hologram entity without deleting the stored definitions.
pub fn remove_all(state: &State, server: &Server) {
    for hologram in state.holograms_snapshot().into_values() {
        remove_entity(server, hologram.entity_uuid.as_deref());
    }
    for hologram in write(&state.holograms).values_mut() {
        hologram.entity_uuid = None;
    }
}

/// Spawns or moves the display for one hologram and returns its entity UUID.
pub fn spawn(
    state: &State,
    server: &Server,
    hologram: &puc_core::model::Hologram,
) -> Result<String, String> {
    let world = server
        .get_world_by_name(&hologram.location.world)
        .ok_or_else(|| format!("world '{}' is not loaded", hologram.location.world))?;
    let position = (
        hologram.location.x,
        hologram.location.y,
        hologram.location.z,
    );
    if let Some(item) = &hologram.item {
        let entity = world.spawn_entity(EntityType::ItemDisplay, position);
        let Some(display) = entity.as_item_display() else {
            entity.remove();
            return Err("the host did not create an item display entity".to_string());
        };
        display.set_item_stack(Some(ItemStack::new(item, 1)));
        display.set_item_display_mode(ItemDisplayMode::Ground);
        let base = display.get_display();
        base.set_billboard(BillboardMode::Center);
        base.set_view_range(48.0);
        let scale = hologram.scale.clamp(0.25, 4.0);
        base.set_scale(scale, scale, scale);
        return Ok(entity.get_uuid().to_string());
    }

    let entity = world.spawn_entity(EntityType::TextDisplay, position);
    let Some(display) = entity.as_text_display() else {
        entity.remove();
        return Err("the host did not create a text display entity".to_string());
    };
    let config = state.config().holograms;
    display.set_text(text::parse(&hologram.lines.join("\n")));
    display.set_line_width(i32::from(config.line_width));
    display.set_see_through(config.see_through);
    display.set_shadow(config.shadow);
    display.set_default_background(false);
    let base = display.get_display();
    base.set_billboard(BillboardMode::Center);
    base.set_view_range(48.0);
    let scale = hologram.scale.clamp(0.25, 4.0);
    base.set_scale(scale, scale, scale);
    Ok(entity.get_uuid().to_string())
}

/// Removes one entity by UUID if it is still present in a loaded world.
pub fn remove_entity(server: &Server, uuid: Option<&str>) {
    let Some(uuid) = uuid.filter(|uuid| !uuid.is_empty()) else {
        return;
    };
    for world in server.get_all_worlds() {
        if let Some(entity) = world
            .get_entities()
            .into_iter()
            .find(|entity| entity.get_uuid().to_string() == uuid)
        {
            entity.remove();
            return;
        }
    }
}
