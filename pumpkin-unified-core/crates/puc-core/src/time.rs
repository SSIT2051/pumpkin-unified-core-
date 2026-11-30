//! Duration and calendar helpers used by commands, cooldowns and logs.

use std::time::{SystemTime, UNIX_EPOCH};

/// Why a duration string could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DurationError {
    /// The input was empty or only whitespace.
    Empty,
    /// A unit was not recognised.
    UnknownUnit(String),
    /// A number was missing where one was expected.
    MissingNumber,
    /// The duration overflowed.
    Overflow,
}

impl std::fmt::Display for DurationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "the duration is empty"),
            Self::UnknownUnit(unit) => write!(f, "unknown time unit '{unit}'"),
            Self::MissingNumber => write!(f, "a number is missing"),
            Self::Overflow => write!(f, "the duration is too large"),
        }
    }
}

impl std::error::Error for DurationError {}

/// Parses a human duration such as `1d2h30m`, `90s`, `2 weeks` or `1:30`.
///
/// A bare number is treated as seconds. Units are case-insensitive.
pub fn parse_duration(input: &str) -> Result<u64, DurationError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(DurationError::Empty);
    }

    if input.contains(':') {
        return parse_clock(input);
    }

    if input.chars().all(|ch| ch.is_ascii_digit()) {
        return input.parse::<u64>().map_err(|_| DurationError::Overflow);
    }

    let mut total: u64 = 0;
    let mut number = String::new();
    let mut unit = String::new();

    for ch in input.chars() {
        if ch.is_ascii_digit() {
            if !unit.is_empty() {
                total = add_unit(total, &number, &unit)?;
                number.clear();
                unit.clear();
            }
            number.push(ch);
        } else if ch.is_whitespace() {
            if !number.is_empty() && !unit.is_empty() {
                total = add_unit(total, &number, &unit)?;
                number.clear();
                unit.clear();
            }
        } else if ch.is_ascii_alphabetic() {
            unit.push(ch);
        } else {
            return Err(DurationError::UnknownUnit(ch.to_string()));
        }
    }

    if !number.is_empty() {
        if unit.is_empty() {
            total = total
                .checked_add(number.parse::<u64>().map_err(|_| DurationError::Overflow)?)
                .ok_or(DurationError::Overflow)?;
        } else {
            total = add_unit(total, &number, &unit)?;
        }
    } else if !unit.is_empty() {
        return Err(DurationError::MissingNumber);
    }

    Ok(total)
}

fn parse_clock(input: &str) -> Result<u64, DurationError> {
    let parts: Vec<&str> = input.split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return Err(DurationError::UnknownUnit(input.to_string()));
    }
    let mut total = 0_u64;
    for part in parts {
        let value = part
            .trim()
            .parse::<u64>()
            .map_err(|_| DurationError::MissingNumber)?;
        total = total
            .checked_mul(60)
            .and_then(|value_total| value_total.checked_add(value))
            .ok_or(DurationError::Overflow)?;
    }
    Ok(total)
}

fn add_unit(total: u64, number: &str, unit: &str) -> Result<u64, DurationError> {
    let value = number.parse::<u64>().map_err(|_| DurationError::Overflow)?;
    let seconds = match unit.to_ascii_lowercase().as_str() {
        "s" | "sec" | "secs" | "second" | "seconds" => 1,
        "m" | "min" | "mins" | "minute" | "minutes" => 60,
        "h" | "hr" | "hrs" | "hour" | "hours" => 60 * 60,
        "d" | "day" | "days" => 24 * 60 * 60,
        "w" | "week" | "weeks" => 7 * 24 * 60 * 60,
        "mo" | "month" | "months" => 30 * 24 * 60 * 60,
        "y" | "year" | "years" => 365 * 24 * 60 * 60,
        other => return Err(DurationError::UnknownUnit(other.to_string())),
    };
    value
        .checked_mul(seconds)
        .and_then(|part| total.checked_add(part))
        .ok_or(DurationError::Overflow)
}

/// Formats a duration as a compact human string, for example `2d 3h 4m 5s`.
#[must_use]
pub fn format_duration(seconds: u64) -> String {
    if seconds == 0 {
        return "0s".to_string();
    }
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let secs = seconds % 60;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 {
        parts.push(format!("{hours}h"));
    }
    if minutes > 0 {
        parts.push(format!("{minutes}m"));
    }
    if secs > 0 {
        parts.push(format!("{secs}s"));
    }
    parts.join(" ")
}

/// Formats a duration as `HH:MM:SS` (or `Dd HH:MM:SS` when it spans days).
#[must_use]
pub fn format_clock(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let secs = seconds % 60;
    if days > 0 {
        format!("{days}d {hours:02}:{minutes:02}:{secs:02}")
    } else {
        format!("{hours:02}:{minutes:02}:{secs:02}")
    }
}

/// Returns the current Unix time in seconds, clamped at the epoch.
#[must_use]
pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Formats a Unix timestamp as `YYYY-MM-DD HH:MM:SS` in UTC.
#[must_use]
pub fn format_datetime(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let seconds_of_day = unix.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hours = seconds_of_day / 3_600;
    let minutes = (seconds_of_day % 3_600) / 60;
    let seconds = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02} {hours:02}:{minutes:02}:{seconds:02}")
}

/// Formats a timestamp relative to `now`, for example `5m ago` or `in 2h`.
#[must_use]
pub fn format_relative(unix: i64, now: i64) -> String {
    let delta = now.saturating_sub(unix);
    if delta.unsigned_abs() < 10 {
        return "just now".to_string();
    }
    let text = format_duration(delta.unsigned_abs());
    if delta > 0 {
        format!("{text} ago")
    } else {
        format!("in {text}")
    }
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compound_durations() {
        assert_eq!(parse_duration("1d2h30m").unwrap(), 95_400);
        assert_eq!(parse_duration("2 weeks").unwrap(), 1_209_600);
        assert_eq!(parse_duration("90S").unwrap(), 90);
        assert_eq!(parse_duration("1:30").unwrap(), 90);
        assert_eq!(parse_duration("1:02:03").unwrap(), 3_723);
    }

    #[test]
    fn bare_number_is_seconds() {
        assert_eq!(parse_duration("45").unwrap(), 45);
    }

    #[test]
    fn rejects_bad_durations() {
        assert_eq!(parse_duration("  "), Err(DurationError::Empty));
        assert_eq!(
            parse_duration("5 potatoes"),
            Err(DurationError::UnknownUnit("potatoes".to_string()))
        );
        assert_eq!(parse_duration("h"), Err(DurationError::MissingNumber));
        assert_eq!(
            parse_duration("1.5h"),
            Err(DurationError::UnknownUnit(".".to_string()))
        );
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_duration(0), "0s");
        assert_eq!(format_duration(95_400), "1d 2h 30m");
        assert_eq!(format_clock(3_723), "01:02:03");
        assert_eq!(format_clock(90_061), "1d 01:01:01");
    }

    #[test]
    fn formats_known_calendar_dates() {
        assert_eq!(format_datetime(0), "1970-01-01 00:00:00");
        assert_eq!(format_datetime(1_709_164_800), "2024-02-29 00:00:00");
        assert_eq!(format_datetime(1_735_689_599), "2024-12-31 23:59:59");
    }

    #[test]
    fn formats_relative_times() {
        assert_eq!(format_relative(100, 100), "just now");
        assert_eq!(format_relative(100, 160), "1m ago");
        assert_eq!(format_relative(160, 100), "in 1m");
    }
}
