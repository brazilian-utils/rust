use crate::area_code;
/// Brazilian municipality utilities.
///
/// Data source: IBGE Localidades API; see `src/data/municipalities.json`
/// for provenance.
use crate::{mask, state};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Normalizes a name for pt-BR-ish collation: strips accents and lower-cases.
fn collation_key(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}

/// A municipality, as returned by [`get_by_code`] and [`list`].
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Municipality {
    pub code: String,
    pub name: String,
    #[serde(rename = "stateCode")]
    pub state_code: String,
}

#[derive(Debug, Deserialize)]
struct MunicipalityFile {
    data: Vec<Municipality>,
}

fn entries() -> &'static Vec<Municipality> {
    static ENTRIES: OnceLock<Vec<Municipality>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/municipalities.json");
        let parsed: MunicipalityFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse municipalities.json");
        parsed.data
    })
}

fn by_code() -> &'static HashMap<String, Municipality> {
    static BY_CODE: OnceLock<HashMap<String, Municipality>> = OnceLock::new();
    BY_CODE.get_or_init(|| {
        entries()
            .iter()
            .cloned()
            .map(|m| (m.code.clone(), m))
            .collect()
    })
}

/// Looks a municipality up by its 7-digit IBGE code.
///
/// # Arguments
///
/// * `code` - The IBGE code, with or without mask symbols.
///
/// # Returns
///
/// The municipality, or `None` when `code` is not 7 digits long or matches
/// none.
///
/// # Examples
///
/// ```
/// use brazilian_utils::municipality::get_by_code;
///
/// let m = get_by_code("3550308").unwrap();
/// assert_eq!(m.name, "São Paulo");
/// assert_eq!(m.state_code, "SP");
///
/// assert_eq!(get_by_code("0000000"), None);
/// ```
pub fn get_by_code(code: &str) -> Option<Municipality> {
    let digits: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 7 {
        return None;
    }
    by_code().get(&digits).cloned()
}

/// Returns the Brazilian municipalities published by the IBGE, sorted by
/// name (pt-BR collation) and then by state: all of them, or those of one state.
///
/// Only an omitted `state_code` returns the full list; an empty or unknown
/// code returns an empty list. `state_code` ignores case and
/// surrounding whitespace.
///
/// # Examples
///
/// ```
/// use brazilian_utils::municipality::list;
///
/// let df = list(Some("DF"));
/// assert_eq!(df.len(), 1);
/// assert_eq!(df[0].name, "Brasília");
///
/// assert_eq!(list(Some("ZZ")), Vec::new());
/// ```
pub fn list(state_code: Option<&str>) -> Vec<Municipality> {
    let mut result: Vec<Municipality> = match state_code {
        None => entries().clone(),
        Some(code) => {
            let code = mask::trim(code).to_uppercase();
            entries()
                .iter()
                .filter(|m| m.state_code == code)
                .cloned()
                .collect()
        }
    };
    result.sort_by_cached_key(|m| {
        let state_name = state::get_name_by_code(&m.state_code).unwrap_or_default();
        // An accent only counts between two names that are otherwise the same.
        (
            collation_key(&m.name),
            m.name.clone(),
            collation_key(&state_name),
        )
    });
    result
}

/// Normalizes a name for a loose match: accents, case and the amount of
/// whitespace are ignored, and `’`, `‘`, `´` and `` ` `` are read as `'`.
fn match_key(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .split(mask::is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['’', '‘', '´', '`'], "'")
        .to_uppercase()
}

/// IBGE codes indexed by state and by [`match_key`] of the name.
fn code_by_name() -> &'static HashMap<(String, String), String> {
    static CODE_BY_NAME: OnceLock<HashMap<(String, String), String>> = OnceLock::new();
    CODE_BY_NAME.get_or_init(|| {
        entries()
            .iter()
            .map(|m| ((m.state_code.clone(), match_key(&m.name)), m.code.clone()))
            .collect()
    })
}

/// Municipalities indexed by DDD, in the order of the data file (the pt-BR
/// collation).
fn by_area_code() -> &'static HashMap<u32, Vec<&'static Municipality>> {
    static BY_AREA_CODE: OnceLock<HashMap<u32, Vec<&'static Municipality>>> = OnceLock::new();
    BY_AREA_CODE.get_or_init(|| {
        let mut index: HashMap<u32, Vec<&'static Municipality>> = HashMap::new();
        for m in entries() {
            if let Some(area_code) = area_code::get_by_municipality_code(&m.code) {
                index.entry(area_code).or_default().push(m);
            }
        }
        index
    })
}

/// Returns the 7-digit IBGE code of a municipality, from its name and state.
///
/// The name ignores accents, case, extra whitespace and which apostrophe it
/// has (`d'Oeste` or `d’Oeste`). The state is required because municipalities
/// of different states share names. The lookup is offline.
///
/// # Arguments
///
/// * `municipality_name` - The name of the municipality.
/// * `state_code` - The state (UF); case and surrounding whitespace are
///   ignored.
///
/// # Returns
///
/// The IBGE code, or `None` when the state does not exist or has no
/// municipality with that name.
///
/// # Examples
///
/// ```
/// use brazilian_utils::municipality::get_code_by_name;
///
/// assert_eq!(get_code_by_name("São Paulo", "SP"), Some("3550308".to_string()));
/// assert_eq!(get_code_by_name("bom jesus", "pi"), Some("2201903".to_string()));
/// assert_eq!(get_code_by_name("Bom Jesus", "SP"), None);
/// ```
pub fn get_code_by_name(municipality_name: &str, state_code: &str) -> Option<String> {
    let key = (
        mask::trim(state_code).to_uppercase(),
        match_key(municipality_name),
    );
    code_by_name().get(&key).cloned()
}

/// Returns the municipalities that dial a DDD (area code).
///
/// The municipalities of the state the DDD is seated in come first, then
/// those of the other states it serves; inside each state they are sorted by
/// name (pt-BR collation).
///
/// # Arguments
///
/// * `area_code` - The DDD, with or without mask symbols.
///
/// # Returns
///
/// The municipalities, or an empty list when the DDD is not in use.
///
/// # Examples
///
/// ```
/// use brazilian_utils::municipality::list_by_area_code;
///
/// let municipalities = list_by_area_code("(61)");
/// assert_eq!(municipalities[0].name, "Brasília");
/// assert_eq!(municipalities[1].state_code, "GO");
///
/// assert_eq!(list_by_area_code("20"), Vec::new());
/// ```
pub fn list_by_area_code(area_code: &str) -> Vec<Municipality> {
    let digits: String = area_code.chars().filter(|c| c.is_ascii_digit()).collect();
    let info = match digits.parse().ok().and_then(area_code::get_info) {
        Some(info) => info,
        None => return Vec::new(),
    };
    let municipalities = match by_area_code().get(&info.area_code) {
        Some(municipalities) => municipalities,
        None => return Vec::new(),
    };

    info.state_codes
        .iter()
        .flat_map(|state| {
            municipalities
                .iter()
                .filter(move |m| &m.state_code == state)
        })
        .map(|m| (*m).clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_breaks_ties_like_javascript() {
        let list = list(None);
        let states_of = |name: &str| -> Vec<&str> {
            list.iter()
                .filter(|m| m.name == name)
                .map(|m| m.state_code.as_str())
                .collect()
        };
        assert_eq!(states_of("Alto Alegre"), ["RS", "RR", "SP"]);

        let position = |name: &str| list.iter().position(|m| m.name == name).unwrap();
        assert!(position("Goiana") < position("Goianá"));
        assert_eq!(get_code_by_name("sao paulo\u{85}", "SP"), None);
    }

    #[test]
    fn test_get_by_code() {
        let sp = get_by_code("3550308").unwrap();
        assert_eq!(sp.name, "São Paulo");
        assert_eq!(sp.state_code, "SP");

        assert_eq!(get_by_code("355-030-8"), Some(sp.clone()));

        let mt = get_by_code("5101837").unwrap();
        assert_eq!(mt.name, "Boa Esperança do Norte");
        assert_eq!(mt.state_code, "MT");

        assert_eq!(get_by_code("0000000"), None);
        assert_eq!(get_by_code("123"), None);
        assert_eq!(get_by_code("12345678"), None);
        assert_eq!(get_by_code(""), None);
    }

    #[test]
    fn test_list() {
        let df = list(Some("DF"));
        assert_eq!(df.len(), 1);
        assert_eq!(df[0].name, "Brasília");

        assert_eq!(list(Some("ZZ")), Vec::new());

        let all = list(None);
        assert!(all.len() > 5000);
    }

    #[test]
    fn test_renamed_municipality() {
        let name = "Ribeirãozinho do Maranhão";
        assert_eq!(get_by_code("2104552").unwrap().name, name);
        assert_eq!(get_code_by_name(name, "MA"), Some("2104552".to_string()));
        assert_eq!(get_code_by_name("Governador Edison Lobão", "MA"), None);
    }

    #[test]
    fn test_get_code_by_name_apostrophe() {
        for apostrophe in ["'", "’", "‘", "´", "`"] {
            let name = format!("Santa Bárbara d{apostrophe}Oeste");
            assert_eq!(get_code_by_name(&name, "SP"), Some("3545803".to_string()));
        }
    }

    #[test]
    fn test_get_code_by_name_contract_cases() {
        let cases: Vec<(&str, &str, _)> = vec![
            ("Conceição do Coité", "Ba", Some("2908408".to_string())),
            ("conceicao do coite", "BA", Some("2908408".to_string())),
            ("CONCEIÇÃO DO COITÉ", "BA", Some("2908408".to_string())),
            ("São Paulo", "SP", Some("3550308".to_string())),
            ("sao paulo", "sp", Some("3550308".to_string())),
            ("  sao  paulo ", "SP", Some("3550308".to_string())),
            ("sao\tpaulo", "SP", Some("3550308".to_string())),
            ("saopaulo", "SP", None),
            ("Ceara-Mirim", "RN", Some("2402600".to_string())),
            ("Paßos", "MG", Some("3147907".to_string())),
            ("São Paulo", " Sp ", Some("3550308".to_string())),
            ("Bom Jesus", "PI", Some("2201903".to_string())),
            ("Bom Jesus", "RS", Some("4302303".to_string())),
            ("São Paulo", "RJ", None),
            ("Município Inexistente", "RS", None),
            ("São Paulo", "XX", None),
            ("São Paulo", "", None),
            ("São Paulo", "SPX", None),
            ("", "SP", None),
            ("   ", "SP", None),
        ];
        for (name, state, expected) in cases {
            assert_eq!(
                get_code_by_name(name, state),
                expected,
                "{name:?} {state:?}"
            );
        }
    }

    #[test]
    fn test_list_by_area_code_contract_cases() {
        let cases: Vec<(&str, Vec<&str>)> = vec![
            (
                "(61)",
                vec![
                    "5300108", "5200258", "5204003", "5205497", "5206206", "5208004", "5212501",
                    "5215231", "5215603", "5217609", "5219753", "5221858", "5222203",
                ],
            ),
            (
                "68",
                vec![
                    "1200013", "1200054", "1200104", "1200138", "1200179", "1200203", "1200252",
                    "1200302", "1200328", "1200336", "1200344", "1200351", "1200385", "1200807",
                    "1200393", "1200401", "1200427", "1200435", "1200500", "1200450", "1200609",
                    "1200708",
                ],
            ),
            ("20", vec![]),
            (
                "95",
                vec![
                    "1400050", "1400027", "1400100", "1400159", "1400175", "1400209", "1400233",
                    "1400282", "1400308", "1400407", "1400456", "1400472", "1400506", "1400605",
                    "1400704",
                ],
            ),
            (
                "(0xx95)",
                vec![
                    "1400050", "1400027", "1400100", "1400159", "1400175", "1400209", "1400233",
                    "1400282", "1400308", "1400407", "1400456", "1400472", "1400506", "1400605",
                    "1400704",
                ],
            ),
            ("", vec![]),
            ("DDD", vec![]),
        ];
        for (value, expected) in cases {
            let result = list_by_area_code(value);
            assert_eq!(
                result.iter().map(|m| m.code.as_str()).collect::<Vec<_>>(),
                expected,
                "{value:?}"
            );
        }
    }

    #[test]
    fn test_every_municipality_is_found_by_name() {
        for m in entries() {
            assert_eq!(
                get_code_by_name(&m.name, &m.state_code).as_ref(),
                Some(&m.code),
                "{m:?}"
            );
        }
    }

    #[test]
    fn test_area_codes_list_every_municipality_once() {
        let mut codes: Vec<String> = (11..=99)
            .flat_map(|area_code: u32| list_by_area_code(&area_code.to_string()))
            .map(|m| m.code)
            .collect();
        codes.sort();
        let mut expected: Vec<String> = entries().iter().map(|m| m.code.clone()).collect();
        expected.sort();
        assert_eq!(codes, expected);
    }

    #[test]
    fn test_list_ignores_case_and_spaces() {
        assert_eq!(list(Some(" ac ")), list(Some("AC")));
        assert_eq!(list(Some("ac")).len(), 22);
        assert!(list(Some("")).is_empty());
    }
}
