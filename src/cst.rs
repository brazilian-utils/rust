/// CST (Código de Situação Tributária) utilities.
///
/// Covers four sub-tables: the ICMS origin digit (Tabela A), the ICMS CST
/// (Tabela B), the IPI CST and the shared PIS/COFINS CST. The 3-digit ICMS
/// CST is the origin digit concatenated with the 2-digit Tabela B code.
use crate::mask;
use serde::Deserialize;
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
struct CstEntry {
    code: String,
}

#[derive(Debug, Deserialize)]
struct CstSubTable {
    entries: Vec<CstEntry>,
}

#[derive(Debug, Deserialize)]
struct CstData {
    #[serde(rename = "icmsOrigin")]
    icms_origin: CstSubTable,
    #[serde(rename = "icmsCst")]
    icms_cst: CstSubTable,
    #[serde(rename = "ipiCst")]
    ipi_cst: CstSubTable,
    #[serde(rename = "pisCofinsCst")]
    pis_cofins_cst: CstSubTable,
}

#[derive(Debug, Deserialize)]
struct CstFile {
    data: CstData,
}

struct Tables {
    icms_origin: HashSet<String>,
    icms_cst: HashSet<String>,
    ipi_cst: HashSet<String>,
    pis_cofins_cst: HashSet<String>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/cst.json");
        let parsed: CstFile = serde_json::from_str(JSON_DATA).expect("Failed to parse cst.json");
        let to_set = |t: CstSubTable| t.entries.into_iter().map(|e| e.code).collect();
        Tables {
            icms_origin: to_set(parsed.data.icms_origin),
            icms_cst: to_set(parsed.data.icms_cst),
            ipi_cst: to_set(parsed.data.ipi_cst),
            pis_cofins_cst: to_set(parsed.data.pis_cofins_cst),
        }
    })
}

/// Options for [`is_valid`].
#[derive(Debug, Clone, Default)]
pub struct IsValidCstOptions {
    /// Restricts the table: `"icms"`, `"ipi"`, `"pis"` or `"cofins"`
    /// (PIS and COFINS share a table). Omitted or unknown, every table is
    /// accepted.
    pub tax: Option<String>,
}

/// Checks whether a CST code is valid for a tax.
///
/// - `options.tax` picks the table: `icms` (3 digits, origem `0`-`8` plus
///   the Tabela B code, or the Tabela B code alone), `ipi`, `pis` or `cofins`
///   (2 digits). Omitted or unknown, every table is accepted.
/// - A single digit is padded to the 3-digit ICMS form, which may have
///   separators after the origin digit. White space around the value is ignored.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cst::is_valid;
///
/// assert!(is_valid("110", None));
/// assert!(is_valid("1-10", None));
/// assert!(is_valid("10", None)); // Tabela B of the ICMS
/// assert!(is_valid("00", None)); // valid IPI CST
/// assert!(is_valid("07", None)); // valid PIS/COFINS CST
/// assert!(!is_valid("999", None));
/// assert!(!is_valid("0-0", None));
/// ```
pub fn is_valid(value: &str, options: Option<IsValidCstOptions>) -> bool {
    let trimmed = value.trim_matches(mask::is_space);
    let digits = if trimmed.len() == 2 {
        mask::digit_groups(trimmed, &[2])
    } else {
        // A single digit is the end of the 3-digit ICMS form.
        let written = if trimmed.len() == 1 {
            format!("00{}", trimmed)
        } else {
            trimmed.to_string()
        };
        mask::digit_groups(&written, &[1, 2])
    };
    let digits = match digits {
        Some(digits) => digits,
        None => return false,
    };

    let t = tables();
    let is_icms = || match digits.split_at(digits.len() - 2) {
        ("", code) => t.icms_cst.contains(code),
        (origin, code) => t.icms_origin.contains(origin) && t.icms_cst.contains(code),
    };
    let is_ipi = || t.ipi_cst.contains(&digits);
    let is_pis_cofins = || t.pis_cofins_cst.contains(&digits);

    match options.and_then(|o| o.tax).as_deref() {
        Some("icms") => is_icms(),
        Some("ipi") => is_ipi(),
        Some("pis") | Some("cofins") => is_pis_cofins(),
        _ => is_icms() || is_ipi() || is_pis_cofins(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tax(t: &str) -> Option<IsValidCstOptions> {
        Some(IsValidCstOptions {
            tax: Some(t.to_string()),
        })
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid("110", None));
        assert!(is_valid("00", None));
        assert!(is_valid("07", None));
        assert!(!is_valid("999", None));
        assert!(!is_valid("0-0", None));
    }

    #[test]
    fn test_is_valid_with_tax_filter() {
        assert!(is_valid("110", tax("icms")));
        assert!(is_valid("00", tax("icms"))); // Tabela B alone
        assert!(is_valid("00", tax("ipi")));
        assert!(!is_valid("07", tax("ipi")));
        assert!(is_valid("07", tax("pis")));
        assert!(is_valid("07", tax("cofins")));
        assert!(is_valid("1-10", tax("icms")));
    }

    #[test]
    fn test_icms_codes_of_the_fuels() {
        for code in ["002", "015", "053", "061"] {
            assert!(is_valid(code, None), "{}", code);
        }
        assert!(!is_valid("012", None));
    }

    #[test]
    fn test_icms_forms() {
        let icms = |value: &str| {
            let tax = Some("icms".to_string());
            is_valid(value, Some(IsValidCstOptions { tax }))
        };
        for value in ["0", " 2 ", "10", "53", "1--10", " 0 . 10 "] {
            assert!(icms(value), "{}", value);
        }
        for value in ["", "-", "-1", "9", "11-0", "910", "49", "1-1-0", "ç"] {
            assert!(!icms(value), "{}", value);
        }
    }
}
