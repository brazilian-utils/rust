/// Currency formatting utilities for Brazilian Real (BRL).
const ONES: &[&str] = &[
    "", "um", "dois", "três", "quatro", "cinco", "seis", "sete", "oito", "nove",
];

const TENS_TEENS: &[&str] = &[
    "",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];

const TENS: &[&str] = &[
    "",
    "dez",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
];

const HUNDREDS: &[&str] = &[
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];

/// Convert an integer to its Portuguese (Brazilian) word representation.
///
/// # Arguments
///
/// * `n` - The number to convert (0-999,999,999,999,999,999)
///
/// # Returns
///
/// The number written in words in Brazilian Portuguese.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::number_to_words;
///
/// assert_eq!(number_to_words(123), "cento e vinte e três");
/// assert_eq!(number_to_words(1000), "mil");
/// ```
pub fn number_to_words(n: i64) -> String {
    let words = magnitude_to_words(n.unsigned_abs());
    if n < 0 {
        format!("menos {}", words)
    } else {
        words
    }
}

/// What joins a group to the rest of the number.
///
/// Lei 14.822/2024 (LOA), art. 1º: no comma between groups, and "e" only before
/// the last group, when it is below 100 or a round hundred: "mil e quatrocentos
/// reais", "mil quinhentos e dezoito reais", "um milhão dois mil e cem reais".
fn connector_before(mut rest: u64) -> &'static str {
    // The last group: 2 for 2000, but 2100 has two of them.
    while rest != 0 && rest % 1000 == 0 {
        rest /= 1000;
    }
    if rest < 100 || (rest < 1000 && rest % 100 == 0) {
        " e "
    } else {
        " "
    }
}

/// Writes a number without sign in words.
fn magnitude_to_words(n: u64) -> String {
    if n == 0 {
        return "zero".to_string();
    }

    // Handle quadrillions (10^15)
    if n >= 1_000_000_000_000_000 {
        let quadrillions = n / 1_000_000_000_000_000;
        let remainder = n % 1_000_000_000_000_000;

        let quadrillion_text = if quadrillions == 1 {
            "um quatrilhão".to_string()
        } else {
            format!("{} quatrilhões", magnitude_to_words(quadrillions))
        };

        if remainder == 0 {
            return quadrillion_text;
        }

        let connector = connector_before(remainder);
        return format!(
            "{}{}{}",
            quadrillion_text,
            connector,
            magnitude_to_words(remainder)
        );
    }

    // Handle trillions (10^12)
    if n >= 1_000_000_000_000 {
        let trillions = n / 1_000_000_000_000;
        let remainder = n % 1_000_000_000_000;

        let trillion_text = if trillions == 1 {
            "um trilhão".to_string()
        } else {
            format!("{} trilhões", magnitude_to_words(trillions))
        };

        if remainder == 0 {
            return trillion_text;
        }

        let connector = connector_before(remainder);
        return format!(
            "{}{}{}",
            trillion_text,
            connector,
            magnitude_to_words(remainder)
        );
    }

    // Handle billions (10^9)
    if n >= 1_000_000_000 {
        let billions = n / 1_000_000_000;
        let remainder = n % 1_000_000_000;

        let billion_text = if billions == 1 {
            "um bilhão".to_string()
        } else {
            format!("{} bilhões", magnitude_to_words(billions))
        };

        if remainder == 0 {
            return billion_text;
        }

        let connector = connector_before(remainder);
        return format!(
            "{}{}{}",
            billion_text,
            connector,
            magnitude_to_words(remainder)
        );
    }

    // Handle millions (10^6)
    if n >= 1_000_000 {
        let millions = n / 1_000_000;
        let remainder = n % 1_000_000;

        let million_text = if millions == 1 {
            "um milhão".to_string()
        } else {
            format!("{} milhões", magnitude_to_words(millions))
        };

        if remainder == 0 {
            return million_text;
        }

        let connector = connector_before(remainder);
        return format!(
            "{}{}{}",
            million_text,
            connector,
            magnitude_to_words(remainder)
        );
    }

    // Handle thousands (10^3)
    if n >= 1000 {
        let thousands = n / 1000;
        let remainder = n % 1000;

        let thousand_text = if thousands == 1 {
            "mil".to_string()
        } else {
            format!("{} mil", magnitude_to_words(thousands))
        };

        if remainder == 0 {
            return thousand_text;
        }

        // Use "e" for round hundreds (100, 200, 300, etc.) or remainders < 100;
        // no comma between groups (Lei 14.822/2024).
        let connector = if remainder % 100 == 0 || remainder < 100 {
            " e "
        } else {
            " "
        };
        return format!(
            "{}{}{}",
            thousand_text,
            connector,
            magnitude_to_words(remainder)
        );
    }

    // Handle hundreds (100-999)
    if n >= 100 {
        let hundreds_digit = (n / 100) as usize;
        let remainder = n % 100;

        let hundred_text = if n == 100 {
            "cem".to_string()
        } else {
            HUNDREDS[hundreds_digit].to_string()
        };

        if remainder == 0 {
            return hundred_text;
        }

        return format!("{} e {}", hundred_text, magnitude_to_words(remainder));
    }

    // Handle numbers from 20-99
    if n >= 20 {
        let tens_digit = (n / 10) as usize;
        let ones_digit = (n % 10) as usize;

        if ones_digit == 0 {
            return TENS[tens_digit].to_string();
        }

        return format!("{} e {}", TENS[tens_digit], ONES[ones_digit]);
    }

    // Handle teens (11-19)
    if n >= 11 {
        let index = (n - 10) as usize;
        return TENS_TEENS[index].to_string();
    }

    // Handle 1-10
    if n == 10 {
        return "dez".to_string();
    }

    ONES[n as usize].to_string()
}

/// Format a numeric value as Brazilian currency (BRL), without a currency symbol.
///
/// This function takes a numeric value and formats it according to Brazilian
/// currency standards:
/// - No currency symbol is added by default (matching the contract's reference)
/// - Uses comma (,) as decimal separator
/// - Uses period (.) as thousands separator
/// - Always shows 2 decimal places
///
/// See [`format()`] for the symbol and other precisions.
///
/// # Arguments
///
/// * `value` - The numeric value to format (can be positive, negative, or zero).
///
/// # Returns
///
/// A formatted currency string (e.g., "1.234,56") or None if the value cannot be formatted.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::format_currency;
///
/// assert_eq!(format_currency(1234.56), Some("1.234,56".to_string()));
/// assert_eq!(format_currency(0.0), Some("0,00".to_string()));
/// assert_eq!(format_currency(-9876.54), Some("-9.876,54".to_string()));
/// ```
pub fn format_currency(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }

    // Round to 2 decimal places
    let rounded = (value * 100.0).round() / 100.0;

    // Separate integer and decimal parts
    let abs_value = rounded.abs();
    let integer_part = abs_value.floor() as i64;
    let decimal_part = ((abs_value - abs_value.floor()) * 100.0).round() as i64;

    // Check if the value is effectively zero after rounding
    let is_zero = integer_part == 0 && decimal_part == 0;

    // Handle negative sign (but treat -0.00 as 0.00)
    let negative = rounded < 0.0 && !is_zero;

    // Format integer part with thousands separator
    let integer_str = format_with_thousands_separator(integer_part);

    // Format with 2 decimal places
    let formatted = format!("{},{:02}", integer_str, decimal_part);

    // The contract's reference implementation adds no currency symbol by
    // default (an opt-in `options.symbol` would add ""); no negative sign
    // duplication.
    if negative {
        Some(format!("-{}", formatted))
    } else {
        Some(formatted)
    }
}

/// A value to write as currency: a number, or a text such as `"1.234,56"`.
#[derive(Debug, Clone, PartialEq)]
pub enum CurrencyValue {
    Number(f64),
    Text(String),
}

impl From<f64> for CurrencyValue {
    fn from(value: f64) -> Self {
        CurrencyValue::Number(value)
    }
}

impl From<i32> for CurrencyValue {
    fn from(value: i32) -> Self {
        CurrencyValue::Number(value.into())
    }
}

impl From<&str> for CurrencyValue {
    fn from(value: &str) -> Self {
        CurrencyValue::Text(value.to_string())
    }
}

impl From<String> for CurrencyValue {
    fn from(value: String) -> Self {
        CurrencyValue::Text(value)
    }
}

/// Decimal places when the options do not say how many.
const DEFAULT_PRECISION: usize = 2;

/// The most decimal places that the options accept.
const MAX_PRECISION: usize = 20;

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatCurrencyOptions {
    /// Writes `R$` before the value. Default: `false`.
    pub symbol: Option<bool>,
    /// How many decimal places to write, from 0 to 20. Default: 2.
    pub precision: Option<i32>,
}

/// Formats a value as Brazilian currency.
///
/// A text is read as [`parse_with_options`] does, except that a text without
/// separator is in reais, not in cents. Halves round away from zero, and a
/// result of zero has no sign. A number that is not finite gives an empty
/// string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::{format, FormatCurrencyOptions};
///
/// assert_eq!(format(1234.56, None), "1.234,56");
/// assert_eq!(format("R$ 1.234,5", None), "1.234,50");
///
/// let options = FormatCurrencyOptions { symbol: Some(true), precision: Some(3) };
/// assert_eq!(format(-10.0, Some(options)), "-R$ 10,000");
/// ```
pub fn format(value: impl Into<CurrencyValue>, options: Option<FormatCurrencyOptions>) -> String {
    let options = options.unwrap_or_default();
    let precision = clamp_precision(options.precision);
    let value = match value.into() {
        CurrencyValue::Number(value) => value,
        CurrencyValue::Text(text) => parse_decimal(&text, 0, precision.max(DEFAULT_PRECISION)),
    };
    if !value.is_finite() {
        return String::new();
    }

    let (integer, fraction) = round_decimal(value.abs(), precision);
    let is_zero = integer.chars().chain(fraction.chars()).all(|c| c == '0');

    let mut formatted = String::new();
    if value < 0.0 && !is_zero {
        formatted.push('-');
    }
    if options.symbol.unwrap_or(false) {
        formatted.push_str("R$ ");
    }
    for (i, digit) in integer.chars().enumerate() {
        if i > 0 && (integer.len() - i) % 3 == 0 {
            formatted.push('.');
        }
        formatted.push(digit);
    }
    if precision > 0 {
        formatted.push(',');
        formatted.push_str(&fraction);
    }
    formatted
}

/// The precision of the options, within what is accepted.
fn clamp_precision(precision: Option<i32>) -> usize {
    precision.map_or(DEFAULT_PRECISION, |p| {
        p.clamp(0, MAX_PRECISION as i32) as usize
    })
}

/// Rounds the decimal digits that identify a number that is not negative, and
/// returns its integer and fraction parts. It works on the text because, for
/// example, `1.005` is stored as a little less than that.
fn round_decimal(value: f64, precision: usize) -> (String, String) {
    let text = value.to_string();
    let (integer, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut digits: Vec<u8> = integer.bytes().collect();
    digits.extend(
        fraction
            .bytes()
            .chain(std::iter::repeat(b'0'))
            .take(precision),
    );

    if fraction
        .as_bytes()
        .get(precision)
        .is_some_and(|d| *d >= b'5')
    {
        let nines = digits.iter().rev().take_while(|d| **d == b'9').count();
        let first_nine = digits.len() - nines;
        digits[first_nine..].fill(b'0');
        match first_nine.checked_sub(1) {
            Some(i) => digits[i] += 1,
            None => digits.insert(0, b'1'),
        }
    }

    let digits: String = digits.into_iter().map(char::from).collect();
    let (integer, fraction) = digits.split_at(digits.len() - precision);
    (integer.to_string(), fraction.to_string())
}

/// Parses a Brazilian currency (BRL) amount string into a number.
///
/// - The last `.` or `,` followed by 1 to 2 digits is read as the decimal
///   separator; every other `.` or `,` is a thousands separator.
/// - Punctuation after the last digit is ignored.
/// - A value with no separator at all is read as cents (divided by 100).
/// - A leading `-` is preserved; an empty (or blank) string parses as `0.0`.
///
/// # Arguments
///
/// * `value` - The BRL amount string to parse, e.g. `"R$ 1.234,56"`.
///
/// # Returns
///
/// The parsed value as `f64`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::parse;
///
/// assert_eq!(parse("R$ 1.234,56"), 1234.56);
/// assert_eq!(parse("1234"), 12.34);
/// assert_eq!(parse(""), 0.0);
/// ```
pub fn parse(value: &str) -> f64 {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return 0.0;
    }

    let negative = trimmed.starts_with('-');

    // Keep only digits and the two possible separators; everything else
    // (currency symbol, spaces, letters) is noise.
    let cleaned: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();

    if cleaned.is_empty() {
        return 0.0;
    }

    // Punctuation after the last digit ("R$ 10,00.") ends the text, it is not
    // the decimal separator.
    let number = cleaned.trim_end_matches(['.', ',']);
    let last_sep_idx = number.rfind(['.', ',']);

    let (int_part, frac_part): (String, String) = match last_sep_idx {
        Some(idx) => {
            let after = &number[idx + 1..];
            if after.len() <= 2 && after.chars().all(|c| c.is_ascii_digit()) {
                let before = &number[..idx];
                let int_digits: String = before.chars().filter(|c| c.is_ascii_digit()).collect();
                (int_digits, after.to_string())
            } else {
                let digits: String = cleaned.chars().filter(|c| c.is_ascii_digit()).collect();
                (digits, String::new())
            }
        }
        None if number.len() < cleaned.len() => (number.to_string(), String::new()),
        None => {
            // No separator at all: the whole value is read as cents.
            let digits: String = cleaned.chars().filter(|c| c.is_ascii_digit()).collect();
            let cents: i64 = digits.parse().unwrap_or(0);
            let result = cents as f64 / 100.0;
            return if negative { -result } else { result };
        }
    };

    let int_val: f64 = if int_part.is_empty() {
        0.0
    } else {
        int_part.parse().unwrap_or(0.0)
    };
    let frac_val: f64 = if frac_part.is_empty() {
        0.0
    } else {
        let frac_digits = frac_part.len() as i32;
        let numer: f64 = frac_part.parse().unwrap_or(0.0);
        numer / 10f64.powi(frac_digits)
    };

    let result = int_val + frac_val;
    if negative {
        -result
    } else {
        result
    }
}

/// Options of [`parse_with_options`].
#[derive(Debug, Clone, Default)]
pub struct ParseCurrencyOptions {
    /// How many decimal places the value has, from 0 to 20. Default: 2.
    pub precision: Option<i32>,
}

/// Reads a currency text like [`parse`], with options.
///
/// Without separator, the last `precision` digits are the decimal places. With
/// one, up to `precision` digits (never less than 2) after the last separator
/// are the decimal places. A minus sign before the first digit makes the value
/// negative.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::{parse_with_options, ParseCurrencyOptions};
///
/// let precision = |precision| Some(ParseCurrencyOptions { precision: Some(precision) });
/// assert_eq!(parse_with_options("R$ 1.234,567", precision(3)), 1234.567);
/// assert_eq!(parse_with_options("123456", precision(3)), 123.456);
/// assert_eq!(parse_with_options("R$ -0,50", None), -0.5);
/// ```
pub fn parse_with_options(value: &str, options: Option<ParseCurrencyOptions>) -> f64 {
    let precision = clamp_precision(options.and_then(|o| o.precision));
    parse_decimal(value, precision, precision.max(DEFAULT_PRECISION))
}

/// Reads a decimal text, whatever its separators. `minor_units` is how many
/// decimal places a text without separator has, and `max_fraction_digits` how
/// many digits after the last separator still are decimal places.
fn parse_decimal(value: &str, minor_units: usize, max_fraction_digits: usize) -> f64 {
    let is_negative = value
        .chars()
        .take_while(|c| !c.is_ascii_digit())
        .any(|c| c == '-');
    let digits = |text: &str| -> String { text.chars().filter(|c| c.is_ascii_digit()).collect() };

    // What comes after the last digit ("R$ 10,00 (dez reais).") has no decimals.
    let written = value.trim_end_matches(|c: char| !c.is_ascii_digit());

    let number = match written.rfind([',', '.']) {
        None if value.contains([',', '.']) => digits(written).parse().unwrap_or(0.0),
        None => digits(written).parse().unwrap_or(0.0) / 10f64.powi(minor_units as i32),
        Some(separator) => {
            let fraction = digits(&written[separator + 1..]);
            let numeric = if fraction.len() <= max_fraction_digits {
                format!("{}.{}", digits(&written[..separator]), fraction)
            } else {
                digits(written)
            };
            numeric.parse().unwrap_or(0.0)
        }
    };

    if is_negative && number != 0.0 {
        -number
    } else {
        number
    }
}

/// Helper function to format an integer with thousands separator (period).
fn format_with_thousands_separator(mut num: i64) -> String {
    if num == 0 {
        return "0".to_string();
    }

    let mut result = Vec::new();
    let mut count = 0;

    while num > 0 {
        if count == 3 {
            result.push('.');
            count = 0;
        }
        result.push(char::from_digit((num % 10) as u32, 10).unwrap());
        num /= 10;
        count += 1;
    }

    result.reverse();
    result.into_iter().collect()
}

/// The cents in the decimal digits of a positive value, when they fit.
fn written_cents(value: f64) -> Option<i64> {
    let text = value.to_string();
    let (reais, fraction) = text.split_once('.').unwrap_or((&text, ""));
    format!("{}{:0<2.2}", reais, fraction).parse().ok()
}

/// Converts a Real (BRL) value to its written text representation in Brazilian Portuguese.
///
/// Prefer [`convert_to_words`], which also handles values that an `f64` cannot
/// hold to the cent.
///
/// # Arguments
///
/// * `value` - The monetary value in Brazilian Reais to convert
///
/// # Returns
///
/// The value written in full in Brazilian Portuguese.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::convert_real_to_text;
///
/// assert_eq!(convert_real_to_text(1.00), "um real");
/// assert_eq!(convert_real_to_text(2.50), "dois reais e cinquenta centavos");
/// assert_eq!(convert_real_to_text(1000000.00), "um milhão de reais");
/// ```
pub fn convert_real_to_text(value: f64) -> String {
    let is_negative = value < 0.0;
    let abs_value = value.abs();

    // Truncate (do not round) to 2 decimal places. A tiny epsilon corrects
    // for binary floating point representation error (e.g. 0.29 * 100 ==
    // 28.999999999999996) without masking a genuine 3rd-decimal digit, which
    // contributes at least 0.1 to the fractional part here. In large values the
    // error is larger than the epsilon, and the written digits are the right ones.
    let cents = abs_value * 100.0;
    let rounded = (cents + 1e-9).floor() as i64;
    let total_cents = match written_cents(abs_value) {
        Some(written) if written > rounded || cents > MAX_SAFE_INTEGER => written,
        _ => rounded,
    };

    // Nothing left after truncating: zero has no sign.
    if total_cents == 0 && !value.is_nan() {
        return "zero reais".to_string();
    }

    let reais = total_cents / 100;
    let centavos = total_cents % 100;

    let mut result = String::new();

    if is_negative {
        result.push_str("menos ");
    }

    if reais > 0 {
        let reais_text = number_to_words(reais);

        // "de reais"/"de real" is only used when the spoken number ends
        // exactly on a bare "milhão"/"milhões" (or higher multiple of it)
        // with nothing smaller following, e.g. "um milhão de reais" but
        // "um milhão duzentos e trinta reais" (no "de").
        let use_de = reais >= 1_000_000 && reais % 1_000_000 == 0;

        let currency_name = if reais == 1 {
            "real".to_string()
        } else if use_de {
            "de reais".to_string()
        } else {
            "reais".to_string()
        };

        result.push_str(&format!("{} {}", reais_text, currency_name));
    }

    if centavos > 0 {
        if reais > 0 {
            result.push_str(" e ");
        }

        let centavos_text = number_to_words(centavos);
        let centavo_text = if centavos == 1 { "centavo" } else { "centavos" };

        result.push_str(&format!("{} {}", centavos_text, centavo_text));
    }

    result
}

/// The highest value in reais that [`convert_to_words`] writes.
const MAX_REAIS_IN_WORDS: f64 = 999_999_999_999_999.0;

/// The highest whole number up to which an `f64` holds every whole number.
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Writes a value in reais in words.
///
/// Unlike [`convert_real_to_text`], it writes nothing for a value that is not
/// finite or that passes 999 trillion reais, and it ignores the cents that an
/// `f64` cannot hold, above 90 trillion reais. Fractions of a cent are dropped.
///
/// # Examples
///
/// ```
/// use brazilian_utils::currency::convert_to_words;
///
/// assert_eq!(convert_to_words(2.50), "dois reais e cinquenta centavos");
/// assert_eq!(convert_to_words(-1_000_000.0), "menos um milhão de reais");
/// assert_eq!(convert_to_words(0.0), "zero reais");
/// assert_eq!(convert_to_words(f64::NAN), "");
/// ```
pub fn convert_to_words(value: f64) -> String {
    let absolute = value.abs();
    if !value.is_finite() || absolute.trunc() > MAX_REAIS_IN_WORDS {
        return String::new();
    }

    // The digits are cut in the text: 0.29 * 100.0 is a little less than 29.
    let text = absolute.to_string();
    let (reais, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let reais: i64 = reais.parse().unwrap_or(0);
    let centavos: i64 = if absolute * 100.0 <= MAX_SAFE_INTEGER {
        format!("{:0<2.2}", fraction).parse().unwrap_or(0)
    } else {
        0
    };

    let mut parts = Vec::new();
    if reais > 0 {
        let connector = if reais % 1_000_000 == 0 { "de " } else { "" };
        let unit = if reais == 1 { "real" } else { "reais" };
        parts.push(format!("{} {}{}", number_to_words(reais), connector, unit));
    }
    if centavos > 0 {
        let unit = if centavos == 1 { "centavo" } else { "centavos" };
        parts.push(format!("{} {}", number_to_words(centavos), unit));
    }
    if parts.is_empty() {
        return "zero reais".to_string();
    }

    let sign = if value < 0.0 { "menos " } else { "" };
    format!("{}{}", sign, parts.join(" e "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_currency_positive_values() {
        assert_eq!(format_currency(1234.56), Some("1.234,56".to_string()));
        assert_eq!(format_currency(123236.70), Some("123.236,70".to_string()));
        assert_eq!(format_currency(1259.03), Some("1.259,03".to_string()));
    }

    #[test]
    fn test_format_currency_zero() {
        assert_eq!(format_currency(0.0), Some("0,00".to_string()));
    }

    #[test]
    fn test_format_currency_negative_values() {
        assert_eq!(format_currency(-123236.70), Some("-123.236,70".to_string()));
        assert_eq!(format_currency(-9876.54), Some("-9.876,54".to_string()));
    }

    #[test]
    fn test_format_currency_rounding() {
        // Test decimal rounding
        assert_eq!(format_currency(123236.7676), Some("123.236,77".to_string()));
        assert_eq!(format_currency(10.555), Some("10,56".to_string()));
    }

    #[test]
    fn test_format_currency_small_values() {
        assert_eq!(format_currency(0.01), Some("0,01".to_string()));
        assert_eq!(format_currency(0.99), Some("0,99".to_string()));
        assert_eq!(format_currency(5.50), Some("5,50".to_string()));
    }

    #[test]
    fn test_format_currency_large_values() {
        assert_eq!(
            format_currency(1_000_000.00),
            Some("1.000.000,00".to_string())
        );
        assert_eq!(
            format_currency(999_999_999.99),
            Some("999.999.999,99".to_string())
        );
    }

    #[test]
    fn test_format_currency_invalid_values() {
        assert_eq!(format_currency(f64::INFINITY), None);
        assert_eq!(format_currency(f64::NEG_INFINITY), None);
        assert_eq!(format_currency(f64::NAN), None);
    }

    #[test]
    fn test_format_with_thousands_separator() {
        assert_eq!(format_with_thousands_separator(0), "0");
        assert_eq!(format_with_thousands_separator(123), "123");
        assert_eq!(format_with_thousands_separator(1234), "1.234");
        assert_eq!(format_with_thousands_separator(123456), "123.456");
        assert_eq!(format_with_thousands_separator(1234567), "1.234.567");
        assert_eq!(format_with_thousands_separator(999999999), "999.999.999");
    }

    #[test]
    fn test_format_currency_edge_cases() {
        // Very small positive value
        assert_eq!(format_currency(0.001), Some("0,00".to_string()));

        // Very small negative value - rounds to 0 but we treat as positive zero
        assert_eq!(format_currency(-0.001), Some("0,00".to_string()));

        // Values that need rounding
        assert_eq!(format_currency(1.234), Some("1,23".to_string()));
        assert_eq!(format_currency(1.235), Some("1,24".to_string()));
    }

    #[test]
    fn test_number_to_words_basic() {
        assert_eq!(number_to_words(0), "zero");
        assert_eq!(number_to_words(1), "um");
        assert_eq!(number_to_words(5), "cinco");
        assert_eq!(number_to_words(10), "dez");
        assert_eq!(number_to_words(15), "quinze");
        assert_eq!(number_to_words(20), "vinte");
        assert_eq!(number_to_words(25), "vinte e cinco");
        assert_eq!(number_to_words(99), "noventa e nove");
    }

    #[test]
    fn test_number_to_words_hundreds() {
        assert_eq!(number_to_words(100), "cem");
        assert_eq!(number_to_words(101), "cento e um");
        assert_eq!(number_to_words(200), "duzentos");
        assert_eq!(number_to_words(555), "quinhentos e cinquenta e cinco");
        assert_eq!(number_to_words(999), "novecentos e noventa e nove");
    }

    #[test]
    fn test_number_to_words_thousands() {
        assert_eq!(number_to_words(1000), "mil");
        assert_eq!(number_to_words(1001), "mil e um");
        assert_eq!(number_to_words(1111), "mil cento e onze");
        assert_eq!(number_to_words(2000), "dois mil");
        assert_eq!(number_to_words(2500), "dois mil e quinhentos");
        assert_eq!(number_to_words(10000), "dez mil");
        assert_eq!(number_to_words(100000), "cem mil");
    }

    #[test]
    fn test_number_to_words_large_numbers() {
        assert_eq!(number_to_words(1_000_000), "um milhão");
        assert_eq!(number_to_words(2_000_000), "dois milhões");
        assert_eq!(number_to_words(1_000_000_000), "um bilhão");
        assert_eq!(number_to_words(2_000_000_000), "dois bilhões");
        assert_eq!(number_to_words(1_000_000_000_000), "um trilhão");
        assert_eq!(number_to_words(1_000_000_000_000_000), "um quatrilhão");
    }

    #[test]
    fn test_number_to_words_joins_only_the_last_group() {
        for (value, expected) in [
            (1_002_000, "um milhão e dois mil"),
            (1_002_100, "um milhão dois mil e cem"),
            (1_100_100, "um milhão cem mil e cem"),
            (1_123_000, "um milhão cento e vinte e três mil"),
            (1_200_000, "um milhão e duzentos mil"),
            (1_001_000_000, "um bilhão e um milhão"),
            (5_003_200_000, "cinco bilhões três milhões e duzentos mil"),
        ] {
            assert_eq!(number_to_words(value), expected);
        }
    }

    #[test]
    fn test_number_to_words_negative() {
        assert_eq!(number_to_words(-1), "menos um");
        assert_eq!(number_to_words(-42), "menos quarenta e dois");
        assert_eq!(number_to_words(-1000), "menos mil");
    }

    #[test]
    fn test_convert_real_to_text_basic() {
        assert_eq!(convert_real_to_text(0.0), "zero reais");
        assert_eq!(convert_real_to_text(1.0), "um real");
        assert_eq!(convert_real_to_text(2.0), "dois reais");
        assert_eq!(convert_real_to_text(10.0), "dez reais");
        assert_eq!(convert_real_to_text(100.0), "cem reais");
    }

    #[test]
    fn test_convert_real_to_text_with_cents() {
        assert_eq!(convert_real_to_text(0.01), "um centavo");
        assert_eq!(convert_real_to_text(0.50), "cinquenta centavos");
        assert_eq!(convert_real_to_text(1.50), "um real e cinquenta centavos");
        assert_eq!(
            convert_real_to_text(2.50),
            "dois reais e cinquenta centavos"
        );
        assert_eq!(
            convert_real_to_text(10.99),
            "dez reais e noventa e nove centavos"
        );
    }

    #[test]
    fn test_convert_real_to_text_large_values() {
        assert_eq!(convert_real_to_text(1000.0), "mil reais");
        assert_eq!(convert_real_to_text(1000000.0), "um milhão de reais");
        assert_eq!(convert_real_to_text(2000000.0), "dois milhões de reais");
        assert_eq!(convert_real_to_text(1000000000.0), "um bilhão de reais");
        assert_eq!(
            convert_real_to_text(1000000.50),
            "um milhão de reais e cinquenta centavos"
        );
    }

    #[test]
    fn test_convert_real_to_text_negative() {
        assert_eq!(convert_real_to_text(-1.0), "menos um real");
        assert_eq!(
            convert_real_to_text(-2.50),
            "menos dois reais e cinquenta centavos"
        );
        assert_eq!(convert_real_to_text(-100.0), "menos cem reais");
    }

    #[test]
    fn test_convert_real_to_text_complex() {
        assert_eq!(
            convert_real_to_text(1111.11),
            "mil cento e onze reais e onze centavos"
        );
        assert_eq!(convert_real_to_text(123456.78), "cento e vinte e três mil quatrocentos e cinquenta e seis reais e setenta e oito centavos");
    }

    #[test]
    fn test_convert_real_to_text_million_and_more_no_de() {
        // "de reais" only applies when nothing follows the bare million(s);
        // a million-plus-remainder amount does not get it.
        assert_eq!(
            convert_real_to_text(1000230.0),
            "um milhão duzentos e trinta reais"
        );
    }

    #[test]
    fn test_convert_real_to_text_truncates_sub_cent() {
        assert_eq!(
            convert_real_to_text(1.999),
            "um real e noventa e nove centavos"
        );
    }

    #[test]
    fn test_parse_punctuation_at_the_end() {
        for (value, expected) in [
            ("R$ 1.234,56.", 1234.56),
            ("R$ 10,00 (dez reais).", 10.0),
            ("R$ 10,00...", 10.0),
            ("-1.234,56.", -1234.56),
            ("1.234,", 1234.0),
            ("1234.", 1234.0),
            ("12.", 12.0),
            ("1.234.", 1234.0),
            ("1234 reais", 12.34),
            ("R$ .", 0.0),
            (",50", 0.5),
        ] {
            assert_eq!(parse(value), expected, "{value:?}");
            assert_eq!(parse_with_options(value, None), expected, "{value:?}");
        }
        let precision = |precision| {
            Some(ParseCurrencyOptions {
                precision: Some(precision),
            })
        };
        assert_eq!(parse_with_options("1.234,567.", precision(3)), 1234.567);
        assert_eq!(parse_with_options("1234.", precision(3)), 1234.0);
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("R$ 1.234,56"), 1234.56);
        assert_eq!(parse("1234,56"), 1234.56);
        assert_eq!(parse("R$ 0,50"), 0.5);
        assert_eq!(parse("1.000.000,50"), 1000000.5);
        assert_eq!(parse("-1.234,56"), -1234.56);
        assert_eq!(parse("0,00"), 0.0);
        assert_eq!(parse("1234"), 12.34);
        assert_eq!(parse(""), 0.0);
    }

    #[test]
    fn test_format_currency_no_symbol() {
        assert_eq!(format_currency(1000.01), Some("1.000,01".to_string()));
        assert_eq!(format_currency(0.01), Some("0,01".to_string()));
        assert_eq!(format_currency(1.0), Some("1,00".to_string()));
        assert_eq!(
            format_currency(1000000.01),
            Some("1.000.000,01".to_string())
        );
        assert_eq!(format_currency(-10.1), Some("-10,10".to_string()));
    }

    #[test]
    fn test_format_currency_negative_that_rounds_to_zero_has_no_sign() {
        // Regression test for brazilian-utils/javascript#653.
        for value in [-0.0, -0.001, -0.004, -1.5e-7] {
            assert_eq!(format_currency(value), Some("0,00".to_string()), "{value}");
        }
        for value in [-0.006, -0.01] {
            assert_eq!(format_currency(value), Some("-0,01".to_string()), "{value}");
        }
    }

    #[test]
    fn test_convert_real_to_text_keeps_the_cent_of_large_values() {
        for (value, cents) in [
            (10_000_000.29, "vinte e nove centavos"),
            (-10_000_000.29, "vinte e nove centavos"),
        ] {
            let text = convert_real_to_text(value);
            assert!(text.ends_with(cents), "{}", text);
        }
        // Above 90 trillion an f64 has no cents.
        assert_eq!(
            convert_real_to_text(100_000_000_000_001.0),
            "cem trilhões e um reais"
        );
        for cents in (1_000_000_000_i64..100_000_000_000).step_by(98_765_437) {
            let value = cents as f64 / 100.0;
            assert_eq!(convert_real_to_text(value), convert_to_words(value));
        }
    }

    #[test]
    fn test_convert_real_to_text_below_one_cent_is_zero_without_sign() {
        for value in [-0.0, -0.001, -0.006, -0.009, 0.004, 0.006, 0.009999999] {
            assert_eq!(convert_real_to_text(value), "zero reais", "{value}");
        }
        assert_eq!(convert_real_to_text(-0.01), "menos um centavo");
        assert_eq!(convert_real_to_text(f64::NAN), "");
    }

    #[test]
    fn test_format() {
        let options = |symbol, precision| {
            Some(FormatCurrencyOptions {
                symbol: Some(symbol),
                precision: Some(precision),
            })
        };
        assert_eq!(format(0.0, None), "0,00");
        assert_eq!(format(10, None), "10,00");
        assert_eq!(format(1234567.891, None), "1.234.567,89");
        assert_eq!(format(-1234.5, options(true, 2)), "-R$ 1.234,50");
        assert_eq!(format(1.5, options(false, 0)), "2");
        assert_eq!(format(1.5, options(false, -1)), "2");
        assert_eq!(format(1.0, options(false, 99)), "1,00000000000000000000");
        assert_eq!(format(1e21, None), "1.000.000.000.000.000.000.000,00");
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(format(value, None), "");
        }
    }

    #[test]
    fn test_format_rounds_the_written_digits() {
        assert_eq!(format(1.005, None), "1,01");
        assert_eq!(format(0.994999, None), "0,99");
        assert_eq!(format(999.995, None), "1.000,00");
        assert_eq!(format(0.004, None), "0,00");
    }

    #[test]
    fn test_format_zero_has_no_sign() {
        for value in [-0.0, -0.001, -0.004999, -1e-9] {
            assert_eq!(format(value, None), "0,00");
        }
        assert_eq!(format("-0,00", None), "0,00");
        assert_eq!(format(-0.005, None), "-0,01");
    }

    #[test]
    fn test_format_text() {
        assert_eq!(format("1234", None), "1.234,00");
        assert_eq!(format("R$ 1.234,56", None), "1.234,56");
        assert_eq!(format("-1234.5".to_string(), None), "-1.234,50");
        assert_eq!(format("", None), "0,00");
        assert_eq!(format("abc", None), "0,00");
    }

    #[test]
    fn test_parse_with_options() {
        let precision = |precision| {
            Some(ParseCurrencyOptions {
                precision: Some(precision),
            })
        };
        assert_eq!(parse_with_options("R$ 1.234,56", None), 1234.56);
        assert_eq!(parse_with_options("123", None), 1.23);
        assert_eq!(parse_with_options("123", precision(0)), 123.0);
        assert_eq!(parse_with_options("1,234", None), 1234.0);
        assert_eq!(parse_with_options("1,234", precision(3)), 1.234);
        assert_eq!(parse_with_options("- R$ 1,50", None), -1.5);
        assert_eq!(parse_with_options("1,50-", None), 1.5);
        for value in ["", "abc", ",", "-0,00"] {
            let parsed = parse_with_options(value, None);
            assert_eq!(parsed, 0.0);
            assert!(parsed.is_sign_positive(), "{}", value);
        }
    }

    #[test]
    fn test_convert_to_words() {
        for (value, expected) in [
            (0.004, "zero reais"),
            (-0.009, "zero reais"),
            (0.29, "vinte e nove centavos"),
            (1.999, "um real e noventa e nove centavos"),
            (-0.01, "menos um centavo"),
            (1000.5, "mil reais e cinquenta centavos"),
            (2_000_000.0, "dois milhões de reais"),
            (1_000_100.0, "um milhão e cem reais"),
            (100_000_000_000_000.02, "cem trilhões de reais"),
            (1e15, ""),
            (f64::INFINITY, ""),
        ] {
            assert_eq!(convert_to_words(value), expected, "{}", value);
        }
    }

    #[test]
    fn test_number_to_words_of_the_lowest_number() {
        // -9_223_372_036_854_775_808
        let words = number_to_words(i64::MIN);
        assert!(words.starts_with("menos nove mil duzentos e vinte e três quatrilhões"));
        assert!(words.ends_with("setecentos e setenta e cinco mil oitocentos e oito"));
    }
}
