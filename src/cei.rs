//! CEI (Cadastro Específico do INSS) utilities.
//!
//! The CEI identifies a construction work or other specific activity with
//! the INSS. It has been superseded by the CNO for construction works, but
//! kept the same 12-digit numbering and check-digit algorithm (see the
//! [`crate::cno`] module).

use crate::mask;

/// Applies a grouped mask to a digit string, as far as the digits go.
///
/// `group_sizes.len()` must be `separators.len() + 1`.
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

/// Calculates the CEI/CNO check digit for an 11-digit base.
///
/// Weights the base by 7, 4, 1, 8, 5, 2, 1, 6, 3, 7, 4; adds the tens of the
/// sum to its units; takes the complement to 10 of the resulting units
/// digit (10 maps to 0).
pub(crate) fn checksum(base: &str) -> u32 {
    const WEIGHTS: [u32; 11] = [7, 4, 1, 8, 5, 2, 1, 6, 3, 7, 4];
    let sum: u32 = base
        .chars()
        .zip(WEIGHTS.iter())
        .map(|(c, w)| c.to_digit(10).unwrap_or(0) * w)
        .sum();

    let tens = (sum / 10) % 10;
    let units = sum % 10;
    let s2 = tens + units;

    (10 - (s2 % 10)) % 10
}

/// Formats a CEI number with the mask `00.000.00000/00`.
///
/// The mask is applied as far as the digits go.
///
/// # Arguments
///
/// * `value` - The CEI value (digits, optionally already masked).
///
/// # Returns
///
/// The masked string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cei::format;
///
/// assert_eq!(format("277297118187"), "27.729.71181/87");
/// assert_eq!(format("27729"), "27.729");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    apply_grouped_mask(&digits, &[2, 3, 5, 2], &[".", ".", "/"])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatCeiOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a CEI number like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cei::{format_with_options, FormatCeiOptions};
///
/// let options = FormatCeiOptions { pad: Some(true) };
/// assert_eq!(format_with_options("297118187", Some(options)), "00.029.71181/87");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatCeiOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "00.000.00000/00", pad)
}

/// Validates a CEI number: 12 digits, 11 base digits and one check digit.
///
/// A value whose digits are all the same is rejected.
///
/// # Arguments
///
/// * `value` - The CEI value to validate, bare or masked. White space, `.`, `-`
///   and `/` are accepted between the printed groups.
///
/// # Returns
///
/// `true` if `value` is a valid CEI, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cei::is_valid;
///
/// assert!(is_valid("11.583.00249/85"));
/// assert!(is_valid("115830024985"));
/// assert!(!is_valid("115.830.02498/5"));
/// assert!(!is_valid("115830024984"));
/// ```
pub fn is_valid(value: &str) -> bool {
    let digits = match mask::digit_groups(value, &[2, 3, 5, 2]) {
        Some(digits) => digits,
        None => return false,
    };
    if mask::is_repeated(&digits) {
        return false;
    }

    digits[11..].parse() == Ok(checksum(&digits[..11]))
}

/// Removes CEI formatting and keeps only digits, capped to 12 digits.
///
/// # Arguments
///
/// * `value` - A CEI string that may contain formatting symbols.
///
/// # Returns
///
/// A string with only the digits of `value`, capped to 12 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cei::parse;
///
/// assert_eq!(parse("27.729.71181/87"), "277297118187");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(12)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format() {
        assert_eq!(format("277297118187"), "27.729.71181/87");
        assert_eq!(format("11.583.00249/85"), "11.583.00249/85");
        assert_eq!(format("27729"), "27.729");
        assert_eq!(format(""), "");
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid("11.583.00249/85"));
        assert!(is_valid("115830024985"));
        assert!(is_valid("277297118187"));
        assert!(!is_valid("115830024984"));
        assert!(!is_valid("000000000000"));
        assert!(!is_valid("1234567890"));
        assert!(!is_valid("aa.583.00249/85"));
        assert!(!is_valid(""));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("27.729.71181/87"), "277297118187");
        assert_eq!(parse("277297118187"), "277297118187");
        assert_eq!(parse("27.?ABC729.71181/87abc"), "277297118187");
        assert_eq!(parse(""), "");
        assert_eq!(parse("277297118187999"), "277297118187");
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatCeiOptions { pad: Some(pad) });
        assert_eq!(
            format_with_options("297118187", pad(true)),
            "00.029.71181/87"
        );
        assert_eq!(
            format_with_options("297118187", pad(false)),
            format("297118187")
        );
        assert_eq!(format_with_options("297118187", None), format("297118187"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }

    #[test]
    fn test_is_valid_checks_the_groups() {
        assert!(is_valid(" 11 583 00249-85 "));
        assert!(!is_valid("115.830.02498/5"));
        assert!(!is_valid("111111111111"));
    }
}
