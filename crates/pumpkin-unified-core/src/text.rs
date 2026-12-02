//! Conversion from `puc-core` styled text to Pumpkin text components.

use puc_core::text::{Color, NamedColor as CoreColor, StyledText};
use pumpkin_plugin_api::{
    Server,
    command::CommandSender,
    common::RgbColor,
    player::Player,
    text::{NamedColor, TextComponent},
};

use crate::state::State;

/// Converts styled text into a component tree.
#[must_use]
pub fn component(styled: &StyledText) -> TextComponent {
    if styled.segments.is_empty() {
        return TextComponent::text("");
    }
    let mut root = TextComponent::text("");
    for segment in &styled.segments {
        let mut child = TextComponent::text(&segment.text);
        if let Some(color) = segment.style.color {
            child = match color {
                Color::Named(named) => child.color_named(named_color(named)),
                Color::Rgb(r, g, b) => child.color_rgb(RgbColor { r, g, b }),
            };
        }
        if segment.style.bold {
            child = child.bold(true);
        }
        if segment.style.italic {
            child = child.italic(true);
        }
        if segment.style.underlined {
            child = child.underlined(true);
        }
        if segment.style.strikethrough {
            child = child.strikethrough(true);
        }
        if segment.style.obfuscated {
            child = child.obfuscated(true);
        }
        root = root.add_child(child);
    }
    root
}

/// Parses a legacy formatted string.
#[must_use]
pub fn parse(input: &str) -> TextComponent {
    component(&StyledText::parse(input))
}

/// Escapes code symbols in player-controlled text so it cannot inject colours.
#[must_use]
pub fn escape_codes(input: &str) -> String {
    input.replace('&', "&&").replace('§', "§§")
}

/// Builds a prefixed plugin message.
#[must_use]
pub fn msg(state: &State, text: &str) -> TextComponent {
    let prefix = state.config().general.prefix;
    if prefix.is_empty() {
        parse(text)
    } else {
        parse(&format!("{prefix} &r{text}"))
    }
}

/// Sends a prefixed plugin message to a command sender.
pub fn send(sender: &CommandSender, state: &State, text: &str) {
    sender.send_message(msg(state, text));
}

/// Sends an error message to a command sender.
pub fn send_error(sender: &CommandSender, state: &State, text: &str) {
    sender.send_error(msg(state, text));
}

/// Sends a component to a player.
pub fn send_player(player: &Player, text: TextComponent) {
    player.send_system_message(text, false);
}

/// Sends a prefixed message to a player.
pub fn send_player_msg(player: &Player, state: &State, text: &str) {
    send_player(player, msg(state, text));
}

/// Broadcasts a legacy formatted string to every online player.
pub fn broadcast(server: &Server, text: &str) {
    for player in server.get_all_players() {
        player.send_system_message(parse(text), false);
    }
}

/// Broadcasts a prefixed message to every online player.
pub fn broadcast_msg(server: &Server, state: &State, text: &str) {
    let prefix = state.config().general.prefix;
    let line = if prefix.is_empty() {
        text.to_string()
    } else {
        format!("{prefix} &r{text}")
    };
    broadcast(server, &line);
}

/// Replaces `{key}` placeholders in a template.
#[must_use]
pub fn replace(template: &str, pairs: &[(&str, &str)]) -> String {
    puc_core::text::apply_placeholders(template, pairs)
}

const fn named_color(color: CoreColor) -> NamedColor {
    match color {
        CoreColor::Black => NamedColor::Black,
        CoreColor::DarkBlue => NamedColor::DarkBlue,
        CoreColor::DarkGreen => NamedColor::DarkGreen,
        CoreColor::DarkAqua => NamedColor::DarkAqua,
        CoreColor::DarkRed => NamedColor::DarkRed,
        CoreColor::DarkPurple => NamedColor::DarkPurple,
        CoreColor::Gold => NamedColor::Gold,
        CoreColor::Gray => NamedColor::Gray,
        CoreColor::DarkGray => NamedColor::DarkGray,
        CoreColor::Blue => NamedColor::Blue,
        CoreColor::Green => NamedColor::Green,
        CoreColor::Aqua => NamedColor::Aqua,
        CoreColor::Red => NamedColor::Red,
        CoreColor::LightPurple => NamedColor::LightPurple,
        CoreColor::Yellow => NamedColor::Yellow,
        CoreColor::White => NamedColor::White,
    }
}
