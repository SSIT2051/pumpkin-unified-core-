//! Kit listing, claiming and administration.

use std::sync::Arc;

use puc_core::{
    model::{Kit, KitEnchantment, KitItem, normalize_key},
    time::{format_duration, now_unix},
};
use pumpkin_plugin_api::{
    Context, Enchantment, Server,
    command::{ArgumentType, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    item_stack::ItemStack,
    server::CommandSender as ServerCommandSender,
};

use crate::{
    commands::{command, handler, register_command},
    state::{State, read, write},
    text,
    util::{arg_string, fail, player_uuid, require_player},
};

/// Matches the loader cap so the in-memory kit table cannot grow past it.
const MAX_KITS: usize = 200;

/// Registers kit commands.
pub fn register(context: &Context, state: &Arc<State>) -> Result<(), String> {
    let claim_state = Arc::clone(state);
    let list_state = Arc::clone(state);
    let create_state = Arc::clone(state);
    let delete_state = Arc::clone(state);

    let name_arg = || CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord));

    register_command(
        context,
        command(&["kit"], "Claim a kit")
            .execute(handler(move |sender, server, args| {
                claim(&claim_state, &sender, &server, &args)
            }))
            .then(name_arg().execute(handler({
                let state = Arc::clone(state);
                move |sender, server, args| claim(&state, &sender, &server, &args)
            }))),
        "pumpkin.unified.kit",
    );

    register_command(
        context,
        command(&["kits"], "List kits").execute(handler(move |sender, server, _args| {
            list(&list_state, &sender, &server)
        })),
        "pumpkin.unified.kit",
    );

    register_command(
        context,
        command(&["createkit"], "Save your inventory as a kit").then(name_arg().execute(handler(
            move |sender, _server, args| create(&create_state, &sender, &args),
        ))),
        "pumpkin.unified.kit.admin",
    );

    register_command(
        context,
        command(&["delkit"], "Delete a kit").then(name_arg().execute(handler(
            move |sender, _server, args| delete(&delete_state, &sender, &args),
        ))),
        "pumpkin.unified.kit.admin",
    );
    Ok(())
}

fn claim(
    state: &State,
    sender: &CommandSender,
    server: &Server,
    args: &ConsumedArgs,
) -> Result<i32, CommandError> {
    let Some(raw) = arg_string(args, "name") else {
        return list(state, sender, server);
    };
    if raw.eq_ignore_ascii_case("list") {
        return list(state, sender, server);
    }
    let player = require_player(state, sender)?;
    let config = state.config();
    if !config.kits.enabled {
        return Err(fail(state, "Kits are disabled."));
    }
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid kit name."))?;
    let kit = read(&state.kits)
        .kits
        .get(&name)
        .cloned()
        .ok_or_else(|| fail(state, &format!("No kit named '{name}'.")))?;
    if let Some(permission) = &kit.permission
        && !player.has_permission(permission)
    {
        return Err(fail(state, "You do not have permission to claim that kit."));
    }
    let uuid = player_uuid(&player);
    let now = now_unix();
    let profile = state
        .profile(&uuid)
        .ok_or_else(|| fail(state, "Your profile is not loaded yet."))?;
    if let Some(expiry) = profile.kit_cooldowns.get(&name)
        && *expiry > now
    {
        return Err(fail(
            state,
            &format!(
                "That kit is on cooldown for {}.",
                format_duration((expiry - now) as u64)
            ),
        ));
    }

    let inventory = player.get_inventory().as_inventory();
    let slots = inventory.get_size().min(36);
    let empty = (0..slots)
        .filter(|slot| inventory.get_item(*slot).is_none())
        .count();
    if kit.items.len() > slots as usize || empty < kit.items.len() {
        return Err(fail(state, "Your inventory does not have enough space."));
    }
    let mut slot = 0;
    for item in &kit.items {
        while slot < slots && inventory.get_item(slot).is_some() {
            slot += 1;
        }
        if slot >= slots {
            break;
        }
        inventory.set_item(slot, Some(build_item(item)));
        slot += 1;
    }
    let cooldown = i64::try_from(kit.cooldown_seconds).unwrap_or(i64::MAX);
    state.mutate_profile(&uuid, |profile| {
        profile
            .kit_cooldowns
            .insert(name.clone(), now.saturating_add(cooldown));
    });
    for command in &kit.commands {
        let command = command
            .replace("{player}", &player.get_name())
            .replace("{uuid}", &uuid);
        server.execute_command(&command, ServerCommandSender::Console);
    }
    if config.kits.announce {
        text::send_player_msg(&player, state, &format!("&aClaimed kit &f{name}&a."));
    }
    Ok(0)
}

fn build_item(item: &KitItem) -> ItemStack {
    let id = if item.item.contains(':') {
        item.item.clone()
    } else {
        format!("minecraft:{}", item.item)
    };
    let stack = ItemStack::new(&id, item.count.clamp(1, 64));
    if let Some(name) = &item.name {
        stack.set_custom_name(Some(text::parse(name)));
    }
    for line in &item.lore {
        stack.add_lore(text::parse(line));
    }
    for enchantment in &item.enchantments {
        if let Some(vanilla) = enchantment_from_id(&enchantment.id) {
            stack.add_enchantment(vanilla, enchantment.level);
        } else {
            // Kits may also carry enchantments registered by other plugins.
            stack.add_custom_enchantment(&enchantment.id, enchantment.level);
        }
    }
    stack
}

fn enchantment_from_id(id: &str) -> Option<Enchantment> {
    let id = id
        .strip_prefix("minecraft:")
        .unwrap_or(id)
        .replace('_', "-")
        .to_ascii_lowercase();
    Some(match id.as_str() {
        "aqua-affinity" => Enchantment::AquaAffinity,
        "bane-of-arthropods" => Enchantment::BaneOfArthropods,
        "binding-curse" => Enchantment::BindingCurse,
        "blast-protection" => Enchantment::BlastProtection,
        "breach" => Enchantment::Breach,
        "channeling" => Enchantment::Channeling,
        "density" => Enchantment::Density,
        "depth-strider" => Enchantment::DepthStrider,
        "efficiency" => Enchantment::Efficiency,
        "feather-falling" => Enchantment::FeatherFalling,
        "fire-aspect" => Enchantment::FireAspect,
        "fire-protection" => Enchantment::FireProtection,
        "flame" => Enchantment::Flame,
        "fortune" => Enchantment::Fortune,
        "frost-walker" => Enchantment::FrostWalker,
        "impaling" => Enchantment::Impaling,
        "infinity" => Enchantment::Infinity,
        "knockback" => Enchantment::Knockback,
        "looting" => Enchantment::Looting,
        "loyalty" => Enchantment::Loyalty,
        "luck-of-the-sea" => Enchantment::LuckOfTheSea,
        "lunge" => Enchantment::Lunge,
        "lure" => Enchantment::Lure,
        "mending" => Enchantment::Mending,
        "multishot" => Enchantment::Multishot,
        "piercing" => Enchantment::Piercing,
        "power" => Enchantment::Power,
        "projectile-protection" => Enchantment::ProjectileProtection,
        "protection" => Enchantment::Protection,
        "punch" => Enchantment::Punch,
        "quick-charge" => Enchantment::QuickCharge,
        "respiration" => Enchantment::Respiration,
        "riptide" => Enchantment::Riptide,
        "sharpness" => Enchantment::Sharpness,
        "silk-touch" => Enchantment::SilkTouch,
        "smite" => Enchantment::Smite,
        "soul-speed" => Enchantment::SoulSpeed,
        "sweeping-edge" => Enchantment::SweepingEdge,
        "swift-sneak" => Enchantment::SwiftSneak,
        "thorns" => Enchantment::Thorns,
        "unbreaking" => Enchantment::Unbreaking,
        "vanishing-curse" => Enchantment::VanishingCurse,
        "wind-burst" => Enchantment::WindBurst,
        _ => return None,
    })
}

fn enchantment_id(enchantment: Enchantment) -> &'static str {
    match enchantment {
        Enchantment::AquaAffinity => "minecraft:aqua_affinity",
        Enchantment::BaneOfArthropods => "minecraft:bane_of_arthropods",
        Enchantment::BindingCurse => "minecraft:binding_curse",
        Enchantment::BlastProtection => "minecraft:blast_protection",
        Enchantment::Breach => "minecraft:breach",
        Enchantment::Channeling => "minecraft:channeling",
        Enchantment::Density => "minecraft:density",
        Enchantment::DepthStrider => "minecraft:depth_strider",
        Enchantment::Efficiency => "minecraft:efficiency",
        Enchantment::FeatherFalling => "minecraft:feather_falling",
        Enchantment::FireAspect => "minecraft:fire_aspect",
        Enchantment::FireProtection => "minecraft:fire_protection",
        Enchantment::Flame => "minecraft:flame",
        Enchantment::Fortune => "minecraft:fortune",
        Enchantment::FrostWalker => "minecraft:frost_walker",
        Enchantment::Impaling => "minecraft:impaling",
        Enchantment::Infinity => "minecraft:infinity",
        Enchantment::Knockback => "minecraft:knockback",
        Enchantment::Looting => "minecraft:looting",
        Enchantment::Loyalty => "minecraft:loyalty",
        Enchantment::LuckOfTheSea => "minecraft:luck_of_the_sea",
        Enchantment::Lunge => "minecraft:lunge",
        Enchantment::Lure => "minecraft:lure",
        Enchantment::Mending => "minecraft:mending",
        Enchantment::Multishot => "minecraft:multishot",
        Enchantment::Piercing => "minecraft:piercing",
        Enchantment::Power => "minecraft:power",
        Enchantment::ProjectileProtection => "minecraft:projectile_protection",
        Enchantment::Protection => "minecraft:protection",
        Enchantment::Punch => "minecraft:punch",
        Enchantment::QuickCharge => "minecraft:quick_charge",
        Enchantment::Respiration => "minecraft:respiration",
        Enchantment::Riptide => "minecraft:riptide",
        Enchantment::Sharpness => "minecraft:sharpness",
        Enchantment::SilkTouch => "minecraft:silk_touch",
        Enchantment::Smite => "minecraft:smite",
        Enchantment::SoulSpeed => "minecraft:soul_speed",
        Enchantment::SweepingEdge => "minecraft:sweeping_edge",
        Enchantment::SwiftSneak => "minecraft:swift_sneak",
        Enchantment::Thorns => "minecraft:thorns",
        Enchantment::Unbreaking => "minecraft:unbreaking",
        Enchantment::VanishingCurse => "minecraft:vanishing_curse",
        Enchantment::WindBurst => "minecraft:wind_burst",
    }
}

fn list(state: &State, sender: &CommandSender, server: &Server) -> Result<i32, CommandError> {
    if !state.config().kits.enabled {
        return Err(fail(state, "Kits are disabled."));
    }
    let kits = state.kits_snapshot();
    if kits.is_empty() {
        text::send(sender, state, "&7There are no kits yet.");
        return Ok(0);
    }
    let uuid = sender
        .as_player()
        .map(|player| player_uuid(&player))
        .unwrap_or_default();
    let now = now_unix();
    let cooldowns = state.profile(&uuid).map(|profile| profile.kit_cooldowns);
    text::send(sender, state, &format!("&6Kits &7({})", kits.len()));
    for (name, kit) in kits {
        if let Some(node) = &kit.permission
            && !sender.has_permission(server, node)
        {
            continue;
        }
        let remaining = cooldowns
            .as_ref()
            .and_then(|cooldowns| cooldowns.get(&name))
            .map_or(0, |expiry| expiry.saturating_sub(now).max(0));
        let status = if remaining > 0 {
            format!(" &c{}", format_duration(remaining as u64))
        } else {
            String::new()
        };
        let description = if kit.description.is_empty() {
            String::new()
        } else {
            format!(" &8- &7{}", kit.description)
        };
        text::send(sender, state, &format!("&e{name}{description}{status}"));
    }
    Ok(0)
}

fn create(state: &State, sender: &CommandSender, args: &ConsumedArgs) -> Result<i32, CommandError> {
    let player = require_player(state, sender)?;
    let raw = arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /createkit <name>"))?;
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid kit name."))?;
    let inventory = player.get_inventory().as_inventory();
    let mut items = Vec::new();
    for slot in 0..inventory.get_size().min(36) {
        let Some(stack) = inventory.get_item(slot) else {
            continue;
        };
        let mut enchantments: Vec<KitEnchantment> = stack
            .get_enchantments()
            .into_iter()
            .map(|enchantment| KitEnchantment {
                id: enchantment_id(enchantment.enchantment).to_string(),
                level: enchantment.level,
            })
            .collect();
        enchantments.extend(
            stack
                .get_custom_enchantments()
                .into_iter()
                .map(|enchantment| KitEnchantment {
                    id: enchantment.enchantment_id,
                    level: enchantment.level,
                }),
        );
        let name = stack
            .get_custom_name()
            .map(|name| name.get_text())
            .filter(|name| !name.is_empty());
        let lore = stack
            .get_lore()
            .into_iter()
            .map(|line| line.get_text())
            .filter(|line| !line.is_empty())
            .collect();
        items.push(KitItem {
            item: stack.get_registry_key(),
            count: stack.get_count(),
            name,
            lore,
            enchantments,
        });
    }
    if items.is_empty() {
        return Err(fail(state, "Your inventory is empty."));
    }
    let kit = Kit {
        name: name.clone(),
        permission: None,
        cooldown_seconds: state.config().kits.default_cooldown_seconds,
        items,
        commands: Vec::new(),
        description: String::new(),
    };
    {
        let mut kits = write(&state.kits);
        if !kits.kits.contains_key(&name) && kits.kits.len() >= MAX_KITS {
            return Err(fail(state, "The kit limit has been reached."));
        }
        kits.kits.insert(name.clone(), kit);
    }
    state.save_kits();
    text::send_player_msg(&player, state, &format!("&aKit '&f{name}&a' created."));
    Ok(0)
}

fn delete(state: &State, sender: &CommandSender, args: &ConsumedArgs) -> Result<i32, CommandError> {
    let raw = arg_string(args, "name").ok_or_else(|| fail(state, "Usage: /delkit <name>"))?;
    let name = normalize_key(&raw).ok_or_else(|| fail(state, "Invalid kit name."))?;
    if write(&state.kits).kits.remove(&name).is_none() {
        return Err(fail(state, &format!("No kit named '{name}'.")));
    }
    state.save_kits();
    text::send(sender, state, &format!("&aKit '&f{name}&a' deleted."));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_vanilla_enchantment_ids() {
        assert_eq!(
            enchantment_from_id("sharpness"),
            Some(Enchantment::Sharpness)
        );
        assert_eq!(
            enchantment_from_id("minecraft:bane_of_arthropods"),
            Some(Enchantment::BaneOfArthropods)
        );
        assert_eq!(
            enchantment_from_id("minecraft:luck-of-the-sea"),
            Some(Enchantment::LuckOfTheSea)
        );
        assert_eq!(enchantment_from_id("other_plugin:lifesteal"), None);
        assert_eq!(
            enchantment_id(Enchantment::SwiftSneak),
            "minecraft:swift_sneak"
        );
    }
}
