//! cClassTrib (Código de Classificação Tributária do IBS e da CBS) utilities.
//!
//! Data source: Portal Nacional da NF-e, Tabela de Classificação Tributária do
//! IBS e CBS; see `src/data/classTrib.json` for provenance. Only the
//! classifications in force are included.
use crate::cst_ibs_cbs;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// A cClassTrib code, its CST-IBS/CBS, its short name and its description, as
/// returned by [`get`].
#[derive(Debug, Clone, PartialEq)]
pub struct ClassTrib {
    pub code: String,
    pub cst: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
struct ClassTribEntry {
    code: String,
    name: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct ClassTribFile {
    data: Vec<ClassTribEntry>,
}

fn table() -> &'static HashMap<String, ClassTrib> {
    static TABLE: OnceLock<HashMap<String, ClassTrib>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/classTrib.json");
        let parsed: ClassTribFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse classTrib.json");
        parsed
            .data
            .into_iter()
            .map(|e| {
                let class_trib = ClassTrib {
                    cst: e.code[0..3].to_string(),
                    code: e.code.clone(),
                    name: e.name,
                    description: e.description,
                };
                (e.code, class_trib)
            })
            .collect()
    })
}

/// Checks whether a cClassTrib code exists in the official table.
///
/// Accepts bare digits only; a value shorter than 6 digits is left-padded with
/// zeros.
///
/// # Arguments
///
/// * `value` - The cClassTrib code.
/// * `cst` - Optionally, the CST-IBS/CBS the code must belong to: the first 3
///   digits of a cClassTrib are its CST.
///
/// # Examples
///
/// ```
/// use brazilian_utils::class_trib::is_valid;
///
/// assert!(is_valid("200001", None));
/// assert!(is_valid("1", None)); // 000001
/// assert!(is_valid("200001", Some("200")));
/// assert!(!is_valid("200001", Some("000")));
/// assert!(!is_valid("200.001", None));
/// ```
pub fn is_valid(value: &str, cst: Option<&str>) -> bool {
    match (get(value), cst) {
        (Some(class_trib), Some(cst)) => cst_ibs_cbs::normalize(cst) == Some(class_trib.cst),
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// Looks a cClassTrib code up in the official table.
///
/// Returns `None` exactly when [`is_valid`], called without a CST, is
/// `false`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::class_trib::get;
///
/// let class_trib = get("000002").unwrap();
/// assert_eq!(class_trib.cst, "000");
/// assert_eq!(class_trib.name, "Exploração de via");
/// assert_eq!(get("999999"), None);
/// ```
pub fn get(value: &str) -> Option<ClassTrib> {
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    table().get(&format!("{:0>6}", trimmed)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, Option<&str>, _)> = vec![
            ("200001", Some("000"), false),
            ("220001", None, false),
            ("000001", None, true),
            ("200001", None, true),
            ("410999", None, true),
            ("830001", None, true),
            ("1", None, true),
            ("11001", None, true),
            (" 200001 ", None, true),
            ("221004", None, true),
            ("220003", None, false),
            ("999999", None, false),
            ("0", None, false),
            ("0200001", None, false),
            ("200", None, false),
            ("c200001", None, false),
            ("200 001", None, false),
            ("", None, false),
            ("200001", Some("200"), true),
            ("410999", Some("410"), true),
            ("620007", Some(" 620 "), true),
            ("1", Some("0"), true),
            ("011001", Some("11"), true),
            ("010001", Some("011"), false),
            ("220001", Some("220"), false),
            ("200001", Some(""), false),
            ("200001", Some("200001"), false),
            ("200001", Some("-200"), false),
        ];
        for (value, option, expected) in cases {
            assert_eq!(is_valid(value, option), expected, "{value:?} {option:?}");
        }
    }

    #[test]
    fn test_get_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("000002", Some(ClassTrib { code: "000002".to_string(), cst: "000".to_string(), name: "Exploração de via".to_string(), description: "Exploração de via, observado o art. 11 da Lei Complementar nº 214, de 2025.".to_string() })),
            ("410999", Some(ClassTrib { code: "410999".to_string(), cst: "410".to_string(), name: "Operações não onerosas sem previsão de tributação, não especificadas anteriormente".to_string(), description: "Operações não onerosas sem previsão de tributação, não especificadas anteriormente, observado o art. 4º da Lei Complementar nº 214, de 2025.".to_string() })),
            ("811001", Some(ClassTrib { code: "811001".to_string(), cst: "811".to_string(), name: "Anulação de Crédito por Saídas Imunes/Isentas".to_string(), description: "Anulação de crédito proporcional ao valor das operações imunes e isentas, observado o art. 51 da Lei Complementar nº 214, de 2025.".to_string() })),
            ("1", Some(ClassTrib { code: "000001".to_string(), cst: "000".to_string(), name: "Situações tributadas integralmente pelo IBS e CBS.".to_string(), description: "Situações tributadas integralmente pelo IBS e CBS.".to_string() })),
            (" 000001 ", Some(ClassTrib { code: "000001".to_string(), cst: "000".to_string(), name: "Situações tributadas integralmente pelo IBS e CBS.".to_string(), description: "Situações tributadas integralmente pelo IBS e CBS.".to_string() })),
            ("10002", Some(ClassTrib { code: "010002".to_string(), cst: "010".to_string(), name: "Operações do serviço financeiro".to_string(), description: "Operações do serviço financeiro".to_string() })),
            ("620007", Some(ClassTrib { code: "620007".to_string(), cst: "620".to_string(), name: "Perecimento, deteriorização, roubo, furto ou extravio no regime monofásico".to_string(), description: "Perecimento, deteriorização, roubo, furto ou extravio no regime monofásico sem estorno de crédito, observado o art. 47 da Lei Complementar nº 214, de 2025.".to_string() })),
            ("830001", Some(ClassTrib { code: "830001".to_string(), cst: "830".to_string(), name: "Documento com exclusão da BC da CBS e do IBS de energia elétrica fornecida pela distribuidora à UC".to_string(), description: "Documento com exclusão da base de cálculo da CBS e do IBS refrente à energia elétrica fornecida pela distribuidora à unidade consumidora, conforme Art 28, parágrafos 3° e 4°.".to_string() })),
            ("220001", None),
            ("220002", None),
            ("220003", None),
            ("999999", None),
            ("000000", None),
            ("2000010", None),
            ("200", None),
            ("c200001", None),
            ("200.001", None),
            ("", None),
            ("__proto__", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_code_of_the_table_is_valid() {
        let (count, length) = (161, 6);
        assert_eq!(table().len(), count);
        for code in table().keys() {
            assert_eq!(code.len(), length, "{code}");
            assert!(is_valid(code, None), "{code}");
            assert_eq!(get(code).unwrap().code, *code);
        }
    }
}
