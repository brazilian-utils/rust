//! Inscrição SUFRAMA (registration of a company in the Superintendência da
//! Zona Franca de Manaus) utilities.
use crate::mask;
use rand::Rng;
use regex::Regex;
use std::sync::OnceLock;

const SUFRAMA_LENGTH: usize = 9;

fn apply_grouped_mask(digits: &str, group_sizes: &[usize], separators: &[&str]) -> String {
    let mut result = String::new();
    let mut pos = 0;

    for (i, &size) in group_sizes.iter().enumerate() {
        if pos >= digits.len() {
            break;
        }
        let end = (pos + size).min(digits.len());
        result.push_str(&digits[pos..end]);
        pos = end;

        if pos >= digits.len() {
            break;
        }
        if i < separators.len() {
            result.push_str(separators[i]);
        }
    }

    result
}

/// Computes the modulus 11 check digit of the first 8 digits (weights from 2,
/// from the rightmost digit).
fn compute_check_digit(base: &str) -> u32 {
    let sum: u32 = base
        .chars()
        .rev()
        .zip(2..)
        .map(|(c, weight)| c.to_digit(10).unwrap_or(0) * weight)
        .sum();
    match sum % 11 {
        0 | 1 => 0,
        remainder => 11 - remainder,
    }
}

/// Removes the formatting of an Inscrição SUFRAMA and keeps only its digits,
/// up to 9.
///
/// # Examples
///
/// ```
/// use brazilian_utils::suframa::parse;
///
/// assert_eq!(parse("12.3456.789"), "123456789");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(SUFRAMA_LENGTH)
        .collect()
}

/// Formats an Inscrição SUFRAMA with the mask `NN.NNNN.NNN`, as far as the
/// digits go; only the structure changes (use [`is_valid`] to check it).
///
/// # Examples
///
/// ```
/// use brazilian_utils::suframa::format;
///
/// assert_eq!(format("123456789"), "12.3456.789");
/// assert_eq!(format("205678"), "20.5678");
/// ```
pub fn format(value: &str) -> String {
    apply_grouped_mask(&parse(value), &[2, 4, 3], &[".", "."])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatSuframaOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats an Inscrição SUFRAMA like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::suframa::{format_with_options, FormatSuframaOptions};
///
/// let options = FormatSuframaOptions { pad: Some(true) };
/// assert_eq!(format_with_options("23456789", Some(options)), "02.3456.789");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatSuframaOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "00.0000.000", pad)
}

/// Checks whether an Inscrição SUFRAMA is valid, with or without its mask. The
/// leading zero of the sector code may be missing (8 digits), and the sector
/// `00` does not exist.
///
/// # Examples
///
/// ```
/// use brazilian_utils::suframa::is_valid;
///
/// assert!(is_valid("12.3456.789"));
/// assert!(is_valid("10001018"));
/// assert!(!is_valid("123456780"));
/// ```
pub fn is_valid(value: &str) -> bool {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(r"^[0-9]{1,2}[\s.\-/]*[0-9]{4}[\s.\-/]*[0-9]{2}[\s.\-/]*[0-9]$")
            .expect("Invalid SUFRAMA regex")
    });
    if !format.is_match(value.trim()) {
        return false;
    }

    let digits = format!("{:0>width$}", parse(value), width = SUFRAMA_LENGTH);
    let (base, check_digit) = digits.split_at(SUFRAMA_LENGTH - 1);
    !digits.starts_with("00") && compute_check_digit(base).to_string() == check_digit
}

/// Generates a random valid Inscrição SUFRAMA, without its mask.
///
/// # Examples
///
/// ```
/// use brazilian_utils::suframa::{generate, is_valid};
///
/// assert!(is_valid(&generate()));
/// ```
pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    let base = format!(
        "{:02}{:06}",
        rng.gen_range(1..100),
        rng.gen_range(0..1_000_000)
    );
    let check_digit = compute_check_digit(&base);
    format!("{base}{check_digit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_contract_cases() {
        for _ in 0..200 {
            let value = generate();
            assert_eq!(value.len(), 9, "{value}");
            assert!(!value.starts_with("00"), "{value}");
            assert!(is_valid(&value), "{value}");
        }
    }

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("123456789", true),
            ("12.3456.789", true),
            ("10001018", true),
            ("001234560", false),
            ("", false),
            ("   ", false),
            ("1234567", false),
            ("0001018", false),
            ("1234567899", false),
            ("1234567090", false),
            ("12345678A9", false),
            ("12#3456#789", false),
            ("abcdefghi", false),
            ("123456780", false),
            ("205678105", false),
            ("10001019", false),
            ("100000011", false),
            ("600001301", false),
            ("000000000", false),
            ("000000019", false),
            ("01234560", false),
            ("010001018", true),
            ("101234015", true),
            ("205678106", true),
            ("601234308", true),
            ("20.5678.10-6", true),
            ("20 5678 10 6", true),
            ("1.0001.018", true),
            ("100000010", true),
            ("600001300", true),
            ("100000061", true),
            ("(12)3456789", false),
            ("12,3456,789", false),
            ("12*3456*789", false),
            ("1.23456789", false),
            ("123.456.789", false),
            ("-123456789", false),
            ("123456789.", false),
            ("123456788", false),
            (" 20--5678//10 6 ", true),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_format_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("123456789", "12.3456.789"),
            ("10001018", "10.0010.18"),
            ("", ""),
            ("2", "2"),
            ("205", "20.5"),
            ("205678", "20.5678"),
            ("2056781", "20.5678.1"),
            ("205678106", "20.5678.106"),
            ("20.5678.10-6", "20.5678.106"),
            ("20#Error*&@#5678#Char!106", "20.5678.106"),
            ("205678106999", "20.5678.106"),
        ];
        for (value, expected) in cases {
            assert_eq!(format(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_parse_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("12.3456.789", "123456789"),
            ("20.5678.10-6", "205678106"),
            ("123456789", "123456789"),
            ("10001018", "10001018"),
            ("12#Error*&@#3456#Char!789", "123456789"),
            ("123456789123", "123456789"),
            ("", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(parse(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_malformed_values_are_not_valid() {
        for value in ["", " ", "١٢٣٤٥٦٧٨٩", "é23456789", "12.3456.78"] {
            assert!(!is_valid(value), "{value:?}");
            assert!(format(value).is_ascii(), "{value:?}");
        }
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatSuframaOptions { pad: Some(pad) });
        assert_eq!(format_with_options("23456789", pad(true)), "02.3456.789");
        assert_eq!(
            format_with_options("23456789", pad(false)),
            format("23456789")
        );
        assert_eq!(format_with_options("23456789", None), format("23456789"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }
}
