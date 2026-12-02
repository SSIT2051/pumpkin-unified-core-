//! Integer money arithmetic.
//!
//! Balances are stored in cents so repeated payments cannot drift the way
//! floating point balances do. Configuration still accepts decimals.

/// Number of cents in one currency unit.
pub const CENTS_PER_UNIT: i64 = 100;

/// Why an amount could not be parsed or converted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoneyError {
    /// The input was empty.
    Empty,
    /// The input was not a valid number.
    Invalid,
    /// The amount is not finite or does not fit in `i64` cents.
    OutOfRange,
}

impl std::fmt::Display for MoneyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "the amount is empty"),
            Self::Invalid => write!(f, "that is not a valid amount"),
            Self::OutOfRange => write!(f, "the amount is out of range"),
        }
    }
}

impl std::error::Error for MoneyError {}

/// An amount of money stored as a whole number of cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Money(i64);

impl Money {
    /// A zero balance.
    pub const ZERO: Self = Self(0);

    /// Wraps a raw cent value.
    #[must_use]
    pub const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    /// Converts decimal units into cents, rounding to the nearest cent.
    pub fn from_units(units: f64) -> Result<Self, MoneyError> {
        if !units.is_finite() {
            return Err(MoneyError::OutOfRange);
        }
        let cents = (units * CENTS_PER_UNIT as f64).round();
        // `i64::MAX as f64` rounds up to 2^63, which is outside the i64 range.
        if cents >= i64::MAX as f64 || cents < i64::MIN as f64 {
            return Err(MoneyError::OutOfRange);
        }
        Ok(Self(cents as i64))
    }

    /// Returns the raw cent value.
    #[must_use]
    pub const fn cents(self) -> i64 {
        self.0
    }

    /// Returns the amount in decimal units.
    #[must_use]
    pub fn units(self) -> f64 {
        self.0 as f64 / CENTS_PER_UNIT as f64
    }

    /// Adds two amounts without overflowing.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// Subtracts two amounts without overflowing.
    #[must_use]
    pub const fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }

    /// Clamps the amount into `[min, max]`.
    #[must_use]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self(self.0.clamp(min.0, max.0))
    }

    /// Formats the amount using `template`, where `{symbol}` and `{amount}` are replaced.
    #[must_use]
    pub fn format(self, symbol: &str, template: &str, decimals: u8) -> String {
        let amount = format_units(self.0, decimals);
        template
            .replace("{symbol}", symbol)
            .replace("{amount}", &amount)
    }

    /// Formats the amount compactly, for example `1.2K` or `3.4M`.
    #[must_use]
    pub fn format_compact(self) -> String {
        format_compact(self.0)
    }
}

/// Parses a user-entered amount such as `100`, `1.5k`, `2,500` or `-3`.
pub fn parse_amount(input: &str) -> Result<Money, MoneyError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(MoneyError::Empty);
    }
    let cleaned: String = input
        .chars()
        .filter(|ch| *ch != ',' && *ch != '_')
        .collect();
    let lower = cleaned.to_ascii_lowercase();
    let (number, multiplier) = match lower.chars().last() {
        Some('k') => (&lower[..lower.len() - 1], 1_000_f64),
        Some('m') => (&lower[..lower.len() - 1], 1_000_000_f64),
        Some('b') => (&lower[..lower.len() - 1], 1_000_000_000_f64),
        _ => (lower.as_str(), 1_f64),
    };
    let value: f64 = number.parse().map_err(|_| MoneyError::Invalid)?;
    Money::from_units(value * multiplier)
}

fn format_units(cents: i64, decimals: u8) -> String {
    let decimals = decimals.min(2);
    let negative = cents < 0;
    let absolute = cents.unsigned_abs();
    let whole = absolute / CENTS_PER_UNIT as u64;
    let fraction = absolute % CENTS_PER_UNIT as u64;
    let mut text = group_thousands(whole);
    if decimals > 0 {
        let scale = 10_u64.pow(u32::from(decimals.min(2)));
        let scaled = fraction * scale / CENTS_PER_UNIT as u64;
        text.push('.');
        text.push_str(&format!("{scaled:0width$}", width = decimals as usize));
    }
    if negative {
        text.insert(0, '-');
    }
    text
}

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_compact(cents: i64) -> String {
    let units = cents as f64 / CENTS_PER_UNIT as f64;
    let absolute = units.abs();
    let (scaled, suffix) = if absolute >= 1_000_000_000.0 {
        (units / 1_000_000_000.0, "B")
    } else if absolute >= 1_000_000.0 {
        (units / 1_000_000.0, "M")
    } else if absolute >= 1_000.0 {
        (units / 1_000.0, "K")
    } else {
        return format!("{units:.2}");
    };
    format!("{scaled:.1}{suffix}")
}

/// Splits `amount` into `(net, tax)` using `percent` (0-100).
#[must_use]
pub fn apply_tax(amount: Money, percent: f64) -> (Money, Money) {
    if !percent.is_finite() || percent <= 0.0 {
        return (amount, Money::ZERO);
    }
    let percent = percent.min(100.0);
    let tax = (amount.cents() as f64 * percent / 100.0).round() as i64;
    let tax = tax.clamp(0, amount.cents().max(0));
    (
        Money::from_cents(amount.cents() - tax),
        Money::from_cents(tax),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_units_without_drift() {
        assert_eq!(Money::from_units(1.006).unwrap().cents(), 101);
        assert_eq!(Money::from_units(0.1).unwrap().cents(), 10);
        assert_eq!(Money::from_units(-2.5).unwrap().cents(), -250);
        assert!(Money::from_units(f64::NAN).is_err());
        assert!(Money::from_units(i64::MAX as f64).is_err());
    }

    #[test]
    fn parses_shorthand_amounts() {
        assert_eq!(parse_amount("100").unwrap().cents(), 10_000);
        assert_eq!(parse_amount("1.5k").unwrap().cents(), 150_000);
        assert_eq!(parse_amount("2,500").unwrap().cents(), 250_000);
        assert_eq!(parse_amount("1m").unwrap().cents(), 100_000_000);
        assert_eq!(parse_amount("-3").unwrap().cents(), -300);
        assert_eq!(parse_amount(" "), Err(MoneyError::Empty));
        assert_eq!(parse_amount("abc"), Err(MoneyError::Invalid));
    }

    #[test]
    fn formats_with_symbol_template_and_grouping() {
        let money = Money::from_cents(123_456_789);
        assert_eq!(money.format("$", "{symbol}{amount}", 2), "$1,234,567.89");
        assert_eq!(
            Money::from_cents(500).format("coins", "{amount} {symbol}", 0),
            "5 coins"
        );
        assert_eq!(
            Money::from_cents(-150).format("$", "{symbol}{amount}", 2),
            "$-1.50"
        );
    }

    #[test]
    fn formats_compact_balances() {
        assert_eq!(Money::from_cents(125_000).format_compact(), "1.2K");
        assert_eq!(Money::from_cents(250_000_000).format_compact(), "2.5M");
        assert_eq!(Money::from_cents(42_00).format_compact(), "42.00");
    }

    #[test]
    fn tax_is_taken_from_the_amount() {
        let (net, tax) = apply_tax(Money::from_cents(10_000), 5.0);
        assert_eq!(net.cents(), 9_500);
        assert_eq!(tax.cents(), 500);
        let (net, tax) = apply_tax(Money::from_cents(100), -5.0);
        assert_eq!((net.cents(), tax.cents()), (100, 0));
    }

    #[test]
    fn arithmetic_saturates() {
        assert_eq!(
            Money::from_cents(i64::MAX)
                .saturating_add(Money::from_cents(1))
                .cents(),
            i64::MAX
        );
        assert_eq!(
            Money::from_cents(5)
                .clamp(Money::ZERO, Money::from_cents(3))
                .cents(),
            3
        );
    }
}
