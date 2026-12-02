//! Balance, payment, leaderboard and admin economy commands.

use std::sync::Arc;

use puc_core::{
    economy::{Money, apply_tax, parse_amount},
    model::paginate,
};
use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
};

use crate::{
    audit,
    commands::{command, handler, literal, register_command},
    state::State,
    text,
    util::{
        arg_i64, arg_string, fail, find_player, format_money, location_of, player_uuid,
        require_permission, require_player,
    },
};

/// Registers economy commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let balance_state = Arc::clone(state);
    let pay_state = Arc::clone(state);
    let top_state = Arc::clone(state);
    let eco_state = Arc::clone(state);

    let player_arg =
        || CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord));
    let amount_arg =
        || CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord));

    register_command(
        context,
        command(&["balance", "bal", "money"], "Check a balance")
            .execute(handler(move |sender, server, args| {
                balance(&balance_state, &sender, &server, &args)
            }))
            .then(player_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| balance(&state, &sender, &server, &args)
            }))),
        "pumpkin.unified.economy.balance",
    );

    register_command(
        context,
        command(&["pay"], "Pay another player").then(player_arg().then(amount_arg().execute(
            handler(move |sender, server, args| pay(&pay_state, &sender, &server, &args)),
        ))),
        "pumpkin.unified.economy.pay",
    );

    register_command(
        context,
        command(&["baltop", "balancetop"], "Show the richest players")
            .execute(handler(move |sender, _server, args| {
                baltop(&top_state, &sender, &args)
            }))
            .then(
                CommandNode::argument("page", &ArgumentType::Integer((Some(1), Some(100))))
                    .execute(handler({
                        let state = Arc::clone(state);
                        move |sender, _server, args| baltop(&state, &sender, &args)
                    })),
            ),
        "pumpkin.unified.economy.baltop",
    );

    let give_state = Arc::clone(&eco_state);
    let take_state = Arc::clone(&eco_state);
    let set_state = Arc::clone(&eco_state);
    let eco_command = command(&["eco", "economy"], "Manage player balances")
        .then(
            literal("give").then(player_arg().then(amount_arg().execute(handler({
                let state = Arc::clone(&give_state);
                move |sender, server, args| eco(&state, &sender, &server, &args, EcoAction::Give)
            })))),
        )
        .then(
            literal("take").then(player_arg().then(amount_arg().execute(handler({
                let state = Arc::clone(&take_state);
                move |sender, server, args| eco(&state, &sender, &server, &args, EcoAction::Take)
            })))),
        )
        .then(
            literal("set").then(player_arg().then(amount_arg().execute(handler({
                let state = Arc::clone(&set_state);
                move |sender, server, args| eco(&state, &sender, &server, &args, EcoAction::Set)
            })))),
        );
    register_command(context, eco_command, "pumpkin.unified.economy.admin");
    Ok(())
}

fn balance(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.economy.enabled {
        return Err(fail(state, "The economy is disabled."));
    }
    let Some(name) = arg_string(args, "player") else {
        let player = require_player(state, sender)?;
        let uuid = player_uuid(&player);
        let profile = state
            .profile(&uuid)
            .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
        text::send(
            sender,
            state,
            &format!(
                "&7Balance: &a{}",
                format_money(state, profile.balance_cents)
            ),
        );
        return Ok(0);
    };
    require_permission(state, sender, server, "pumpkin.unified.economy.admin")?;
    let profile = state
        .profile_by_name(&name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{name}'.")))?;
    text::send(
        sender,
        state,
        &format!(
            "&7{} has &a{}",
            profile.name,
            format_money(state, profile.balance_cents)
        ),
    );
    Ok(0)
}

fn pay(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.economy.enabled {
        return Err(fail(state, "The economy is disabled."));
    }
    let player = require_player(state, sender)?;
    let target_name =
        arg_string(args, "player").ok_or_else(|| fail(state, "Usage: /pay <player> <amount>"))?;
    let amount_text =
        arg_string(args, "amount").ok_or_else(|| fail(state, "Usage: /pay <player> <amount>"))?;
    let amount = parse_amount(&amount_text).map_err(|error| fail(state, &error.to_string()))?;
    if amount.cents() <= 0 {
        return Err(fail(state, "The amount must be positive."));
    }
    let target = find_player(server, &target_name)
        .ok_or_else(|| fail(state, "That player is not online."))?;
    if player_uuid(&target) == player_uuid(&player) {
        return Err(fail(state, "You cannot pay yourself."));
    }
    let uuid = player_uuid(&player);
    let target_uuid = player_uuid(&target);
    let from = state
        .profile(&uuid)
        .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
    let to = state
        .profile(&target_uuid)
        .ok_or_else(|| fail(state, "That player's profile is not loaded."))?;
    let (net, tax) = apply_tax(amount, config.economy.pay_tax_percent);
    let total = net.saturating_add(tax);
    if from.balance_cents < total.cents() {
        return Err(fail(
            state,
            &format!(
                "You do not have {} (fee included).",
                format_money(state, total.cents())
            ),
        ));
    }
    let min = Money::from_units(config.economy.min_balance).unwrap_or(Money::ZERO);
    let max = Money::from_units(config.economy.max_balance).unwrap_or(Money::ZERO);
    let new_from = Money::from_cents(from.balance_cents).saturating_sub(total);
    let new_to = Money::from_cents(to.balance_cents).saturating_add(net);
    if new_from.cents() < min.cents() {
        return Err(fail(
            state,
            "That payment would put you below the minimum balance.",
        ));
    }
    if new_to.cents() > max.cents() {
        return Err(fail(state, "That player cannot hold any more money."));
    }
    state
        .mutate_two_profiles(
            &uuid,
            |profile| profile.balance_cents = new_from.cents(),
            &target_uuid,
            |profile| profile.balance_cents = new_to.cents(),
        )
        .ok_or_else(|| fail(state, "One of the player profiles is no longer available."))?;
    if config.audit.log_economy {
        audit::record(
            state,
            "economy",
            &player.get_name(),
            &uuid,
            &format!(
                "paid {} to {} (fee {})",
                format_money(state, net.cents()),
                target.get_name(),
                format_money(state, tax.cents())
            ),
            Some(&location_of(&player)),
        );
    }
    text::send_player_msg(
        &player,
        state,
        &format!(
            "&aPaid {} to {}&a. &7Balance: {}",
            format_money(state, net.cents()),
            target.get_name(),
            format_money(state, new_from.cents())
        ),
    );
    text::send_player_msg(
        &target,
        state,
        &format!(
            "&aReceived {} from {}&a.",
            format_money(state, net.cents()),
            player.get_name()
        ),
    );
    if tax.cents() > 0 {
        text::send_player_msg(
            &player,
            state,
            &format!("&7Fee: {}", format_money(state, tax.cents())),
        );
    }
    Ok(0)
}

fn baltop(state: &State, sender: &CommandSender, args: &ConsumedArgs) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.economy.enabled {
        return Err(fail(state, "The economy is disabled."));
    }
    let page = arg_i64(args, "page").unwrap_or(1).max(1) as usize;
    let mut profiles: Vec<_> = crate::state::read(&state.profiles)
        .values()
        .filter(|profile| !profile.name.trim().is_empty())
        .cloned()
        .collect();
    profiles.sort_by_key(|profile| std::cmp::Reverse(profile.balance_cents));
    let (entries, page, total) = paginate(&profiles, page, 10);
    text::send(
        sender,
        state,
        &format!("&6Richest players &7(page {page}/{total})"),
    );
    let start = (page - 1) * 10;
    for (offset, profile) in entries.iter().enumerate() {
        text::send(
            sender,
            state,
            &format!(
                "&e#{} &f{} &7- &a{}",
                start + offset + 1,
                profile.name,
                format_money(state, profile.balance_cents)
            ),
        );
    }
    Ok(0)
}

#[derive(Clone, Copy)]
enum EcoAction {
    Give,
    Take,
    Set,
}

fn eco(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
    action: EcoAction,
) -> Result<i32, CommandError> {
    let config = state.config();
    if !config.economy.enabled {
        return Err(fail(state, "The economy is disabled."));
    }
    let target_name = arg_string(args, "player")
        .ok_or_else(|| fail(state, "Usage: /eco <give|take|set> <player> <amount>"))?;
    let amount_text = arg_string(args, "amount")
        .ok_or_else(|| fail(state, "Usage: /eco <give|take|set> <player> <amount>"))?;
    let amount = parse_amount(&amount_text).map_err(|error| fail(state, &error.to_string()))?;
    if amount.cents() < 0 {
        return Err(fail(state, "The amount must not be negative."));
    }
    let profile = state
        .profile_by_name(&target_name)
        .ok_or_else(|| fail(state, &format!("Unknown player '{target_name}'.")))?;
    let min = Money::from_units(config.economy.min_balance).unwrap_or(Money::ZERO);
    let max = Money::from_units(config.economy.max_balance).unwrap_or(Money::ZERO);
    let balance = Money::from_cents(profile.balance_cents);
    let updated = match action {
        EcoAction::Give => balance.saturating_add(amount).clamp(min, max),
        EcoAction::Take => balance.saturating_sub(amount).clamp(min, max),
        EcoAction::Set => amount.clamp(min, max),
    };
    state.mutate_profile(&profile.uuid, |profile| {
        profile.balance_cents = updated.cents();
    });
    if config.audit.log_economy {
        let actor_uuid = sender
            .as_player()
            .map(|player| player_uuid(&player))
            .unwrap_or_default();
        let location = sender.as_player().map(|player| location_of(&player));
        audit::record(
            state,
            "economy",
            &sender.get_name(),
            &actor_uuid,
            &format!(
                "set {} balance to {}",
                profile.name,
                format_money(state, updated.cents())
            ),
            location.as_ref(),
        );
    }
    text::send(
        sender,
        state,
        &format!(
            "&a{} now has {}",
            profile.name,
            format_money(state, updated.cents())
        ),
    );
    if let Some(target) = find_player(server, &profile.name) {
        text::send_player_msg(
            &target,
            state,
            &format!(
                "&7Your balance is now &a{}&7.",
                format_money(state, updated.cents())
            ),
        );
    }
    Ok(0)
}
