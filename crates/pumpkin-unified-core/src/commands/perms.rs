//! `/perm` group and user permission administration.
//!
//! A single greedy argument keeps the tree small. Arguments are tokenised with
//! the same splitter as the rest of the plugin, so quoted text works.

use std::sync::Arc;

use puc_core::{
    args::{join_from, split_args},
    model::normalize_key,
};
use pumpkin_plugin_api::{
    Context,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
};

use crate::{
    commands::{command, handler, register_command},
    state::{State, read, write},
    text,
    util::{arg_string, fail, require_permission, resolve_profile},
};

/// Matches the loader cap so the permission table cannot grow past it.
const MAX_GROUPS: usize = 1_000;

/// Registers `/perm`.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let root_state = Arc::clone(state);
    let dispatch_state = Arc::clone(state);
    let command = command(
        &["perm", "perms", "permissions", "lp"],
        "Manage permissions",
    )
    .execute(handler(move |sender, _server, _args| {
        help(&root_state, &sender)
    }))
    .then(
        CommandNode::argument("args", &ArgumentType::String(StringType::Greedy)).execute(handler(
            move |sender, server, args| dispatch(&dispatch_state, &sender, &server, &args),
        )),
    );
    register_command(context, command, "pumpkin.unified.admin");
    Ok(())
}

fn dispatch(
    state: &State,
    sender: &CommandSender,
    server: &pumpkin_plugin_api::Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    require_permission(state, sender, server, "pumpkin.unified.admin")?;
    let raw = arg_string(args, "args")
        .ok_or_else(|| fail(state, "Usage: /perm <group|user|reload> ..."))?;
    let tokens = split_args(&raw);
    let Some(scope) = tokens.first().map(String::as_str) else {
        return help(state, sender);
    };
    match scope {
        "help" => help(state, sender),
        "reload" => {
            state
                .reload_permissions()
                .map_err(|error| fail(state, &error))?;
            text::send(sender, state, "&aPermissions reloaded.");
            Ok(0)
        }
        "group" => group_command(state, sender, &tokens[1..]),
        "user" => user_command(state, sender, &tokens[1..]),
        other => Err(fail(
            state,
            &format!("Unknown /perm scope '{other}'. Try /perm help."),
        )),
    }
}

const GROUP_ACTIONS: &[&str] = &[
    "list",
    "create",
    "delete",
    "info",
    "weight",
    "parent",
    "perm",
    "permission",
    "prefix",
    "suffix",
    "meta",
];

const USER_ACTIONS: &[&str] = &[
    "list",
    "info",
    "group",
    "parent",
    "perm",
    "permission",
    "prefix",
    "suffix",
    "meta",
];

/// Accepts both the compact `/perm group perm set ...` form and the
/// LuckPerms-style `/perm group <group> permission set ...` form.
fn normalize_group_args(args: &[String]) -> Vec<String> {
    if args.is_empty() || GROUP_ACTIONS.contains(&args[0].as_str()) {
        return args.to_vec();
    }
    let group = args[0].clone();
    let rest = &args[1..];
    match rest.first().map(String::as_str) {
        Some("permission") => {
            let mut out = vec!["perm".to_string()];
            if let Some(operation) = rest.get(1) {
                out.push(operation.clone());
            }
            out.push(group);
            out.extend_from_slice(&rest[2..]);
            out
        }
        Some("parent") => {
            let mut out = vec!["parent".to_string()];
            if let Some(operation) = rest.get(1) {
                out.push(operation.clone());
            }
            out.push(group);
            out.extend_from_slice(&rest[2..]);
            out
        }
        Some("meta") => {
            let mut out = Vec::new();
            if let Some(kind) = rest.get(1) {
                out.push(kind.clone());
            } else {
                return args.to_vec();
            }
            out.push(group);
            out.extend_from_slice(&rest[3..]);
            out
        }
        Some("info") => vec!["info".to_string(), group],
        Some("setweight") => {
            let mut out = vec!["weight".to_string(), group];
            if let Some(weight) = rest.get(1) {
                out.push(weight.clone());
            }
            out
        }
        _ => args.to_vec(),
    }
}

/// Accepts both the compact `/perm user perm set ...` form and the
/// LuckPerms-style `/perm user <player> permission set ...` form.
fn normalize_user_args(args: &[String]) -> Vec<String> {
    if args.is_empty() || USER_ACTIONS.contains(&args[0].as_str()) {
        return args.to_vec();
    }
    let player = args[0].clone();
    let rest = &args[1..];
    match rest.first().map(String::as_str) {
        Some("permission") => {
            let mut out = vec!["perm".to_string()];
            if let Some(operation) = rest.get(1) {
                out.push(operation.clone());
            }
            out.push(player);
            out.extend_from_slice(&rest[2..]);
            out
        }
        Some("parent") | Some("group") => {
            let mut out = vec!["group".to_string()];
            if let Some(operation) = rest.get(1) {
                out.push(operation.clone());
            }
            out.push(player);
            out.extend_from_slice(&rest[2..]);
            out
        }
        Some("meta") => {
            let mut out = Vec::new();
            if let Some(kind) = rest.get(1) {
                out.push(kind.clone());
            } else {
                return args.to_vec();
            }
            out.push(player);
            out.extend_from_slice(&rest[3..]);
            out
        }
        Some("info") => vec!["info".to_string(), player],
        _ => args.to_vec(),
    }
}

fn group_command(
    state: &State,
    sender: &CommandSender,
    args: &[String],
) -> Result<i32, CommandError> {
    let normalized = normalize_group_args(args);
    let args = normalized.as_slice();
    let Some(action) = args.first().map(String::as_str) else {
        return help(state, sender);
    };
    match action {
        "list" => {
            let data = read(&state.perms);
            if data.groups.is_empty() {
                text::send(sender, state, "&7No groups.");
                return Ok(0);
            }
            text::send(sender, state, "&6Groups");
            for group in data.groups.values() {
                text::send(
                    sender,
                    state,
                    &format!(
                        "&e{} &7weight={} parents={} perms={}",
                        group.name,
                        group.weight,
                        if group.parents.is_empty() {
                            "-".to_string()
                        } else {
                            group.parents.join(",")
                        },
                        group.permissions.len()
                    ),
                );
            }
            Ok(0)
        }
        "create" => {
            let name = group_name(state, args.get(1))?;
            let weight = match args.get(2) {
                Some(value) => {
                    let parsed = puc_core::args::parse_i64(value)
                        .ok_or_else(|| fail(state, "Weight must be a whole number."))?;
                    i32::try_from(parsed).map_err(|_| fail(state, "Weight is out of range."))?
                }
                None => 0,
            };
            {
                let mut data = write(&state.perms);
                if data.groups.len() >= MAX_GROUPS {
                    return Err(fail(state, "The group limit has been reached."));
                }
                if !data.add_group(&name, weight) {
                    return Err(fail(state, &format!("Group '{name}' already exists.")));
                }
            }
            state.save_permissions();
            text::send(sender, state, &format!("&aCreated group '&f{name}&a'."));
            Ok(0)
        }
        "delete" => {
            let name = group_name(state, args.get(1))?;
            if !write(&state.perms).remove_group(&name) {
                return Err(fail(
                    state,
                    &format!("Group '{name}' does not exist or is the default group."),
                ));
            }
            state.save_permissions();
            text::send(sender, state, &format!("&aDeleted group '&f{name}&a'."));
            Ok(0)
        }
        "info" => {
            let name = group_name(state, args.get(1))?;
            let data = read(&state.perms);
            let group = data
                .groups
                .get(&name)
                .ok_or_else(|| fail(state, &format!("Group '{name}' does not exist.")))?;
            text::send(sender, state, &format!("&6Group &f{}", group.name));
            text::send(
                sender,
                state,
                &format!(
                    "&7Weight: &f{} &7| Parents: &f{} &7| Prefix: &f{} &7| Suffix: &f{}",
                    group.weight,
                    if group.parents.is_empty() {
                        "-".to_string()
                    } else {
                        group.parents.join(",")
                    },
                    group.prefix,
                    group.suffix
                ),
            );
            for (node, value) in &group.permissions {
                text::send(sender, state, &format!("&7- &f{node} &7= &f{value}"));
            }
            Ok(0)
        }
        "weight" => {
            let name = group_name(state, args.get(1))?;
            let weight = args
                .get(2)
                .and_then(|value| puc_core::args::parse_i64(value))
                .ok_or_else(|| fail(state, "Usage: /perm group weight <group> <weight>"))?;
            let weight =
                i32::try_from(weight).map_err(|_| fail(state, "Weight is out of range."))?;
            let mut data = write(&state.perms);
            let group = data
                .groups
                .get_mut(&name)
                .ok_or_else(|| fail(state, &format!("Group '{name}' does not exist.")))?;
            group.weight = weight;
            drop(data);
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aSet weight of '&f{name}&a' to {weight}."),
            );
            Ok(0)
        }
        "parent" => {
            let Some(operation) = args.get(1).map(String::as_str) else {
                return Err(fail(
                    state,
                    "Usage: /perm group parent <add|remove> <group> <parent>",
                ));
            };
            let name = group_name(state, args.get(2))?;
            let parent = group_name(state, args.get(3))?;
            let changed = match operation {
                "add" => write(&state.perms).add_parent(&name, &parent),
                "remove" => write(&state.perms).remove_parent(&name, &parent),
                _ => {
                    return Err(fail(
                        state,
                        "Usage: /perm group parent <add|remove> <group> <parent>",
                    ));
                }
            };
            if !changed {
                return Err(fail(state, "That inheritance change was rejected."));
            }
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aUpdated parents of '&f{name}&a'."),
            );
            Ok(0)
        }
        "perm" => {
            let Some(operation) = args.get(1).map(String::as_str) else {
                return Err(fail(
                    state,
                    "Usage: /perm group perm <set|unset> <group> <node> [true|false]",
                ));
            };
            let name = group_name(state, args.get(2))?;
            let node = args
                .get(3)
                .ok_or_else(|| fail(state, "Missing permission node."))?;
            validate_node(state, node)?;
            let changed = match operation {
                "set" => {
                    let value = match args.get(4) {
                        Some(value) => puc_core::args::parse_bool(value)
                            .ok_or_else(|| fail(state, "Expected true or false."))?,
                        None => true,
                    };
                    write(&state.perms)
                        .set_group_permission(&name, node, value)
                        .is_some()
                        || read(&state.perms).groups.get(&name).is_some_and(|group| {
                            group.permissions.contains_key(&node.to_ascii_lowercase())
                        })
                }
                "unset" => write(&state.perms).unset_group_permission(&name, node),
                _ => {
                    return Err(fail(
                        state,
                        "Usage: /perm group perm <set|unset> <group> <node> [true|false]",
                    ));
                }
            };
            if !changed {
                return Err(fail(state, "That group or node does not exist."));
            }
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aUpdated permissions for '&f{name}&a'."),
            );
            Ok(0)
        }
        "prefix" | "suffix" => {
            let name = group_name(state, args.get(1))?;
            let value = join_from(args, 2);
            validate_label(state, &value)?;
            let mut data = write(&state.perms);
            let group = data
                .groups
                .get_mut(&name)
                .ok_or_else(|| fail(state, &format!("Group '{name}' does not exist.")))?;
            if action == "prefix" {
                group.prefix = value;
            } else {
                group.suffix = value;
            }
            drop(data);
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aUpdated {action} of '&f{name}&a'."),
            );
            Ok(0)
        }
        other => Err(fail(state, &format!("Unknown group action '{other}'."))),
    }
}

fn user_command(
    state: &State,
    sender: &CommandSender,
    args: &[String],
) -> Result<i32, CommandError> {
    let normalized = normalize_user_args(args);
    let args = normalized.as_slice();
    let Some(action) = args.first().map(String::as_str) else {
        return help(state, sender);
    };
    if action == "list" {
        let data = read(&state.perms);
        if data.users.is_empty() {
            text::send(sender, state, "&7No users with permission data.");
            return Ok(0);
        }
        text::send(sender, state, &format!("&6Users &7({})", data.users.len()));
        for (uuid, user) in data.users.iter().take(50) {
            let name = state
                .profile(uuid)
                .map_or_else(|| uuid.clone(), |profile| profile.name);
            text::send(
                sender,
                state,
                &format!(
                    "&e{name} &7groups={} perms={}",
                    if user.groups.is_empty() {
                        "-".to_string()
                    } else {
                        user.groups.join(",")
                    },
                    user.permissions.len()
                ),
            );
        }
        if data.users.len() > 50 {
            text::send(sender, state, "&7Showing the first 50 users.");
        }
        return Ok(0);
    }
    let name_index = match action {
        "group" | "parent" | "perm" => 2,
        _ => 1,
    };
    let name = args.get(name_index).ok_or_else(|| {
        fail(
            state,
            "Usage: /perm user <info|group|perm|prefix|suffix> <player> ...",
        )
    })?;
    let profile = resolve_profile(state, name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    match action {
        "info" => {
            let data = read(&state.perms);
            let user = data.users.get(&profile.uuid);
            text::send(sender, state, &format!("&6User &f{}", profile.name));
            text::send(sender, state, &format!("&7UUID: &f{}", profile.uuid));
            if let Some(user) = user {
                text::send(
                    sender,
                    state,
                    &format!(
                        "&7Groups: &f{} &7| Prefix: &f{} &7| Suffix: &f{}",
                        if user.groups.is_empty() {
                            "-".to_string()
                        } else {
                            user.groups.join(",")
                        },
                        user.prefix.clone().unwrap_or_default(),
                        user.suffix.clone().unwrap_or_default()
                    ),
                );
                for (node, value) in &user.permissions {
                    text::send(sender, state, &format!("&7- &f{node} &7= &f{value}"));
                }
            } else {
                text::send(sender, state, "&7No personal permissions.");
            }
            Ok(0)
        }
        "group" | "parent" => {
            let operation = args.get(1).map(String::as_str).ok_or_else(|| {
                fail(
                    state,
                    "Usage: /perm user group <add|remove> <player> <group>",
                )
            })?;
            let group = group_name(state, args.get(3))?;
            let changed = match operation {
                "add" => write(&state.perms).add_user_group(&profile.uuid, &group),
                "remove" => write(&state.perms).remove_user_group(&profile.uuid, &group),
                _ => {
                    return Err(fail(
                        state,
                        "Usage: /perm user group <add|remove> <player> <group>",
                    ));
                }
            };
            if !changed {
                return Err(fail(state, "That group change was rejected."));
            }
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aUpdated groups for &f{}&a.", profile.name),
            );
            Ok(0)
        }
        "perm" => {
            let operation = args.get(1).map(String::as_str).ok_or_else(|| {
                fail(
                    state,
                    "Usage: /perm user perm <set|unset> <player> <node> [true|false]",
                )
            })?;
            let node = args
                .get(3)
                .ok_or_else(|| fail(state, "Missing permission node."))?;
            validate_node(state, node)?;
            let changed = match operation {
                "set" => {
                    let value = match args.get(4) {
                        Some(value) => puc_core::args::parse_bool(value)
                            .ok_or_else(|| fail(state, "Expected true or false."))?,
                        None => true,
                    };
                    write(&state.perms)
                        .set_user_permission(&profile.uuid, node, value)
                        .is_some()
                        || read(&state.perms)
                            .users
                            .get(&profile.uuid)
                            .is_some_and(|user| {
                                user.permissions.contains_key(&node.to_ascii_lowercase())
                            })
                }
                "unset" => write(&state.perms).unset_user_permission(&profile.uuid, node),
                _ => {
                    return Err(fail(
                        state,
                        "Usage: /perm user perm <set|unset> <player> <node> [true|false]",
                    ));
                }
            };
            if !changed {
                return Err(fail(state, "That permission change was rejected."));
            }
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aUpdated permissions for &f{}&a.", profile.name),
            );
            Ok(0)
        }
        "prefix" | "suffix" => {
            let value = join_from(args, 2);
            validate_label(state, &value)?;
            let mut data = write(&state.perms);
            let user = data.user_mut(&profile.uuid);
            if action == "prefix" {
                user.prefix = Some(value);
            } else {
                user.suffix = Some(value);
            }
            drop(data);
            state.save_permissions();
            text::send(
                sender,
                state,
                &format!("&aUpdated {action} for &f{}&a.", profile.name),
            );
            Ok(0)
        }
        other => Err(fail(state, &format!("Unknown user action '{other}'."))),
    }
}

fn validate_node(state: &State, node: &str) -> Result<(), CommandError> {
    if node.is_empty() || node.len() > 128 || node.chars().any(char::is_whitespace) {
        return Err(fail(
            state,
            "Permission nodes must be 1-128 characters without spaces.",
        ));
    }
    Ok(())
}

fn validate_label(state: &State, value: &str) -> Result<(), CommandError> {
    if value.chars().count() > 64 {
        return Err(fail(
            state,
            "Prefixes and suffixes are limited to 64 characters.",
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(fail(
            state,
            "Prefixes and suffixes cannot contain control characters.",
        ));
    }
    Ok(())
}

fn group_name(state: &State, raw: Option<&String>) -> Result<String, CommandError> {
    let raw = raw.ok_or_else(|| fail(state, "Missing group name."))?;
    normalize_key(raw).ok_or_else(|| fail(state, "Invalid group name."))
}

fn help(state: &State, sender: &CommandSender) -> Result<i32, CommandError> {
    let lines = [
        "&6Permission commands",
        "&e/perm group list|info <group>|create <group> [weight]|delete <group>",
        "&e/perm group parent add|remove <group> <parent>",
        "&e/perm group perm set|unset <group> <node> [true|false]",
        "&e/perm group weight <group> <weight>",
        "&e/perm group prefix|suffix <group> <text...>",
        "&e/perm user list",
        "&e/perm user info <player>",
        "&e/perm user group add|remove <player> <group>",
        "&e/perm user perm set|unset <player> <node> [true|false]",
        "&e/perm user prefix|suffix <player> <text...>",
        "&7LuckPerms order also works: /perm group <group> permission set <node> <value>",
        "&e/perm reload",
    ];
    for line in lines {
        text::send(sender, state, line);
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::{normalize_group_args, normalize_user_args};

    fn args(input: &str) -> Vec<String> {
        input.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn luckperms_group_order_normalizes() {
        assert_eq!(
            normalize_group_args(&args("default permission set pumpkin.unified.home true")),
            args("perm set default pumpkin.unified.home true")
        );
        assert_eq!(
            normalize_group_args(&args("admin parent add default")),
            args("parent add admin default")
        );
        assert_eq!(
            normalize_group_args(&args("default meta prefix set [Default]")),
            args("prefix default [Default]")
        );
    }

    #[test]
    fn luckperms_user_order_normalizes() {
        assert_eq!(
            normalize_user_args(&args("Steve parent add admin")),
            args("group add Steve admin")
        );
        assert_eq!(
            normalize_user_args(&args("Steve permission set pumpkin.unified.fly true")),
            args("perm set Steve pumpkin.unified.fly true")
        );
        assert_eq!(
            normalize_user_args(&args("Steve meta suffix set VIP")),
            args("suffix Steve VIP")
        );
    }

    #[test]
    fn compact_order_is_unchanged() {
        assert_eq!(
            normalize_group_args(&args("perm set default pumpkin.unified.home true")),
            args("perm set default pumpkin.unified.home true")
        );
        assert_eq!(
            normalize_user_args(&args("group add Steve admin")),
            args("group add Steve admin")
        );
    }
}
