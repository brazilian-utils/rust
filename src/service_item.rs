//! Service list (Lista de serviços) of Lei Complementar 116/2003 utilities.
//!
//! Data source: Sistema Nacional NFS-e, ANEXO B; see
//! `src/data/serviceItems.json` for provenance. Vetoed subitems and item
//! headings are not in the table.
use regex::Regex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct ServiceItemEntry {
    code: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct ServiceItemFile {
    data: Vec<ServiceItemEntry>,
}

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/serviceItems.json");
        let parsed: ServiceItemFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse serviceItems.json");
        parsed
            .data
            .into_iter()
            .map(|e| (e.code, e.description))
            .collect()
    })
}

/// Normalizes a subitem into 4 bare digits. Accepts an item of 1 or 2 digits
/// and a subitem of 2, with any run of separators between them, or none.
fn normalize(value: &str) -> Option<String> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(r"^[0-9]{1,2}[\s.\-/]*[0-9]{2}$").expect("Invalid service item regex")
    });

    let trimmed = value.trim();
    if !format.is_match(trimmed) {
        return None;
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    Some(format!("{:0>4}", digits))
}

/// Checks whether a value is a subitem in force of the service list annexed
/// to Lei Complementar 116/2003.
///
/// # Examples
///
/// ```
/// use brazilian_utils::service_item::is_valid;
///
/// assert!(is_valid("1.01"));
/// assert!(is_valid("0101"));
/// assert!(!is_valid("3.01")); // vetoed
/// assert!(!is_valid("1")); // item heading
/// ```
pub fn is_valid(value: &str) -> bool {
    match normalize(value) {
        Some(code) => table().contains_key(&code),
        None => false,
    }
}

/// A subitem of the service list and its official description, as returned by
/// [`get`].
#[derive(Debug, Clone, PartialEq)]
pub struct ServiceItem {
    pub code: String,
    pub description: String,
}

/// Looks a subitem up in the service list of Lei Complementar 116/2003.
///
/// The returned code is the form the law prints: the item without a leading
/// zero, a dot and the 2-digit subitem. Returns `None` exactly when
/// [`is_valid`] is `false`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::service_item::get;
///
/// let item = get("0101").unwrap();
/// assert_eq!(item.code, "1.01");
/// assert_eq!(item.description, "Análise e desenvolvimento de sistemas.");
/// assert_eq!(get("3.01"), None);
/// ```
pub fn get(value: &str) -> Option<ServiceItem> {
    let digits = normalize(value)?;
    table().get(&digits).map(|description| ServiceItem {
        code: format!("{}.{}", digits[0..2].trim_start_matches('0'), &digits[2..]),
        description: description.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("3.01", false),
            ("99.01", false),
            ("1.01", true),
            ("17.25", true),
            ("40.01", true),
            ("01.01", true),
            ("0101", true),
            ("101", true),
            ("17.07", false),
            ("010101", false),
            ("1.1", false),
            ("1-01", true),
            ("", false),
            ("  1.01\n", true),
            ("constructor", false),
            ("11.05", true),
            ("7.14", false),
            ("7.15", false),
            ("13.01", false),
            ("1 01", true),
            ("1..01", true),
            ("1/01", true),
            ("1_01", false),
            ("1,01", false),
            ("1.01.01", false),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("1.01", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("0101", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("1.02", Some(ServiceItem { code: "1.02".to_string(), description: "Programação.".to_string() })),
            ("01.01", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("101", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("40.01", Some(ServiceItem { code: "40.01".to_string(), description: "Obras de arte sob encomenda.".to_string() })),
            ("4001", Some(ServiceItem { code: "40.01".to_string(), description: "Obras de arte sob encomenda.".to_string() })),
            ("10.04", Some(ServiceItem { code: "10.04".to_string(), description: "Agenciamento, corretagem ou intermediação de contratos de arrendamento mercantil (leasing), de franquia (franchising) e de faturização (factoring).".to_string() })),
            ("11.05", Some(ServiceItem { code: "11.05".to_string(), description: "Serviços relacionados ao monitoramento e rastreamento a distância, em qualquer via ou local, de veículos, cargas, pessoas e semoventes em circulação ou movimento, realizados por meio de telefonia móvel, transmissão de satélites, rádio ou qualquer outro meio, inclusive pelas empresas de Tecnologia da Informação Veicular, independentemente de o prestador de serviços ser proprietário ou não da infraestrutura de telecomunicações que utiliza.".to_string() })),
            (" 1.01\n", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("17.14", Some(ServiceItem { code: "17.14".to_string(), description: "Advocacia".to_string() })),
            ("3.01", None),
            ("7.14", None),
            ("7.15", None),
            ("13.01", None),
            ("17.07", None),
            ("99.01", None),
            ("1", None),
            ("010101", None),
            ("1.01.01", None),
            ("1.10", None),
            ("41.01", None),
            ("1.1", None),
            ("1-01", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("1,01", None),
            ("001.01", None),
            ("", None),
            ("1 01", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("1..01", Some(ServiceItem { code: "1.01".to_string(), description: "Análise e desenvolvimento de sistemas.".to_string() })),
            ("1_01", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_code_of_the_table_is_valid() {
        assert_eq!(table().len(), 200);
        for code in table().keys() {
            let item = get(code).unwrap();
            assert_eq!(get(&item.code), Some(item), "{code}");
        }
    }
}
