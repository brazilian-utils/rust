use crate::mask;

/// PIS (Programa de Integração Social) utilities for Brazilian social integration numbers.
use rand::Rng;

/// Weights used for PIS checksum calculation.
const WEIGHTS: [u32; 10] = [3, 2, 9, 8, 7, 6, 5, 4, 3, 2];

/// Remove formatting symbols from a PIS.
///
/// This function takes a PIS string with formatting symbols and returns
/// a cleaned version with no symbols.
///
/// # Arguments
///
/// * `pis` - A PIS string that may contain formatting symbols.
///
/// # Returns
///
/// A cleaned PIS string with no formatting symbols.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pis::remove_symbols;
///
/// assert_eq!(remove_symbols("123.456.789-00"), "12345678900");
/// assert_eq!(remove_symbols("987.654.321-03"), "98765432103");
/// assert_eq!(remove_symbols("12345678900"), "12345678900");
/// ```
#[deprecated(note = "use `parse`")]
pub fn remove_symbols(pis: &str) -> String {
    pis.replace(".", "").replace("-", "")
}

/// Calculate the checksum digit of the given base PIS string.
///
/// # Arguments
///
/// * `base_pis` - The first 10 digits of a PIS number as a string.
///
/// # Returns
///
/// The checksum digit (0-9).
pub fn checksum(base_pis: &str) -> u32 {
    let pis_digits: Vec<u32> = base_pis.chars().filter_map(|c| c.to_digit(10)).collect();

    let pis_sum: u32 = pis_digits
        .iter()
        .zip(WEIGHTS.iter())
        .map(|(digit, weight)| digit * weight)
        .sum();

    let check_digit = 11 - (pis_sum % 11);

    if check_digit == 10 || check_digit == 11 {
        0
    } else {
        check_digit
    }
}

/// Returns whether or not the verifying checksum digit of the given PIS
/// matches its base number.
///
/// # Arguments
///
/// * `pis` - PIS number, with or without the mask. White space, `.`, `-`, `/`,
///   `,`, `*` and parentheses are ignored; any other character makes it invalid.
///
/// # Returns
///
/// `true` if PIS is valid, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pis::is_valid;
///
/// assert!(is_valid("12345678900"));
/// assert!(is_valid("987.65432.10-3"));
/// assert!(!is_valid("12345678901"));
/// assert!(!is_valid("123"));
/// ```
pub fn is_valid(pis: &str) -> bool {
    let is_allowed = |c: char| {
        c.is_ascii_digit()
            || mask::is_space(c)
            || matches!(c, '(' | ')' | '.' | ',' | '*' | '/' | '-')
    };
    if !pis.chars().all(is_allowed) {
        return false;
    }

    let digits = mask::only_digits(pis);

    // A PIS made of one repeated digit is never valid, even when the check
    // digit happens to match (same rule as CPF/CNPJ).
    if digits.len() != 11 || mask::is_repeated(&digits) {
        return false;
    }

    digits[10..].parse() == Ok(checksum(&digits[..10]))
}

/// Format a valid PIS string with standard visual aid symbols.
///
/// This function takes a valid numbers-only PIS string as input
/// and adds standard formatting visual aid symbols for display.
///
/// See [`format()`] to format without validating, or with options.
///
/// # Arguments
///
/// * `pis` - A valid numbers-only PIS string.
///
/// # Returns
///
/// A formatted PIS string with standard visual aid symbols,
/// or `None` if the input is invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pis::format_pis;
///
/// assert_eq!(format_pis("12345678900"), Some("123.45678.90-0".to_string()));
/// assert_eq!(format_pis("98765432103"), Some("987.65432.10-3".to_string()));
/// assert_eq!(format_pis("123"), None);
/// ```
#[deprecated(note = "use `format`")]
pub fn format_pis(pis: &str) -> Option<String> {
    if pis.len() != 11 || !is_valid(pis) {
        return None;
    }

    Some(format!(
        "{}.{}.{}-{}",
        &pis[0..3],
        &pis[3..8],
        &pis[8..10],
        &pis[10..11]
    ))
}

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatPisOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
    /// Hides the first three digits and the check digit. Default: `false`.
    pub obfuscate: Option<bool>,
}

/// Formats a PIS with the mask `000.00000.00-0`, as far as the digits go.
///
/// Only the structure changes: unlike [`format_pis`], it does not validate the
/// value (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::pis::{format, FormatPisOptions};
///
/// assert_eq!(format("12345678900", None), "123.45678.90-0");
/// assert_eq!(format("5678900", None), "567.8900");
/// assert_eq!(format("", None), "");
///
/// let options = FormatPisOptions { pad: Some(true), ..Default::default() };
/// assert_eq!(format("5678900", Some(options)), "000.05678.90-0");
///
/// let options = FormatPisOptions { obfuscate: Some(true), ..Default::default() };
/// assert_eq!(format("12345678900", Some(options)), "***.45678.90-*");
/// ```
pub fn format(value: &str, options: Option<FormatPisOptions>) -> String {
    let options = options.unwrap_or_default();
    let pattern = if options.obfuscate.unwrap_or(false) {
        "***.00000.00-*"
    } else {
        "000.00000.00-0"
    };
    mask::apply(
        &mask::only_digits(value),
        pattern,
        options.pad.unwrap_or(false),
    )
}

/// Generate a random valid Brazilian PIS number.
///
/// This function generates a random PIS number with the following characteristics:
/// - It has 11 digits
/// - It passes the weight calculation check
///
/// # Returns
///
/// A randomly generated valid PIS number as a string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pis::generate;
///
/// let pis = generate();
/// assert_eq!(pis.len(), 11);
/// assert!(pis.chars().all(|c| c.is_ascii_digit()));
/// ```
pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    loop {
        let base = format!("{:010}", rng.gen_range(0..10000000000u64));
        if !mask::is_repeated(&base) {
            return format!("{}{}", base, checksum(&base));
        }
    }
}

/// Removes PIS formatting and keeps only digits, capped to 11 digits.
///
/// # Arguments
///
/// * `value` - A PIS string that may contain formatting symbols or other characters.
///
/// # Returns
///
/// A string with only the digits of `value`, capped to 11 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pis::parse;
///
/// assert_eq!(parse("123.45678.90-1"), "12345678901");
/// assert_eq!(parse("12345678901123"), "12345678901");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(11)
        .collect()
}

#[cfg(test)]
#[allow(deprecated)] // the old names still work
mod tests {
    use super::*;

    #[test]
    fn test_remove_symbols() {
        assert_eq!(remove_symbols("123.456.789-09"), "12345678909");
        assert_eq!(remove_symbols("987.654.321-00"), "98765432100");
        assert_eq!(remove_symbols("12345678909"), "12345678909");
        assert_eq!(remove_symbols("170.24354.75-7"), "17024354757");
    }

    #[test]
    fn test_checksum() {
        assert_eq!(checksum("1234567890"), 0);
        assert_eq!(checksum("9876543210"), 3);
        assert_eq!(checksum("1702435475"), 3);
        assert_eq!(checksum("8217853746"), 7);
        assert_eq!(checksum("5555020775"), 6);
    }

    #[test]
    fn test_is_valid() {
        // Valid PIS numbers (generated and verified)
        assert!(is_valid("12345678900"));
        assert!(is_valid("98765432103"));
        assert!(is_valid("17024354753"));
        assert!(is_valid("82178537467"));
        assert!(is_valid("55550207756"));

        // Invalid PIS numbers
        assert!(!is_valid("12345678901")); // Wrong check digit
        assert!(!is_valid("123")); // Too short
        assert!(!is_valid("123456789012")); // Too long
        assert!(!is_valid("1234567890a")); // Contains letter
        assert!(!is_valid("")); // Empty
    }

    #[test]
    fn test_format_pis() {
        assert_eq!(
            format_pis("12345678900"),
            Some("123.45678.90-0".to_string())
        );
        assert_eq!(
            format_pis("98765432103"),
            Some("987.65432.10-3".to_string())
        );
        assert_eq!(
            format_pis("17024354753"),
            Some("170.24354.75-3".to_string())
        );

        // Invalid inputs
        assert_eq!(format_pis("123"), None);
        assert_eq!(format_pis("12345678901"), None); // Wrong check digit
    }

    #[test]
    fn test_generate() {
        // Generate 10 PIS numbers and validate them
        for _ in 0..10 {
            let pis = generate();
            assert_eq!(pis.len(), 11);
            assert!(pis.chars().all(|c| c.is_ascii_digit()));
            assert!(is_valid(&pis));
        }
    }

    #[test]
    fn test_generate_uniqueness() {
        let pis1 = generate();
        let pis2 = generate();
        let pis3 = generate();

        // Very unlikely to generate the same PIS twice
        assert!(pis1 != pis2 || pis2 != pis3);
    }

    #[test]
    fn test_format_and_remove_symbols_roundtrip() {
        let pis = "12345678900";
        let formatted = format_pis(pis).unwrap();
        let cleaned = remove_symbols(&formatted);
        assert_eq!(cleaned, pis);
    }

    #[test]
    fn test_generated_pis_can_be_formatted() {
        let pis = generate();
        let formatted = format_pis(&pis);
        assert!(formatted.is_some());

        let cleaned = remove_symbols(&formatted.unwrap());
        assert_eq!(cleaned, pis);
    }

    #[test]
    fn test_is_valid_rejects_repeated_digits() {
        assert!(!is_valid("00000000000"));
        assert!(!is_valid("99999999999"));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("123.45678.90-1"), "12345678901");
        assert_eq!(parse("12345678901"), "12345678901");
        assert_eq!(parse("123#Error*&@#45678#Char!90-1"), "12345678901");
        assert_eq!(parse(""), "");
        assert_eq!(parse("12345678901123"), "12345678901");
    }

    #[test]
    fn test_format() {
        assert_eq!(format("12345678900", None), "123.45678.90-0");
        assert_eq!(format("123.45678.90-0", None), "123.45678.90-0");
        assert_eq!(format("1234567890099", None), "123.45678.90-0");
        assert_eq!(format("5678900", None), "567.8900");
        assert_eq!(format("", None), "");
        assert_eq!(format("abc", None), "");

        let pad = || {
            Some(FormatPisOptions {
                pad: Some(true),
                ..Default::default()
            })
        };
        assert_eq!(format("5678900", pad()), "000.05678.90-0");
        assert_eq!(format("", pad()), "");

        let hidden = Some(FormatPisOptions {
            obfuscate: Some(true),
            ..Default::default()
        });
        assert_eq!(format("12345678900", hidden), "***.45678.90-*");
    }

    #[test]
    fn test_is_valid_with_mask() {
        assert!(is_valid("987.65432.10-3"));
        assert!(is_valid("(987) 65432,10*3"));
        assert!(!is_valid("987_65432103"));
        assert!(!is_valid("98765432103a"));
        assert_eq!(format_pis("987.65432.10-3"), None);
    }
}
