//! Command registration and shared command helpers.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, Server,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    commands::CommandHandler,
};

use crate::state::State;

pub mod admin;
pub mod audit;
pub mod chat;
pub mod economy;
pub mod holograms;
pub mod kits;
pub mod moderation;
pub mod perms;
pub mod player;
pub mod portals;
pub mod teleport;

/// A command handler backed by a closure.
pub struct FnHandler<F>(pub F);

impl<F> CommandHandler for FnHandler<F>
where
    F: Fn(CommandSender, Server, ConsumedArgs) -> Result<i32, CommandError> + Send + Sync,
{
    fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        (self.0)(sender, server, args)
    }
}

/// Wraps a closure as a command handler.
pub fn handler<F>(handler: F) -> FnHandler<F> {
    FnHandler(handler)
}

/// Creates a command with a primary name and aliases.
#[must_use]
pub fn command(names: &[&str], description: &str) -> Command {
    let names: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
    Command::new(&names, description)
}

/// Creates a literal subcommand node.
#[must_use]
pub fn literal(name: &str) -> CommandNode {
    CommandNode::literal(name)
}

/// Registers a command under a permission node.
pub fn register_command(context: &Context, command: Command, permission: &str) {
    context.register_command(command, permission);
}

/// Registers every command module.
pub fn register_all(context: &Context, state: &Arc<State>) -> Result<(), String> {
    admin::register(context, state)?;
    teleport::register(context, state)?;
    economy::register(context, state)?;
    kits::register(context, state)?;
    player::register(context, state)?;
    moderation::register(context, state)?;
    chat::register(context, state)?;
    perms::register(context, state)?;
    holograms::register(context, state)?;
    portals::register(context, state)?;
    audit::register(context, state)?;
    Ok(())
}
