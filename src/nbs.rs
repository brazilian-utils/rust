//! NBS (Nomenclatura Brasileira de Serviços, Intangíveis e outras Operações
//! que produzam variações no patrimônio) utilities.
//!
//! Data source: MDIC, NBS 2.0; see `src/data/nbs.json` for provenance. Only
//! complete codes are included (chapter, position and subposition headings are
//! not in the table).
use crate::mask;
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const NBS_LENGTH: usize = 9;

#[derive(Debug, Deserialize)]
struct NbsEntry {
    code: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct NbsFile {
    data: Vec<NbsEntry>,
}

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/nbs.json");
        let parsed: NbsFile = serde_json::from_str(JSON_DATA).expect("Failed to parse nbs.json");
        parsed
            .data
            .into_iter()
            .map(|e| (e.code, e.description))
            .collect()
    })
}

/// Normalizes an NBS code into its bare 9 digits. Accepts `N.NNNN.NN.NN` with
/// any run of separators between the groups, or none. Nothing is padded, since
/// every NBS code starts with 1.
fn normalize(value: &str) -> Option<String> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(r"^[0-9][\s.\-/]*[0-9]{4}[\s.\-/]*[0-9]{2}[\s.\-/]*[0-9]{2}$")
            .expect("Invalid NBS regex")
    });

    let trimmed = value.trim();
    format.is_match(trimmed).then(|| parse(trimmed))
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

/// Formats an NBS code with the mask `N.NNNN.NN.NN`, as far as the digits go;
/// only the structure changes (use [`is_valid`] to check the code).
///
/// # Examples
///
/// ```
/// use brazilian_utils::nbs::format;
///
/// assert_eq!(format("101011100"), "1.0101.11.00");
/// assert_eq!(format("10101"), "1.0101");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    apply_grouped_mask(&parse(value), &[1, 4, 2, 2], &[".", ".", "."])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatNbsOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats an NBS code like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nbs::{format_with_options, FormatNbsOptions};
///
/// let options = FormatNbsOptions { pad: Some(true) };
/// assert_eq!(format_with_options("1011100", Some(options)), "0.0101.11.00");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatNbsOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "0.0000.00.00", pad)
}

/// Removes NBS formatting and keeps only digits, capped to 9 digits. Nothing
/// is left-padded.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nbs::parse;
///
/// assert_eq!(parse("1.0101.11.00"), "101011100");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(NBS_LENGTH)
        .collect()
}

/// Checks whether an NBS code exists in the NBS 2.0 table.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nbs::is_valid;
///
/// assert!(is_valid("101011100"));
/// assert!(is_valid("1.0101.11.00"));
/// assert!(!is_valid("1.0101")); // position heading
/// assert!(!is_valid(""));
/// ```
pub fn is_valid(value: &str) -> bool {
    match normalize(value) {
        Some(code) => table().contains_key(&code),
        None => false,
    }
}

/// An NBS code and its official description, as returned by [`get`].
#[derive(Debug, Clone, PartialEq)]
pub struct Nbs {
    pub code: String,
    pub description: String,
}

/// Looks an NBS code up in the NBS 2.0 table.
///
/// Returns `None` exactly when [`is_valid`] is `false`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nbs::get;
///
/// let nbs = get("1.0101.11.00").unwrap();
/// assert_eq!(nbs.code, "101011100");
/// assert!(nbs.description.starts_with("Serviços de construção"));
/// assert_eq!(get("999999999"), None);
/// ```
pub fn get(value: &str) -> Option<Nbs> {
    let code = normalize(value)?;
    table().get(&code).map(|description| Nbs {
        code,
        description: description.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("101011100", "1.0101.11.00"),
            ("126050000", "1.2605.00.00"),
            ("1.0101.11.00", "1.0101.11.00"),
            ("999999999", "9.9999.99.99"),
            ("1", "1"),
            ("10", "1.0"),
            ("10101", "1.0101"),
            ("101011", "1.0101.1"),
            ("1010111", "1.0101.11"),
            ("10101110", "1.0101.11.0"),
            ("abc101011100", "1.0101.11.00"),
            ("1010111009", "1.0101.11.00"),
            ("", ""),
            ("abc", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(format(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_parse_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("1.0101.11.00", "101011100"),
            ("1?ABC.0101-11/00abc", "101011100"),
            ("1.0101.11.00999", "101011100"),
            ("126050000", "126050000"),
            ("1.01", "101"),
            ("1", "1"),
            ("", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(parse(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("1.0101", false),
            ("101011100", true),
            ("1.0101.11.00", true),
            ("1.2606.00.00", true),
            ("1.01", false),
            ("1.0101.1", false),
            ("1.9999.99.99", false),
            ("1.0101.11.01", false),
            ("1.0101abc11.00", false),
            ("1..0101.11.00", true),
            ("", false),
            ("constructor", false),
            ("  1.0101.11.00\n", true),
            ("1.0402.29.00", true),
            ("1.0403.29.00", true),
            ("1.0904.40.00", true),
            ("9.9999.99.99", false),
            ("1.0101 - 11/.00", true),
            ("10..101.11.00", false),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("1.0101.11.00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("101011100", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("126050000", Some(Nbs { code: "126050000".to_string(), description: "Serviços domésticos".to_string() })),
            ("  1.0101.11.00\n", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("1 0101 11 00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("1-0101-11-00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("1/0101/11/00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("1.010111.00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("1.0904.40.00", Some(Nbs { code: "109044000".to_string(), description: "Serviços de retrocessão".to_string() })),
            ("1.0402.29.00", Some(Nbs { code: "104022900".to_string(), description: "Serviços de transporte aquaviário nacional, exceto local, de passageiros não classificados em subposições anteriores".to_string() })),
            ("1.0402.11.10", Some(Nbs { code: "104021110".to_string(), description: "Serviços de transporte rodoviário nacional, exceto local, prestados exclusivamente por meio de ônibus".to_string() })),
            ("1.0402.11.11", None),
            ("1.1706.24.00", Some(Nbs { code: "117062400".to_string(), description: "Serviços de distribuição de programas de televisão por assinatura, na modalidade \"pague por exibição\" (pay-per-view)".to_string() })),
            ("1.01", None),
            ("1.0101", None),
            ("1.0101.1", None),
            ("1.9999.99.99", None),
            ("9.9999.99.99", None),
            ("1..0101.11.00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
            ("1.0101abc11.00", None),
            ("10.101.11.00", None),
            ("1010111000", None),
            ("1,0101,11,00", None),
            ("", None),
            ("1.0101 - 11/.00", Some(Nbs { code: "101011100".to_string(), description: "Serviços de construção de edificações residenciais de um e dois pavimentos".to_string() })),
        ];
        for (value, expected) in cases {
            assert_eq!(get(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_code_of_the_table_is_valid() {
        let (count, length) = (920, 9);
        assert_eq!(table().len(), count);
        for code in table().keys() {
            assert_eq!(code.len(), length, "{code}");
            assert!(is_valid(code), "{code}");
            assert_eq!(get(code).unwrap().code, *code);
        }
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatNbsOptions { pad: Some(pad) });
        assert_eq!(format_with_options("1011100", pad(true)), "0.0101.11.00");
        assert_eq!(
            format_with_options("1011100", pad(false)),
            format("1011100")
        );
        assert_eq!(format_with_options("1011100", None), format("1011100"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }
}
