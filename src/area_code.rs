/// DDD (Brazilian area code) utilities.
///
/// Data source: Anatel Plano Geral de Numeração (Resolução nº 749/2022); see
/// `src/data/areaCodes.json` for provenance.
use crate::mask;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize, Clone)]
struct AreaCodeEntry {
    #[serde(rename = "areaCode")]
    area_code: u32,
    #[serde(rename = "stateCode")]
    state_code: String,
    #[serde(rename = "stateName")]
    state_name: String,
    #[serde(rename = "regionCode")]
    region_code: String,
    #[serde(rename = "regionName")]
    region_name: String,
    #[serde(rename = "stateCodes")]
    state_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct AreaCodeFile {
    data: Vec<AreaCodeEntry>,
}

fn entries() -> &'static Vec<AreaCodeEntry> {
    static ENTRIES: OnceLock<Vec<AreaCodeEntry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/areaCodes.json");
        let parsed: AreaCodeFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse areaCodes.json");
        parsed.data
    })
}

fn by_code() -> &'static HashMap<u32, AreaCodeEntry> {
    static BY_CODE: OnceLock<HashMap<u32, AreaCodeEntry>> = OnceLock::new();
    BY_CODE.get_or_init(|| {
        entries()
            .iter()
            .cloned()
            .map(|e| (e.area_code, e))
            .collect()
    })
}

/// The state and region a DDD (area code) belongs to, as returned by
/// [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct AreaCodeInfo {
    pub area_code: u32,
    pub state_code: String,
    pub state_name: String,
    pub region_code: String,
    pub region_name: String,
    pub state_codes: Vec<String>,
}

/// Returns the state and region a DDD (area code) belongs to, among the 67
/// DDDs in use under the Anatel Plano Geral de Numeração.
///
/// For the four DDDs that straddle a state border (61, 42, 47 and 49) the
/// list of states also has the other state, the seat first.
///
/// # Arguments
///
/// * `area_code` - The DDD to look up.
///
/// # Returns
///
/// The area code's info, or `None` when it is not in use.
///
/// # Examples
///
/// ```
/// use brazilian_utils::area_code::get_info;
///
/// let info = get_info(11).unwrap();
/// assert_eq!(info.state_code, "SP");
///
/// let df = get_info(61).unwrap();
/// assert_eq!(df.state_codes, vec!["DF".to_string(), "GO".to_string()]);
///
/// assert_eq!(get_info(20), None);
/// ```
pub fn get_info(area_code: u32) -> Option<AreaCodeInfo> {
    by_code().get(&area_code).map(|e| AreaCodeInfo {
        area_code: e.area_code,
        state_code: e.state_code.clone(),
        state_name: e.state_name.clone(),
        region_code: e.region_code.clone(),
        region_name: e.region_name.clone(),
        state_codes: e.state_codes.clone(),
    })
}

/// Like [`get_info`], for a DDD written as text; only its digits count.
///
/// # Examples
///
/// ```
/// use brazilian_utils::area_code::get_info_from_str;
///
/// assert_eq!(get_info_from_str("(11)").unwrap().state_code, "SP");
/// assert_eq!(get_info_from_str("20"), None);
/// assert_eq!(get_info_from_str(""), None);
/// ```
pub fn get_info_from_str(area_code: &str) -> Option<AreaCodeInfo> {
    let digits: String = area_code.chars().filter(|c| c.is_ascii_digit()).collect();
    get_info(digits.parse().ok()?)
}

/// Returns every DDD (area code) that serves a state, sorted in ascending
/// order.
///
/// A DDD that straddles a border is listed under every state it serves.
///
/// # Arguments
///
/// * `state_code` - The state (UF) to look up, matched case-insensitively.
///
/// # Returns
///
/// The DDDs serving `state_code`, or an empty list when it is not a
/// Brazilian state.
///
/// # Examples
///
/// ```
/// use brazilian_utils::area_code::list_by_state;
///
/// assert_eq!(list_by_state("SP"), vec![11, 12, 13, 14, 15, 16, 17, 18, 19]);
/// assert_eq!(list_by_state("sc"), vec![42, 47, 48, 49]);
/// assert_eq!(list_by_state("XX"), Vec::<u32>::new());
/// ```
pub fn list_by_state(state_code: &str) -> Vec<u32> {
    let upper = mask::trim(state_code).to_uppercase();
    let mut result: Vec<u32> = entries()
        .iter()
        .filter(|e| e.state_codes.iter().any(|s| s == &upper))
        .map(|e| e.area_code)
        .collect();
    result.sort_unstable();
    result
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MunicipalityAreaCodeEntry {
    area_code: u32,
    municipality_codes: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct MunicipalityAreaCodeFile {
    data: Vec<MunicipalityAreaCodeEntry>,
}

fn by_municipality_code() -> &'static HashMap<String, u32> {
    static BY_MUNICIPALITY_CODE: OnceLock<HashMap<String, u32>> = OnceLock::new();
    BY_MUNICIPALITY_CODE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/municipalityAreaCodes.json");
        let parsed: MunicipalityAreaCodeFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse municipalityAreaCodes.json");
        parsed
            .data
            .into_iter()
            .flat_map(|e| {
                let area_code = e.area_code;
                e.municipality_codes
                    .into_iter()
                    .map(move |code| (code, area_code))
            })
            .collect()
    })
}

/// Returns the DDD (area code) a municipality dials, from its 7-digit IBGE
/// code.
///
/// Data source: Anatel Códigos Nacionais; see
/// `src/data/municipalityAreaCodes.json` for provenance.
///
/// # Arguments
///
/// * `code` - The IBGE code, with or without mask symbols.
///
/// # Returns
///
/// The DDD, or `None` when `code` is not a Brazilian municipality.
///
/// # Examples
///
/// ```
/// use brazilian_utils::area_code::get_by_municipality_code;
///
/// assert_eq!(get_by_municipality_code("3550308"), Some(11)); // São Paulo
/// assert_eq!(get_by_municipality_code("4213609"), Some(42)); // Porto União (SC)
/// assert_eq!(get_by_municipality_code("0000000"), None);
/// ```
pub fn get_by_municipality_code(code: &str) -> Option<u32> {
    let digits: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    by_municipality_code().get(&digits).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_info() {
        let info = get_info(11).unwrap();
        assert_eq!(info.state_code, "SP");
        assert_eq!(info.state_name, "São Paulo");
        assert_eq!(info.region_code, "SE");
        assert_eq!(info.state_codes, vec!["SP".to_string()]);

        let df = get_info(61).unwrap();
        assert_eq!(df.state_code, "DF");
        assert_eq!(df.state_codes, vec!["DF".to_string(), "GO".to_string()]);

        let pr = get_info(42).unwrap();
        assert_eq!(pr.state_code, "PR");
        assert_eq!(pr.state_codes, vec!["PR".to_string(), "SC".to_string()]);

        assert_eq!(get_info(0), None);
        assert_eq!(get_info(20), None);
    }

    #[test]
    fn test_list_by_state() {
        assert_eq!(
            list_by_state("SP"),
            vec![11, 12, 13, 14, 15, 16, 17, 18, 19]
        );
        assert_eq!(
            list_by_state("sp"),
            vec![11, 12, 13, 14, 15, 16, 17, 18, 19]
        );
        assert_eq!(list_by_state("AC"), vec![68]);
        assert_eq!(list_by_state("PE"), vec![81, 87]);
        assert_eq!(list_by_state("SC"), vec![42, 47, 48, 49]);
        assert_eq!(list_by_state("XX"), Vec::<u32>::new());
        assert_eq!(list_by_state(""), Vec::<u32>::new());
    }

    #[test]
    fn test_get_by_municipality_code_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("3550308", Some(11)),
            ("4122305", Some(47)),
            ("3509502", Some(19)),
            ("3304557", Some(21)),
            ("1200401", Some(68)),
            ("2605459", Some(81)),
            ("3518800", Some(11)),
            (" 355-030-8 ", Some(11)),
            ("3550308 SP", Some(11)),
            ("5300108", Some(61)),
            ("5212501", Some(61)),
            ("5222203", Some(61)),
            ("4213609", Some(42)),
            ("4102604", Some(49)),
            ("0000000", None),
            ("355030", None),
            ("35503080", None),
            ("", None),
            ("SP", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get_by_municipality_code(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_municipality_has_an_area_code() {
        for m in crate::municipality::list(None) {
            let area_code = get_by_municipality_code(&m.code).unwrap();
            assert!(
                get_info(area_code)
                    .unwrap()
                    .state_codes
                    .contains(&m.state_code),
                "{m:?}"
            );
        }
    }

    #[test]
    fn test_get_info_from_str() {
        assert_eq!(get_info_from_str("61"), get_info(61));
        assert_eq!(get_info_from_str(" 011 "), get_info(11));
        for value in ["", "abc", "20", "0", "99999999999999999999"] {
            assert_eq!(get_info_from_str(value), None, "{}", value);
        }
    }

    #[test]
    fn test_list_by_state_ignores_case_and_spaces() {
        assert_eq!(list_by_state(" sp "), list_by_state("SP"));
        assert!(!list_by_state("SP").is_empty());
    }
}
