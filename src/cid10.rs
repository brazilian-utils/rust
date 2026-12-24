//! CID-10 (Classificação Estatística Internacional de Doenças e Problemas
//! Relacionados à Saúde) utilities.
//!
//! Data source: DATASUS, CID-10 V2008 and the SIM table; see
//! `src/data/cid10.json` for provenance.
use crate::mask;
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const CATEGORY_LENGTH: usize = 3;
const SUBCATEGORY_LENGTH: usize = 4;

/// A CID-10 category or subcategory: its code, without the dot, and its
/// description.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Cid10 {
    pub code: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
struct Cid10File {
    data: Vec<Cid10>,
}

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/cid10.json");
        let parsed: Cid10File =
            serde_json::from_str(JSON_DATA).expect("Failed to parse cid10.json");
        parsed
            .data
            .into_iter()
            .map(|e| (e.code, e.description))
            .collect()
    })
}

/// Normalizes a CID-10 code into its upper case form without the dot.
/// Accepts only `A00`, `A000` and `A00.0`, in any case.
fn normalize(value: &str) -> Option<String> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(r"^[A-Za-z][0-9]{2}(?:\.?[0-9])?$").expect("Invalid CID-10 regex")
    });

    let trimmed = mask::trim(value);
    format.is_match(trimmed).then(|| parse(trimmed))
}

/// Removes the formatting of a CID-10 code: keeps only letters (in upper case)
/// and digits, up to the 4 characters of a subcategory.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cid10::parse;
///
/// assert_eq!(parse("A00.0"), "A000");
/// assert_eq!(parse("f32.2"), "F322");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(SUBCATEGORY_LENGTH)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Formats a CID-10 code, placing the dot of a subcategory (`A00.0`). A
/// category (`A00`) has no dot. Only the structure changes (use [`is_valid`]
/// to check the code).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cid10::format;
///
/// assert_eq!(format("f322"), "F32.2");
/// assert_eq!(format("A00"), "A00");
/// ```
pub fn format(value: &str) -> String {
    let code = parse(value);
    if code.len() <= CATEGORY_LENGTH {
        return code;
    }
    format!("{}.{}", &code[..CATEGORY_LENGTH], &code[CATEGORY_LENGTH..])
}

/// Checks whether a CID-10 category or subcategory exists in the official
/// table. The dot is optional and the case is ignored.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cid10::is_valid;
///
/// assert!(is_valid("A00.0"));
/// assert!(is_valid("I10"));
/// assert!(!is_valid("I10.0"));
/// ```
pub fn is_valid(value: &str) -> bool {
    normalize(value).is_some_and(|code| table().contains_key(&code))
}

/// Gets a CID-10 category or subcategory by its code, with or without the
/// dot.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cid10::get;
///
/// let disease = get("i10").unwrap();
/// assert_eq!(disease.code, "I10");
/// assert_eq!(disease.description, "Hipertensão essencial (primária)");
///
/// assert_eq!(get("I10.0"), None);
/// ```
pub fn get(value: &str) -> Option<Cid10> {
    let code = normalize(value)?;
    let description = table().get(&code)?.clone();
    Some(Cid10 { code, description })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_table_size() {
        assert_eq!(table().len(), 14237);
    }

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("I10.0", false),
            ("A00.0", true),
            ("A00.9", true),
            ("A000", true),
            ("F322", true),
            ("A00", true),
            ("I10", true),
            ("Z99.9", true),
            ("m54.5", true),
            (" M545 ", true),
            ("A00.2", false),
            ("A00.5", false),
            ("I109", false),
            ("U07", true),
            ("U07.1", true),
            ("u072", true),
            ("U07.3", false),
            ("A10", false),
            ("U09.9", false),
            ("", false),
            ("   ", false),
            ("A0", false),
            ("A00-0", false),
            ("A00.00", false),
            ("A00.0 Cólera", false),
            ("constructor", false),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "A00.0",
                Some(Cid10 {
                    code: "A000".to_string(),
                    description: "Cólera devida a Vibrio cholerae 01, biótipo cholerae".to_string(),
                }),
            ),
            (
                "a000",
                Some(Cid10 {
                    code: "A000".to_string(),
                    description: "Cólera devida a Vibrio cholerae 01, biótipo cholerae".to_string(),
                }),
            ),
            ("A00.5", None),
            (
                "F322",
                Some(Cid10 {
                    code: "F322".to_string(),
                    description: "Episódio depressivo grave sem sintomas psicóticos".to_string(),
                }),
            ),
            (
                "A00",
                Some(Cid10 {
                    code: "A00".to_string(),
                    description: "Cólera".to_string(),
                }),
            ),
            (
                "F32",
                Some(Cid10 {
                    code: "F32".to_string(),
                    description: "Episódios depressivos".to_string(),
                }),
            ),
            (
                "I10",
                Some(Cid10 {
                    code: "I10".to_string(),
                    description: "Hipertensão essencial (primária)".to_string(),
                }),
            ),
            (
                "Z99.9",
                Some(Cid10 {
                    code: "Z999".to_string(),
                    description: "Dependência de máquina e aparelho capacitante não especificado"
                        .to_string(),
                }),
            ),
            (
                "F43.0",
                Some(Cid10 {
                    code: "F430".to_string(),
                    description: "Reação aguda ao \"stress\"".to_string(),
                }),
            ),
            (
                "Z76.5",
                Some(Cid10 {
                    code: "Z765".to_string(),
                    description: "Pessoa fingindo ser doente [simulação consciente]".to_string(),
                }),
            ),
            (
                " m54.5 ",
                Some(Cid10 {
                    code: "M545".to_string(),
                    description: "Dor lombar baixa".to_string(),
                }),
            ),
            ("I10.0", None),
            (
                "U07",
                Some(Cid10 {
                    code: "U07".to_string(),
                    description: "Uso emergencial do U07".to_string(),
                }),
            ),
            (
                "U07.0",
                Some(Cid10 {
                    code: "U070".to_string(),
                    description: "Doença por cigarro eletrônico".to_string(),
                }),
            ),
            (
                "U07.1",
                Some(Cid10 {
                    code: "U071".to_string(),
                    description: "Infecção pelo novo Coronavírus (COVID-19)".to_string(),
                }),
            ),
            (
                "U07.2",
                Some(Cid10 {
                    code: "U072".to_string(),
                    description: "COVID-19, vírus não identificado".to_string(),
                }),
            ),
            ("A10", None),
            ("U09.9", None),
            ("U10.9", None),
            ("", None),
            ("   ", None),
            ("A00-0", None),
            ("A00.00", None),
            ("A00.0 Cólera", None),
            ("constructor", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_format_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("f322", "F32.2"),
            ("A000", "A00.0"),
            ("M545", "M54.5"),
            ("A00.0", "A00.0"),
            ("A00", "A00"),
            ("A00.", "A00"),
            ("A", "A"),
            ("A0", "A0"),
            (" A-00/0 ", "A00.0"),
            ("A00.01", "A00.0"),
            ("A00012345", "A00.0"),
            ("Z999", "Z99.9"),
            ("0A9Z", "0A9.Z"),
            ("", ""),
            (" . ", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(format(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_parse_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("A00.0", "A000"),
            ("A000", "A000"),
            ("A00", "A00"),
            ("f32.2", "F322"),
            (" A-0/0.0 ", "A000"),
            ("A", "A"),
            ("A00.", "A00"),
            ("A00.01", "A000"),
            ("A00012345", "A000"),
            ("0A.9Z", "0A9Z"),
            ("", ""),
            (" . ", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(parse(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_code_is_found_with_and_without_the_dot() {
        for (code, description) in table() {
            assert_eq!(parse(&format(code)), *code);
            for value in [code.clone(), format(code), code.to_lowercase()] {
                let entry = get(&value).unwrap();
                assert_eq!((&entry.code, &entry.description), (code, description));
            }
            assert!(!mask::trim(description).is_empty(), "{code}");
        }
    }

    #[test]
    fn test_non_ascii_values_do_not_panic() {
        for value in ["é00", "A0٠", "A00.0\u{301}", "ção"] {
            assert!(!is_valid(value), "{value:?}");
            format(value);
        }
    }
}
