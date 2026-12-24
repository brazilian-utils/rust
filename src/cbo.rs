use crate::mask;

/// CBO (Classificação Brasileira de Ocupações) utilities.
///
/// Data source: MTE's official CBO 2002 occupation list; see
/// `src/data/cbo.json` for provenance.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct CboEntry {
    code: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct CboFile {
    data: Vec<CboEntry>,
}

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/cbo.json");
        let parsed: CboFile = serde_json::from_str(JSON_DATA).expect("Failed to parse cbo.json");
        parsed
            .data
            .into_iter()
            .map(|e| (e.code, e.description))
            .collect()
    })
}

/// Removes CBO formatting and keeps only digits, capped to 6 digits.
/// Nothing is left-padded.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cbo::parse;
///
/// assert_eq!(parse("2124-05"), "212405");
/// assert_eq!(parse("212405999"), "212405");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(6)
        .collect()
}

/// Checks whether a CBO code exists in the official CBO 2002 occupation
/// table.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cbo::is_valid;
///
/// assert!(is_valid("212405"));
/// assert!(is_valid("2124-05"));
/// assert!(!is_valid("000000"));
/// ```
pub fn is_valid(value: &str) -> bool {
    match mask::lookup_code(value, &[4, 2]) {
        Some(code) => table().contains_key(&code),
        None => false,
    }
}

/// A CBO code and its official title, as returned by [`get`].
#[derive(Debug, Clone, PartialEq)]
pub struct Cbo {
    pub code: String,
    pub description: String,
}

/// Looks a CBO code up in the official CBO 2002 occupation table.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cbo::get;
///
/// let cbo = get("212405").unwrap();
/// assert_eq!(cbo.description, "Analista de desenvolvimento de sistemas");
/// assert_eq!(get("223150"), None);
/// ```
pub fn get(value: &str) -> Option<Cbo> {
    let code = mask::lookup_code(value, &[4, 2])?;
    table().get(&code).map(|description| Cbo {
        code,
        description: description.clone(),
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

/// Formats a CBO code with the mask `NNNN-NN`, as far as the digits go; only
/// the structure changes (use [`is_valid`] to check the code).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cbo::format;
///
/// assert_eq!(format("212405"), "2124-05");
/// assert_eq!(format("2124"), "2124");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    apply_grouped_mask(&parse(value), &[4, 2], &["-"])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatCboOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a CBO code like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cbo::{format_with_options, FormatCboOptions};
///
/// let options = FormatCboOptions { pad: Some(true) };
/// assert_eq!(format_with_options("2405", Some(options)), "0024-05");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatCboOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "0000-00", pad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid() {
        assert!(is_valid("212405"));
        assert!(is_valid("2124-05"));
        assert!(is_valid("010205"));
        assert!(!is_valid("223150"));
        assert!(!is_valid("000000"));
        assert!(!is_valid("21240"));
        assert!(!is_valid("abcdef"));
        assert!(!is_valid(""));
    }

    #[test]
    fn test_get() {
        let cbo = get("212405").unwrap();
        assert_eq!(cbo.code, "212405");
        assert_eq!(cbo.description, "Analista de desenvolvimento de sistemas");

        let masked = get("2124-05").unwrap();
        assert_eq!(masked.code, "212405");

        let leading_zero = get("0102-05").unwrap();
        assert_eq!(leading_zero.code, "010205");
        assert_eq!(leading_zero.description, "Oficial da aeronáutica");

        assert_eq!(get("223150"), None);
        assert_eq!(get("000000"), None);
        assert_eq!(get(""), None);
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("2124-05"), "212405");
        assert_eq!(parse("212405"), "212405");
        assert_eq!(parse("21?ABC24-05abc"), "212405");
        assert_eq!(parse(""), "");
        assert_eq!(parse("212405999"), "212405");
    }

    #[test]
    fn test_format_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("212405", "2124-05"),
            ("2124-05", "2124-05"),
            ("999999", "9999-99"),
            ("", ""),
            ("2", "2"),
            ("2124", "2124"),
            ("21240", "2124-0"),
            ("21", "21"),
            ("10205", "1020-5"),
            ("2124059999", "2124-05"),
            ("abc212405", "2124-05"),
            ("21.24/05", "2124-05"),
        ];
        for (value, expected) in cases {
            assert_eq!(format(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatCboOptions { pad: Some(pad) });
        assert_eq!(format_with_options("2405", pad(true)), "0024-05");
        assert_eq!(format_with_options("2405", pad(false)), format("2405"));
        assert_eq!(format_with_options("2405", None), format("2405"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }

    #[test]
    fn test_current_release() {
        assert_eq!(table().len(), 2725);
        assert_eq!(
            get("142135").unwrap().description,
            "Oficial de proteção de dados pessoais (dpo)"
        );
        assert_eq!(get("322705").unwrap().description, "Técnico em acupuntura");
        assert!(!is_valid("322105"));
    }

    #[test]
    fn test_is_valid_with_separators() {
        assert!(is_valid(" 2124--05 "));
        assert!(!is_valid("2-124--05"));
        assert!(!is_valid("2124--05-"));
    }
}
