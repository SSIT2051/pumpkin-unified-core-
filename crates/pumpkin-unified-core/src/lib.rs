//! Pumpkin Unified Core: one Wasm plugin for the server administration that
//! EssentialsX and LuckPerms normally provide as separate plugins.

use std::sync::{Arc, OnceLock};

use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata, Result, common::GameMode, permissions as plugin_permissions,
    register_plugin,
};

mod audit;
mod commands;
mod events;
mod holograms;
mod interactive;
mod permissions;
mod portals;
mod state;
mod tab;
mod tasks;
mod text;
mod util;

use state::State;

/// The plugin entry point.
pub struct UnifiedCorePlugin {
    state: OnceLock<Arc<State>>,
}

impl Plugin for UnifiedCorePlugin {
    fn new() -> Self {
        Self {
            state: OnceLock::new(),
        }
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: permissions::PLUGIN_DISPLAY_NAME.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            authors: vec!["Pumpkin Unified Core contributors".to_string()],
            description:
                "EssentialsX-style commands and LuckPerms-style permissions in one plugin."
                    .to_string(),
            dependencies: Vec::new(),
            permissions: vec![
                plugin_permissions::FS_READ_DATA.to_string(),
                plugin_permissions::FS_WRITE_DATA.to_string(),
            ],
        }
    }

    fn on_load(&self, context: Context) -> Result<()> {
        let state = State::bootstrap(&context)
            .map_err(|error| format!("could not start Pumpkin Unified Core: {error}"))?;
        let state = Arc::new(state);
        let server = context.get_server();
        state.initialize_online(&server);

        let config = state.config();
        permissions::register_all(&context, &config, &state)?;
        commands::register_all(&context, &state)?;
        events::register(&context, &state)?;
        tasks::register(&context, &state);
        state.bind_context(context);
        state.register_content_permissions();
        holograms::restore_all(&state, &server);
        for player in server.get_all_players() {
            tab::update_player(&state, &server, &player);
        }

        if self.state.set(Arc::clone(&state)).is_err() {
            return Err("plugin was loaded twice".to_string());
        }
        tracing::info!(
            "{} {} loaded from {}",
            permissions::PLUGIN_DISPLAY_NAME,
            env!("CARGO_PKG_VERSION"),
            state.data_dir.display()
        );
        Ok(())
    }

    fn on_unload(&self, context: Context) -> Result<()> {
        if let Some(state) = self.state.get() {
            tasks::cancel_all(state);
            let server = context.get_server();
            let (god, flying, vanished) = {
                let runtime = state::read(&state.runtime);
                (
                    runtime.god.clone(),
                    runtime.flying.clone(),
                    runtime.vanished.clone(),
                )
            };
            for player in server.get_all_players() {
                let uuid = player.get_id().to_string();
                if god.contains(&uuid) {
                    player.set_invulnerable(false);
                }
                if flying.contains(&uuid)
                    && !matches!(
                        player.get_gamemode(),
                        GameMode::Creative | GameMode::Spectator
                    )
                {
                    player.set_flying(false);
                    player.set_allow_flight(false);
                }
                if vanished.contains(&uuid) {
                    player.set_tab_list_listed(true);
                    for other in server.get_all_players() {
                        if other.get_id().to_string() != uuid
                            && let Some(handle) = server.get_player_by_name(&player.get_name())
                        {
                            other.show_player(handle);
                        }
                    }
                }
            }
            holograms::remove_all(state, &server);
            state.save_all();
            tracing::info!("Pumpkin Unified Core data saved");
        }
        Ok(())
    }
}

register_plugin!(UnifiedCorePlugin);
