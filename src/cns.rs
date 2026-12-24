//! CNS (Cartão Nacional de Saúde) utilities.
//!
//! The CNS is the unique identifier of a SUS (Sistema Único de Saúde) user,
//! health professional or health facility.

use crate::mask;

/// Applies a grouped mask to a digit string, as far as the digits go.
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

/// Formats a CNS number into groups of 3-4-4-4 digits separated by spaces.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cns::format;
///
/// assert_eq!(format("123456789010001"), "123 4567 8901 0001");
/// assert_eq!(format("1234"), "123 4");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    apply_grouped_mask(&digits, &[3, 4, 4, 4], &[" ", " ", " "])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatCnsOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a CNS number like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cns::{format_with_options, FormatCnsOptions};
///
/// let options = FormatCnsOptions { pad: Some(true) };
/// assert_eq!(format_with_options("89010001", Some(options)), "000 0000 8901 0001");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatCnsOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "000 0000 0000 0000", pad)
}

/// Validates a CNS number: 15 digits, starting with 1, 2, 7, 8 or 9 (a
/// number starting with 5 is rejected, following ANVISA), with a weighted
/// modulus-11 check (weights 15 down to 1 over all 15 digits, remainder
/// must be 0).
///
/// A number starting with 1 or 2 must also carry the suffix `000` or `001`
/// before the check digit.
///
/// Accepts the bare digits or the printed 3-4-4-4 groups split by
/// whitespace, `.`, `-` or `/`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cns::is_valid;
///
/// assert!(is_valid("123456789010000"));
/// assert!(is_valid("123 4567 8901 0000"));
/// assert!(is_valid("898000000043208"));
/// assert!(!is_valid("123456789010001"));
/// ```
pub fn is_valid(value: &str) -> bool {
    let digits = match mask::digit_groups(value, &[3, 4, 4, 4]) {
        Some(digits) => digits,
        None => return false,
    };

    match digits.as_bytes()[0] {
        b'1' | b'2' => is_valid_definitive(&digits),
        b'7'..=b'9' => weighted_sum(&digits) % 11 == 0,
        _ => false,
    }
}

/// Weights 15, 14, 13... from left to right.
fn weighted_sum(digits: &str) -> u32 {
    digits
        .bytes()
        .zip((1..=15).rev())
        .map(|(digit, weight)| u32::from(digit - b'0') * weight)
        .sum()
}

/// A definitive number is a PIS, the suffix `000` (or `001`, when the check
/// digit would be 10) and the check digit.
fn is_valid_definitive(digits: &str) -> bool {
    let (base, ending) = digits.split_at(11);
    let sum = weighted_sum(base);

    let expected = match 11 - sum % 11 {
        10 => format!("001{}", 11 - (sum + 2) % 11),
        11 => "0000".to_string(),
        digit => format!("000{}", digit),
    };
    ending == expected
}

/// Removes CNS formatting and keeps only digits, capped to 15 digits.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cns::parse;
///
/// assert_eq!(parse("123 4567 8901 0000"), "123456789010000");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(15)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format() {
        assert_eq!(format("123456789010001"), "123 4567 8901 0001");
        assert_eq!(format("898 0000 0004 3208"), "898 0000 0004 3208");
        assert_eq!(format("1234"), "123 4");
        assert_eq!(format(""), "");
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid("123456789010000"));
        assert!(is_valid("123 4567 8901 0000"));
        assert!(is_valid("898000000043208"));
        assert!(is_valid("700000000000005"));
        assert!(!is_valid("123456789010001"));
        assert!(!is_valid("312345678901234"));
        assert!(!is_valid("12345678901"));
        assert!(!is_valid(""));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("123 4567 8901 0000"), "123456789010000");
        assert_eq!(parse("123456789010000"), "123456789010000");
        assert_eq!(parse("123.?ABC4567 8901-0000abc"), "123456789010000");
        assert_eq!(parse(""), "");
        assert_eq!(parse("123456789010000999"), "123456789010000");
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatCnsOptions { pad: Some(pad) });
        assert_eq!(
            format_with_options("89010001", pad(true)),
            "000 0000 8901 0001"
        );
        assert_eq!(
            format_with_options("89010001", pad(false)),
            format("89010001")
        );
        assert_eq!(format_with_options("89010001", None), format("89010001"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }

    #[test]
    fn test_is_valid_definitive_suffix() {
        // Both sums are multiples of 11, but only the first one carries `000`
        assert!(is_valid("123456789010000"));
        assert_eq!(weighted_sum("123456789010019") % 11, 0);
        assert!(!is_valid("1234 5678 9010 000"));
    }
}
