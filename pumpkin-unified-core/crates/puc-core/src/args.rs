//! Argument splitting and scalar parsing for command handlers.

/// Splits a command tail into arguments, honouring double and single quotes.
///
/// `"two words"` becomes one argument, and `\"` escapes a quote inside a quoted
/// argument. An unterminated quote consumes the rest of the input.
#[must_use]
pub fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut has_argument = false;

    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            has_argument = true;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            escaped = true;
            continue;
        }
        if let Some(active) = quote {
            if ch == active {
                quote = None;
            } else {
                current.push(ch);
            }
            has_argument = true;
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                has_argument = true;
            }
            ch if ch.is_whitespace() => {
                if has_argument {
                    args.push(std::mem::take(&mut current));
                    has_argument = false;
                }
            }
            ch => {
                current.push(ch);
                has_argument = true;
            }
        }
    }
    if has_argument {
        args.push(current);
    }
    args
}

/// Joins arguments from `start` with single spaces.
#[must_use]
pub fn join_from(args: &[String], start: usize) -> String {
    args.get(start..).unwrap_or_default().join(" ")
}

/// Parses a boolean word.
#[must_use]
pub fn parse_bool(input: &str) -> Option<bool> {
    match input.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "y" | "1" | "enable" | "enabled" => Some(true),
        "false" | "off" | "no" | "n" | "0" | "disable" | "disabled" => Some(false),
        _ => None,
    }
}

/// Parses a signed integer.
#[must_use]
pub fn parse_i64(input: &str) -> Option<i64> {
    input.trim().replace([',', '_'], "").parse().ok()
}

/// Parses an unsigned integer.
#[must_use]
pub fn parse_u64(input: &str) -> Option<u64> {
    input.trim().replace([',', '_'], "").parse().ok()
}

/// Parses a `usize`.
#[must_use]
pub fn parse_usize(input: &str) -> Option<usize> {
    input.trim().parse().ok()
}

/// Parses a finite `f64`.
#[must_use]
pub fn parse_f64(input: &str) -> Option<f64> {
    input
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// Truncates `input` to at most `max` characters, adding an ellipsis.
#[must_use]
pub fn truncate(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_string();
    }
    let mut out: String = input.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_plain_and_quoted_arguments() {
        assert_eq!(split_args("one two  three"), vec!["one", "two", "three"]);
        assert_eq!(
            split_args(r#"say "hello world" now"#),
            vec!["say", "hello world", "now"]
        );
        assert_eq!(
            split_args("msg 'single quoted'"),
            vec!["msg", "single quoted"]
        );
        assert_eq!(
            split_args(r#"say "a \"quote\"""#),
            vec!["say", "a \"quote\""]
        );
        assert_eq!(split_args("   "), Vec::<String>::new());
    }

    #[test]
    fn joins_the_tail() {
        let args = split_args("ban Alex being rude");
        assert_eq!(join_from(&args, 1), "Alex being rude");
        assert_eq!(join_from(&args, 9), "");
    }

    #[test]
    fn parses_scalars() {
        assert_eq!(parse_bool("YES"), Some(true));
        assert_eq!(parse_bool("off"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(parse_i64("1,234"), Some(1_234));
        assert_eq!(parse_u64("-1"), None);
        assert_eq!(parse_usize("42"), Some(42));
        assert_eq!(parse_f64("NaN"), None);
        assert_eq!(parse_f64("2.5"), Some(2.5));
    }

    #[test]
    fn truncates_by_characters_not_bytes() {
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("héllo", 2), "h…");
    }
}
