//! Legacy Minecraft colour codes, parsed once into a host-neutral form.
//!
//! The plugin never sends raw `&`/`§` strings to the host. It parses them here
//! (including `&#RRGGBB` and Bungee-style `&x&R&R&G&G&B&B`) and the adapter
//! turns the resulting segments into `TextComponent`s. Keeping the parser in
//! `puc-core` means the colour rules are covered by normal unit tests.

/// One of the sixteen legacy Minecraft colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedColor {
    /// `&0`
    Black,
    /// `&1`
    DarkBlue,
    /// `&2`
    DarkGreen,
    /// `&3`
    DarkAqua,
    /// `&4`
    DarkRed,
    /// `&5`
    DarkPurple,
    /// `&6`
    Gold,
    /// `&7`
    Gray,
    /// `&8`
    DarkGray,
    /// `&9`
    Blue,
    /// `&a`
    Green,
    /// `&b`
    Aqua,
    /// `&c`
    Red,
    /// `&d`
    LightPurple,
    /// `&e`
    Yellow,
    /// `&f`
    White,
}

impl NamedColor {
    /// Returns the legacy code character for this colour.
    #[must_use]
    pub const fn code(self) -> char {
        match self {
            Self::Black => '0',
            Self::DarkBlue => '1',
            Self::DarkGreen => '2',
            Self::DarkAqua => '3',
            Self::DarkRed => '4',
            Self::DarkPurple => '5',
            Self::Gold => '6',
            Self::Gray => '7',
            Self::DarkGray => '8',
            Self::Blue => '9',
            Self::Green => 'a',
            Self::Aqua => 'b',
            Self::Red => 'c',
            Self::LightPurple => 'd',
            Self::Yellow => 'e',
            Self::White => 'f',
        }
    }

    const fn from_code(code: char) -> Option<Self> {
        Some(match code {
            '0' => Self::Black,
            '1' => Self::DarkBlue,
            '2' => Self::DarkGreen,
            '3' => Self::DarkAqua,
            '4' => Self::DarkRed,
            '5' => Self::DarkPurple,
            '6' => Self::Gold,
            '7' => Self::Gray,
            '8' => Self::DarkGray,
            '9' => Self::Blue,
            'a' | 'A' => Self::Green,
            'b' | 'B' => Self::Aqua,
            'c' | 'C' => Self::Red,
            'd' | 'D' => Self::LightPurple,
            'e' | 'E' => Self::Yellow,
            'f' | 'F' => Self::White,
            _ => return None,
        })
    }
}

/// A colour that is either one of the sixteen legacy colours or a 24-bit RGB value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// A legacy palette colour.
    Named(NamedColor),
    /// A `#RRGGBB` colour.
    Rgb(u8, u8, u8),
}

/// The formatting state that applies to a [`Segment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// Foreground colour.
    pub color: Option<Color>,
    /// Bold (`&l`).
    pub bold: bool,
    /// Italic (`&o`).
    pub italic: bool,
    /// Underline (`&n`).
    pub underlined: bool,
    /// Strikethrough (`&m`).
    pub strikethrough: bool,
    /// Obfuscated (`&k`).
    pub obfuscated: bool,
}

impl Style {
    /// Resets formatting, as a legacy colour code does.
    const fn with_color(color: Color) -> Self {
        Self {
            color: Some(color),
            ..Self::new()
        }
    }

    /// Returns an empty style.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            color: None,
            bold: false,
            italic: false,
            underlined: false,
            strikethrough: false,
            obfuscated: false,
        }
    }
}

/// A run of text that shares one [`Style`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// The literal text of this run, with no colour codes left in it.
    pub text: String,
    /// Formatting applied to [`Segment::text`].
    pub style: Style,
}

/// Text split into styled runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StyledText {
    /// The styled runs, in order.
    pub segments: Vec<Segment>,
}

impl StyledText {
    /// Parses a legacy formatted string.
    ///
    /// `&` and `§` are accepted as code symbols. `&&` produces a literal `&`.
    #[must_use]
    pub fn parse(input: &str) -> Self {
        Self::parse_with_symbols(input, &['&', '§'])
    }

    /// Parses a legacy formatted string with a custom code symbol.
    #[must_use]
    pub fn parse_with_code(input: &str, symbol: char) -> Self {
        Self::parse_with_symbols(input, &[symbol])
    }

    fn parse_with_symbols(input: &str, symbols: &[char]) -> Self {
        let chars: Vec<char> = input.chars().collect();
        let mut out = Self::default();
        let mut style = Style::new();
        let mut buffer = String::new();
        let mut index = 0;

        while index < chars.len() {
            let current = chars[index];
            if !symbols.contains(&current) {
                buffer.push(current);
                index += 1;
                continue;
            }

            // A doubled symbol is an escaped literal symbol.
            if chars.get(index + 1) == Some(&current) {
                buffer.push(current);
                index += 2;
                continue;
            }

            let Some(next) = chars.get(index + 1).copied() else {
                buffer.push(current);
                break;
            };

            if next == '#' {
                if let Some((rgb, consumed)) = parse_hex(&chars[index + 2..]) {
                    push_segment(&mut out, &mut buffer, style);
                    style = Style::with_color(Color::Rgb(rgb.0, rgb.1, rgb.2));
                    index += 2 + consumed;
                    continue;
                }
                buffer.push(current);
                index += 1;
                continue;
            }

            if next == 'x' || next == 'X' {
                if let Some((rgb, consumed)) = parse_bungee_hex(&chars[index + 2..], current) {
                    push_segment(&mut out, &mut buffer, style);
                    style = Style::with_color(Color::Rgb(rgb.0, rgb.1, rgb.2));
                    index += 2 + consumed;
                    continue;
                }
                buffer.push(current);
                index += 1;
                continue;
            }

            if let Some(color) = NamedColor::from_code(next) {
                push_segment(&mut out, &mut buffer, style);
                style = Style::with_color(Color::Named(color));
                index += 2;
                continue;
            }

            match next.to_ascii_lowercase() {
                'k' => {
                    push_segment(&mut out, &mut buffer, style);
                    style.obfuscated = true;
                }
                'l' => {
                    push_segment(&mut out, &mut buffer, style);
                    style.bold = true;
                }
                'm' => {
                    push_segment(&mut out, &mut buffer, style);
                    style.strikethrough = true;
                }
                'n' => {
                    push_segment(&mut out, &mut buffer, style);
                    style.underlined = true;
                }
                'o' => {
                    push_segment(&mut out, &mut buffer, style);
                    style.italic = true;
                }
                'r' => {
                    push_segment(&mut out, &mut buffer, style);
                    style = Style::new();
                }
                _ => {
                    buffer.push(current);
                    buffer.push(next);
                    index += 2;
                    continue;
                }
            }
            index += 2;
        }

        push_segment(&mut out, &mut buffer, style);
        out
    }

    /// Returns the text with every code removed.
    #[must_use]
    pub fn plain(&self) -> String {
        self.segments
            .iter()
            .map(|segment| segment.text.as_str())
            .collect()
    }

    /// Returns `true` when there is no visible text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.iter().all(|segment| segment.text.is_empty())
    }

    /// Serialises back to a legacy string using `symbol` as the code character.
    #[must_use]
    pub fn to_legacy(&self, symbol: char) -> String {
        let mut out = String::new();
        let mut previous = Style::new();
        for segment in &self.segments {
            let style = segment.style;
            let lost_formatting = (previous.bold && !style.bold)
                || (previous.italic && !style.italic)
                || (previous.underlined && !style.underlined)
                || (previous.strikethrough && !style.strikethrough)
                || (previous.obfuscated && !style.obfuscated);
            if (style.color.is_none() && previous.color.is_some()) || lost_formatting {
                out.push_str(&format!("{symbol}r"));
                previous = Style::new();
            }
            if style.color != previous.color
                && let Some(color) = style.color
            {
                match color {
                    Color::Named(named) => {
                        out.push(symbol);
                        out.push(named.code());
                    }
                    Color::Rgb(r, g, b) => {
                        out.push_str(&format!("{symbol}#{r:02x}{g:02x}{b:02x}"));
                    }
                }
                // A legacy colour code clears formatting.
                previous = Style::with_color(color);
            }
            if style.obfuscated && !previous.obfuscated {
                out.push_str(&format!("{symbol}k"));
            }
            if style.bold && !previous.bold {
                out.push_str(&format!("{symbol}l"));
            }
            if style.strikethrough && !previous.strikethrough {
                out.push_str(&format!("{symbol}m"));
            }
            if style.underlined && !previous.underlined {
                out.push_str(&format!("{symbol}n"));
            }
            if style.italic && !previous.italic {
                out.push_str(&format!("{symbol}o"));
            }
            out.push_str(&segment.text);
            previous = style;
        }
        out
    }
}

fn parse_hex(chars: &[char]) -> Option<((u8, u8, u8), usize)> {
    if chars.len() < 6 {
        return None;
    }
    let mut value = 0_u32;
    for ch in &chars[..6] {
        value = value.checked_mul(16)? + ch.to_digit(16)?;
    }
    Some((((value >> 16) as u8, (value >> 8) as u8, value as u8), 6))
}

fn parse_bungee_hex(chars: &[char], symbol: char) -> Option<((u8, u8, u8), usize)> {
    // Expected: &x&R&R&G&G&B&B (twelve characters after the `x`).
    if chars.len() < 12 {
        return None;
    }
    let mut digits = [0_u8; 6];
    for (slot, digit) in digits.iter_mut().enumerate() {
        if chars[slot * 2] != symbol {
            return None;
        }
        *digit = chars[slot * 2 + 1].to_digit(16)? as u8;
    }
    Some((
        (
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
        ),
        12,
    ))
}

fn push_segment(out: &mut StyledText, buffer: &mut String, style: Style) {
    if buffer.is_empty() {
        return;
    }
    let text = std::mem::take(buffer);
    if let Some(last) = out.segments.last_mut()
        && last.style == style
    {
        last.text.push_str(&text);
        return;
    }
    out.segments.push(Segment { text, style });
}

/// Replaces `{key}` placeholders in `template` in one pass.
///
/// Unknown placeholders are left untouched so configuration mistakes are visible.
#[must_use]
pub fn apply_placeholders(template: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut cursor = 0;
    while let Some(open) = template[cursor..].find('{').map(|offset| cursor + offset) {
        out.push_str(&template[cursor..open]);
        let after = &template[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&template[open..]);
            return out;
        };
        let key = &after[..close];
        if let Some((_, value)) = pairs.iter().find(|(candidate, _)| *candidate == key) {
            out.push_str(value);
            cursor = open + 1 + close + 1;
        } else {
            out.push('{');
            cursor = open + 1;
        }
    }
    out.push_str(&template[cursor..]);
    out
}

/// Removes all legacy codes from `input`.
#[must_use]
pub fn strip_codes(input: &str) -> String {
    StyledText::parse(input).plain()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styles(input: &str) -> Vec<(String, Style)> {
        StyledText::parse(input)
            .segments
            .into_iter()
            .map(|segment| (segment.text, segment.style))
            .collect()
    }

    #[test]
    fn parses_named_colours_and_styles() {
        let parsed = styles("&6Hello &lWorld&r!");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0, "Hello ");
        assert_eq!(parsed[0].1.color, Some(Color::Named(NamedColor::Gold)));
        assert_eq!(parsed[1].0, "World");
        assert!(parsed[1].1.bold);
        assert_eq!(parsed[2].0, "!");
        assert_eq!(parsed[2].1, Style::new());
    }

    #[test]
    fn parses_section_sign_colours_and_styles() {
        let parsed = styles("§6Hello §lWorld§r!");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0, "Hello ");
        assert_eq!(parsed[0].1.color, Some(Color::Named(NamedColor::Gold)));
        assert!(parsed[1].1.bold);
        assert_eq!(parsed[2].0, "!");
    }

    #[test]
    fn parses_mixed_code_symbols() {
        let parsed = styles("&6Gold §aGreen");
        assert_eq!(parsed[0].1.color, Some(Color::Named(NamedColor::Gold)));
        assert_eq!(parsed[1].1.color, Some(Color::Named(NamedColor::Green)));
    }

    #[test]
    fn escapes_doubled_section_sign() {
        assert_eq!(
            StyledText::parse("§§6 is not gold").plain(),
            "§6 is not gold"
        );
    }

    #[test]
    fn parses_ampersand_hex() {
        let parsed = styles("&#12ab34Hi");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "Hi");
        assert_eq!(parsed[0].1.color, Some(Color::Rgb(0x12, 0xab, 0x34)));
    }

    #[test]
    fn parses_bungee_hex() {
        let parsed = styles("&x&f&f&0&0&a&aHi");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].1.color, Some(Color::Rgb(0xff, 0x00, 0xaa)));
    }

    #[test]
    fn keeps_invalid_hex_literal() {
        let parsed = styles("&#gg0000Hi");
        assert_eq!(parsed[0].0, "&#gg0000Hi");
        assert_eq!(parsed[0].1.color, None);
    }

    #[test]
    fn escapes_doubled_code_symbol() {
        assert_eq!(
            StyledText::parse("&&6 is not gold").plain(),
            "&6 is not gold"
        );
    }

    #[test]
    fn trailing_symbol_is_literal() {
        assert_eq!(StyledText::parse("abc&").plain(), "abc&");
    }

    #[test]
    fn merges_adjacent_equal_styles() {
        let parsed = styles("&aone&atwo");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "onetwo");
    }

    #[test]
    fn colour_resets_formatting_like_vanilla() {
        let parsed = styles("&lBold&aGreen");
        assert!(parsed[0].1.bold);
        assert!(!parsed[1].1.bold);
        assert_eq!(parsed[1].1.color, Some(Color::Named(NamedColor::Green)));
    }

    #[test]
    fn round_trips_through_legacy() {
        let source = "&6Gold &lBold &rPlain";
        let parsed = StyledText::parse(source);
        assert_eq!(StyledText::parse(&parsed.to_legacy('&')), parsed);
    }

    #[test]
    fn placeholders_only_replace_known_keys() {
        assert_eq!(
            apply_placeholders("{player} has {missing}", &[("player", "Alex")]),
            "Alex has {missing}"
        );
        assert_eq!(
            apply_placeholders("{a}", &[("a", "{b}"), ("b", "x")]),
            "{b}"
        );
    }

    #[test]
    fn strips_codes_for_console_and_logs() {
        assert_eq!(strip_codes("&cRed &lBold"), "Red Bold");
    }
}
