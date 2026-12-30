use crate::mask;

/// NCM (Nomenclatura Comum do Mercosul) utilities.
///
/// Data source: Siscomex/Receita Federal/MDIC-Gecex NCM table; see
/// `src/data/ncm.json` for provenance. Only level-8 (leaf) codes currently
/// in force are included.
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct NcmFile {
    data: Vec<String>,
}

fn codes() -> &'static HashSet<String> {
    static CODES: OnceLock<HashSet<String>> = OnceLock::new();
    CODES.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/ncm.json");
        let parsed: NcmFile = serde_json::from_str(JSON_DATA).expect("Failed to parse ncm.json");
        parsed.data.into_iter().collect()
    })
}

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

/// Formats an NCM code with the mask `NNNN.NN.NN`; only the structure
/// changes (use [`is_valid`] to check the code).
///
/// # Examples
///
/// ```
/// use brazilian_utils::ncm::format;
///
/// assert_eq!(format("84713012"), "8471.30.12");
/// assert_eq!(format("84713"), "8471.3");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
    apply_grouped_mask(&digits, &[4, 2, 2], &[".", "."])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatNcmOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats an NCM code like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::ncm::{format_with_options, FormatNcmOptions};
///
/// let options = FormatNcmOptions { pad: Some(true) };
/// assert_eq!(format_with_options("1012100", Some(options)), "0101.21.00");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatNcmOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "0000.00.00", pad)
}

/// Removes NCM formatting and keeps only digits, capped to 8 digits.
/// Nothing is left-padded.
///
/// # Examples
///
/// ```
/// use brazilian_utils::ncm::parse;
///
/// assert_eq!(parse("8471.30.12"), "84713012");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(8)
        .collect()
}

/// Checks whether an NCM code exists in the current table published by
/// Siscomex.
///
/// # Examples
///
/// ```
/// use brazilian_utils::ncm::is_valid;
///
/// assert!(is_valid("22030000"));
/// assert!(is_valid("2203.00.00"));
/// assert!(!is_valid("12345678"));
/// ```
pub fn is_valid(value: &str) -> bool {
    match mask::lookup_code(value, &[4, 2, 2]) {
        Some(code) => codes().contains(&code),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format() {
        assert_eq!(format("84713012"), "8471.30.12");
        assert_eq!(format("8471.30.12"), "8471.30.12");
        assert_eq!(format("84713"), "8471.3");
        assert_eq!(format(""), "");
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid("22030000"));
        assert!(is_valid("2203.00.00"));
        assert!(is_valid("01012100"));
        assert!(!is_valid("12345678"));
        assert!(!is_valid("2203000"));
        assert!(!is_valid("abcdefgh"));
        assert!(!is_valid(""));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("8471.30.12"), "84713012");
        assert_eq!(parse("84713012"), "84713012");
        assert_eq!(parse("84?ABC71.30.12abc"), "84713012");
        assert_eq!(parse(""), "");
        assert_eq!(parse("84713012999"), "84713012");
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatNcmOptions { pad: Some(pad) });
        assert_eq!(format_with_options("1012100", pad(true)), "0101.21.00");
        assert_eq!(
            format_with_options("1012100", pad(false)),
            format("1012100")
        );
        assert_eq!(format_with_options("1012100", None), format("1012100"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }

    #[test]
    fn test_is_valid_with_separators() {
        assert!(is_valid(" 2203..00.00 "));
        assert!(!is_valid("2-203..00.00"));
        assert!(!is_valid("2203..00.00-"));
    }
}
