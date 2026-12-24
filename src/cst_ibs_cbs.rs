//! CST-IBS/CBS (Código de Situação Tributária do IBS e da CBS) utilities.
//!
//! Data source: Portal Nacional da NF-e, Tabela de Classificação Tributária do
//! IBS e CBS; see `src/data/cstIbsCbs.json` for provenance. These 3-digit
//! codes are separate from the ones of [`crate::cst`], which collide with them.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct CstIbsCbsEntry {
    code: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct CstIbsCbsFile {
    data: Vec<CstIbsCbsEntry>,
}

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/cstIbsCbs.json");
        let parsed: CstIbsCbsFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse cstIbsCbs.json");
        parsed
            .data
            .into_iter()
            .map(|e| (e.code, e.description))
            .collect()
    })
}

/// Normalizes a code into 3 digits: only bare digits are accepted, left-padded
/// with zeros.
pub(crate) fn normalize(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{:0>3}", trimmed))
}

/// Checks whether a CST-IBS/CBS code exists in the official table.
///
/// Accepts bare digits only; a value shorter than 3 digits is left-padded with
/// zeros.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cst_ibs_cbs::is_valid;
///
/// assert!(is_valid("000"));
/// assert!(is_valid("10")); // 010
/// assert!(!is_valid("999"));
/// assert!(!is_valid("2.00"));
/// ```
pub fn is_valid(value: &str) -> bool {
    match normalize(value) {
        Some(code) => table().contains_key(&code),
        None => false,
    }
}

/// A CST-IBS/CBS code and its official description, as returned by [`get`].
#[derive(Debug, Clone, PartialEq)]
pub struct CstIbsCbs {
    pub code: String,
    pub description: String,
}

/// Looks a CST-IBS/CBS code up in the official table.
///
/// Returns `None` exactly when [`is_valid`] is `false`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cst_ibs_cbs::get;
///
/// let cst = get("0").unwrap();
/// assert_eq!(cst.code, "000");
/// assert_eq!(cst.description, "Tributação integral");
/// assert_eq!(get("999"), None);
/// ```
pub fn get(value: &str) -> Option<CstIbsCbs> {
    let code = normalize(value)?;
    table().get(&code).map(|description| CstIbsCbs {
        code,
        description: description.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("10", true),
            ("000", true),
            ("410", true),
            ("830", true),
            ("200", true),
            ("0", true),
            ("11", true),
            (" 410 ", true),
            ("220", true),
            ("100", false),
            ("999", false),
            ("20", false),
            ("060", false),
            ("49", false),
            ("0000", false),
            ("200001", false),
            ("cst200", false),
            ("2.00", false),
            ("200\n1", false),
            ("", false),
            ("   ", false),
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
                "410",
                Some(CstIbsCbs {
                    code: "410".to_string(),
                    description: "Imunidade e não incidência".to_string(),
                }),
            ),
            (
                "000",
                Some(CstIbsCbs {
                    code: "000".to_string(),
                    description: "Tributação integral".to_string(),
                }),
            ),
            (
                "620",
                Some(CstIbsCbs {
                    code: "620".to_string(),
                    description: "Tributação monofásica".to_string(),
                }),
            ),
            (
                "200",
                Some(CstIbsCbs {
                    code: "200".to_string(),
                    description: "Alíquota reduzida".to_string(),
                }),
            ),
            (
                "011",
                Some(CstIbsCbs {
                    code: "011".to_string(),
                    description: "Tributação com alíquotas uniformes reduzidas".to_string(),
                }),
            ),
            (
                "820",
                Some(CstIbsCbs {
                    code: "820".to_string(),
                    description: "Tributação em documento específico".to_string(),
                }),
            ),
            (
                "222",
                Some(CstIbsCbs {
                    code: "222".to_string(),
                    description: "Redução de base de cálculo".to_string(),
                }),
            ),
            (
                "515",
                Some(CstIbsCbs {
                    code: "515".to_string(),
                    description: "Diferimento com redução de alíquota".to_string(),
                }),
            ),
            (
                "811",
                Some(CstIbsCbs {
                    code: "811".to_string(),
                    description: "Ajustes".to_string(),
                }),
            ),
            (
                "10",
                Some(CstIbsCbs {
                    code: "010".to_string(),
                    description: "Tributação com alíquotas uniformes".to_string(),
                }),
            ),
            (
                " 010 ",
                Some(CstIbsCbs {
                    code: "010".to_string(),
                    description: "Tributação com alíquotas uniformes".to_string(),
                }),
            ),
            (
                "0",
                Some(CstIbsCbs {
                    code: "000".to_string(),
                    description: "Tributação integral".to_string(),
                }),
            ),
            ("100", None),
            ("060", None),
            ("0000", None),
            ("200001", None),
            ("cst200", None),
            ("2-00", None),
            ("", None),
            ("__proto__", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_code_of_the_table_is_valid() {
        let (count, length) = (18, 3);
        assert_eq!(table().len(), count);
        for code in table().keys() {
            assert_eq!(code.len(), length, "{code}");
            assert!(is_valid(code), "{code}");
            assert_eq!(get(code).unwrap().code, *code);
        }
    }
}
