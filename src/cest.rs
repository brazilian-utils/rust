//! CEST (Código Especificador da Substituição Tributária) utilities.
//!
//! Data source: CONFAZ, annexes of Convênio ICMS 142/18; see
//! `src/data/cest.json` for provenance. Revoked items are not in the table.
use crate::mask;
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const CEST_LENGTH: usize = 7;

/// A CEST, its official description and the name of its segment, as returned
/// by [`get`].
#[derive(Debug, Clone, PartialEq)]
pub struct Cest {
    pub code: String,
    pub description: String,
    pub segment: String,
}

#[derive(Debug, Deserialize)]
struct SegmentEntry {
    code: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct CestEntry {
    code: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct CestFile {
    segments: Vec<SegmentEntry>,
    data: Vec<CestEntry>,
}

fn table() -> &'static HashMap<String, Cest> {
    static TABLE: OnceLock<HashMap<String, Cest>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/cest.json");
        let parsed: CestFile = serde_json::from_str(JSON_DATA).expect("Failed to parse cest.json");
        let segments: HashMap<String, String> = parsed
            .segments
            .into_iter()
            .map(|s| (s.code, s.name))
            .collect();
        parsed
            .data
            .into_iter()
            .map(|e| {
                let cest = Cest {
                    segment: segments[&e.code[0..2]].clone(),
                    code: e.code.clone(),
                    description: e.description,
                };
                (e.code, cest)
            })
            .collect()
    })
}

/// Normalizes a CEST into its bare 7 digits. Accepts bare digits, left-padded
/// with zeros, or `NN.NNN.NN` with any run of separators between the groups.
fn normalize(value: &str) -> Option<String> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(r"^[0-9]{2}[\s.\-/]*[0-9]{3}[\s.\-/]*[0-9]{2}$").expect("Invalid CEST regex")
    });

    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("{:0>width$}", trimmed, width = CEST_LENGTH));
    }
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

/// Formats a CEST with the mask `NN.NNN.NN`, as far as the digits go; only
/// the structure changes (use [`is_valid`] to check the code).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cest::format;
///
/// assert_eq!(format("0100100"), "01.001.00");
/// assert_eq!(format("01001"), "01.001");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    apply_grouped_mask(&parse(value), &[2, 3, 2], &[".", "."])
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatCestOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a CEST like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cest::{format_with_options, FormatCestOptions};
///
/// let options = FormatCestOptions { pad: Some(true) };
/// assert_eq!(format_with_options("100100", Some(options)), "01.001.00");
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatCestOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "00.000.00", pad)
}

/// Removes CEST formatting and keeps only digits, capped to 7 digits. Nothing
/// is left-padded.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cest::parse;
///
/// assert_eq!(parse("01.001.00"), "0100100");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(CEST_LENGTH)
        .collect()
}

/// Checks whether a CEST is in force in the annexes of Convênio ICMS 142/18.
///
/// Bare digits are left-padded with zeros to 7 digits, because segments 01 to
/// 09 start with zero.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cest::is_valid;
///
/// assert!(is_valid("0100100"));
/// assert!(is_valid("01.001.00"));
/// assert!(is_valid("100100"));
/// assert!(!is_valid("01.110.00")); // revoked
/// assert!(!is_valid(""));
/// ```
pub fn is_valid(value: &str) -> bool {
    match normalize(value) {
        Some(code) => table().contains_key(&code),
        None => false,
    }
}

/// Looks a CEST up in the annexes of Convênio ICMS 142/18.
///
/// Returns `None` exactly when [`is_valid`] is `false`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cest::get;
///
/// let cest = get("01.001.00").unwrap();
/// assert_eq!(cest.code, "0100100");
/// assert_eq!(cest.segment, "Autopeças");
/// assert_eq!(get("0000000"), None);
/// ```
pub fn get(value: &str) -> Option<Cest> {
    table().get(&normalize(value)?).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("01001", "01.001"),
            ("0100100", "01.001.00"),
            ("2899900", "28.999.00"),
            ("17.024.05", "17.024.05"),
            ("0", "0"),
            ("01", "01"),
            ("010", "01.0"),
            ("010010", "01.001.0"),
            ("100100", "10.010.0"),
            ("0000000", "00.000.00"),
            ("01001009999", "01.001.00"),
            ("", ""),
            ("abc0100100", "01.001.00"),
            ("01-001/00", "01.001.00"),
        ];
        for (value, expected) in cases {
            assert_eq!(format(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_parse_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("01.001.00", "0100100"),
            ("CEST 28-999/00 ", "2899900"),
            ("01001009876", "0100100"),
            ("2899900", "2899900"),
            ("100100", "100100"),
            ("28.999", "28999"),
            ("", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(parse(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("01.001.00", true),
            ("100100", true),
            ("03.001.00", false),
            ("01.110.00", false),
            ("03.002.00", false),
            ("03.004.00", false),
            ("03.010.03", false),
            ("03.014.00", false),
            ("03.016.00", false),
            ("10.023.00", false),
            ("17.049.08", false),
            ("17.049.09", false),
            ("20.035.01", false),
            ("27.001.00", false),
            ("0100100", true),
            ("28.999.00", true),
            ("03.021.00", true),
            ("03.021.06", true),
            ("03.021.07", false),
            ("0000000", false),
            ("9999999", false),
            ("", false),
            ("abc0100100", false),
            ("01.001.00.", false),
            ("1.001.00", false),
            ("       ", false),
            ("05..001.00", true),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("05.001.00", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("0500100", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("01.001.00", Some(Cest { code: "0100100".to_string(), description: "Catalisadores em colmeia cerâmica ou metálica para conversão catalítica de gases de escape de veículos e outros catalisadores".to_string(), segment: "Autopeças".to_string() })),
            ("500100", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("2899900", Some(Cest { code: "2899900".to_string(), description: "Outros produtos comercializados pelo sistema de marketing direto porta-a-porta a consumidor final não relacionados em outros itens deste anexo".to_string(), segment: "Venda de mercadorias pelo sistema porta a porta".to_string() })),
            ("5.001.00", None),
            (" 05.001.00 ", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("\t05 001-00\n", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("05/00100", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("16.001.00", Some(Cest { code: "1600100".to_string(), description: "Pneus novos, dos tipos utilizados em automóveis de passageiros (incluídos os veículos de uso misto - camionetas e os automóveis de corrida)".to_string(), segment: "Pneumáticos, câmaras de ar e protetores de borracha".to_string() })),
            ("09.004.00", Some(Cest { code: "0900400".to_string(), description: "“Starter”".to_string(), segment: "Lâmpadas, reatores e “starter”".to_string() })),
            ("03.001.00", None),
            ("17.049.08", None),
            ("20.035.01", None),
            ("0000000", None),
            ("15.001.00", None),
            ("18.001.00", None),
            ("05001000", None),
            ("50010000", None),
            ("", None),
            ("abc0500100", None),
            ("05..001.00", Some(Cest { code: "0500100".to_string(), description: "Cimento".to_string(), segment: "Cimentos".to_string() })),
            ("050.01.00", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_code_of_the_table_is_valid() {
        let (count, length) = (1040, 7);
        assert_eq!(table().len(), count);
        for code in table().keys() {
            assert_eq!(code.len(), length, "{code}");
            assert!(is_valid(code), "{code}");
            assert_eq!(get(code).unwrap().code, *code);
        }
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatCestOptions { pad: Some(pad) });
        assert_eq!(format_with_options("100100", pad(true)), "01.001.00");
        assert_eq!(format_with_options("100100", pad(false)), format("100100"));
        assert_eq!(format_with_options("100100", None), format("100100"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }
}
