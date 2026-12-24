/// Brazilian state (UF) utilities.
///
/// Data source: IBGE Localidades API and the IANA tz database; see
/// `src/data/states.json` for provenance.
use crate::mask;
use crate::municipality::{self, Municipality};
use serde::Deserialize;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// A Brazilian state, as returned by [`list`] and the lookup functions.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct State {
    pub code: String,
    pub name: String,
    #[serde(rename = "regionCode")]
    pub region_code: String,
    #[serde(rename = "regionName")]
    pub region_name: String,
    #[serde(rename = "ibgeCode")]
    pub ibge_code: u32,
}

#[derive(Debug, Deserialize)]
struct StateEntry {
    #[serde(flatten)]
    state: State,
    timezone: String,
}

#[derive(Debug, Deserialize)]
struct StateFile {
    data: Vec<StateEntry>,
}

fn entries() -> &'static Vec<StateEntry> {
    static ENTRIES: OnceLock<Vec<StateEntry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/states.json");
        let parsed: StateFile =
            serde_json::from_str(JSON_DATA).expect("Failed to parse states.json");
        parsed.data
    })
}

/// Normalizes a string for a loose match: removes accents, lower-cases,
/// trims and collapses internal whitespace.
fn normalize(value: &str) -> String {
    let no_accents: String = value
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    no_accents
        .to_lowercase()
        .split(mask::is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns the state whose 2-digit IBGE code (`cUF`) matches `code`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_by_ibge_code;
///
/// let sp = get_by_ibge_code(35).unwrap();
/// assert_eq!(sp.code, "SP");
///
/// assert_eq!(get_by_ibge_code(0), None);
/// ```
pub fn get_by_ibge_code(code: u32) -> Option<State> {
    entries()
        .iter()
        .map(|e| &e.state)
        .find(|s| s.ibge_code == code)
        .cloned()
}

/// Like [`get_by_ibge_code`], for a code written as text; only its digits
/// count.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_by_ibge_code_str;
///
/// assert_eq!(get_by_ibge_code_str("35").unwrap().code, "SP");
/// assert_eq!(get_by_ibge_code_str("abc"), None);
/// ```
pub fn get_by_ibge_code_str(code: &str) -> Option<State> {
    let digits: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    get_by_ibge_code(digits.parse().ok()?)
}

/// Returns the two-letter code (sigla) of a state from its full name.
///
/// The match ignores accents, case and surrounding whitespace; internal
/// whitespace collapses into one space.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_code_by_name;
///
/// assert_eq!(get_code_by_name("São Paulo"), Some("SP".to_string()));
/// assert_eq!(get_code_by_name("sao paulo"), Some("SP".to_string()));
/// assert_eq!(get_code_by_name("Neverland"), None);
/// ```
pub fn get_code_by_name(name: &str) -> Option<String> {
    let target = normalize(name);
    entries()
        .iter()
        .map(|e| &e.state)
        .find(|s| normalize(&s.name) == target)
        .map(|s| s.code.clone())
}

/// Returns the full name of a state from its two-letter code (sigla).
///
/// The match ignores case and surrounding whitespace.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_name_by_code;
///
/// assert_eq!(get_name_by_code("sp"), Some("São Paulo".to_string()));
/// assert_eq!(get_name_by_code("ZZ"), None);
/// ```
pub fn get_name_by_code(code: &str) -> Option<String> {
    let target = mask::trim(code).to_uppercase();
    entries()
        .iter()
        .map(|e| &e.state)
        .find(|s| s.code == target)
        .map(|s| s.name.clone())
}

/// Returns the IANA time zone (tzdata zone) of a state: the zone of its
/// capital.
///
/// The match ignores case and surrounding whitespace.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_timezone;
///
/// assert_eq!(get_timezone("SP"), Some("America/Sao_Paulo".to_string()));
/// assert_eq!(get_timezone("AM"), Some("America/Manaus".to_string()));
/// assert_eq!(get_timezone("ZZ"), None);
/// ```
pub fn get_timezone(state_code: &str) -> Option<String> {
    let target = mask::trim(state_code).to_uppercase();
    entries()
        .iter()
        .find(|e| e.state.code == target)
        .map(|e| e.timezone.clone())
}

/// Returns the 27 Brazilian federative units, sorted by name (pt-BR
/// collation).
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::list;
///
/// let states = list();
/// assert_eq!(states.len(), 27);
/// assert_eq!(states[0].code, "AC");
/// ```
pub fn list() -> Vec<State> {
    let mut all: Vec<State> = entries().iter().map(|e| e.state.clone()).collect();
    all.sort_by_key(|a| normalize(&a.name));
    all
}

/// The Grandes Regiões of the IBGE: code, name and IBGE identifier.
const REGIONS: &[(&str, &str, u32)] = &[
    ("N", "Norte", 1),
    ("NE", "Nordeste", 2),
    ("SE", "Sudeste", 3),
    ("S", "Sul", 4),
    ("CO", "Centro-Oeste", 5),
];

/// A Brazilian region, as returned by [`get_regions`].
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub code: String,
    pub name: String,
    pub ibge_code: u32,
}

/// Returns the five Grandes Regiões of the IBGE, sorted by their IBGE
/// identifier.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_regions;
///
/// let regions = get_regions();
/// assert_eq!(regions.len(), 5);
/// assert_eq!(regions[0].name, "Norte");
/// ```
pub fn get_regions() -> Vec<Region> {
    REGIONS
        .iter()
        .map(|&(code, name, ibge_code)| Region {
            code: code.to_string(),
            name: name.to_string(),
            ibge_code,
        })
        .collect()
}

/// Returns the states of a region (`N`, `NE`, `SE`, `S` or `CO`), sorted by
/// name.
///
/// The match ignores case and surrounding whitespace; an unknown code returns
/// an empty list.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::list_by_region;
///
/// let south = list_by_region("s");
/// assert_eq!(south.len(), 3);
/// assert_eq!(south[0].code, "PR");
///
/// assert_eq!(list_by_region("Norte"), Vec::new());
/// ```
pub fn list_by_region(region_code: &str) -> Vec<State> {
    let target = mask::trim(region_code).to_uppercase();
    list()
        .into_iter()
        .filter(|s| s.region_code == target)
        .collect()
}

/// IBGE code of the capital of each state.
const CAPITALS: &[(&str, &str)] = &[
    ("AC", "1200401"),
    ("AL", "2704302"),
    ("AM", "1302603"),
    ("AP", "1600303"),
    ("BA", "2927408"),
    ("CE", "2304400"),
    ("DF", "5300108"),
    ("ES", "3205309"),
    ("GO", "5208707"),
    ("MA", "2111300"),
    ("MG", "3106200"),
    ("MS", "5002704"),
    ("MT", "5103403"),
    ("PA", "1501402"),
    ("PB", "2507507"),
    ("PE", "2611606"),
    ("PI", "2211001"),
    ("PR", "4106902"),
    ("RJ", "3304557"),
    ("RN", "2408102"),
    ("RO", "1100205"),
    ("RR", "1400100"),
    ("RS", "4314902"),
    ("SC", "4205407"),
    ("SE", "2800308"),
    ("SP", "3550308"),
    ("TO", "1721000"),
];

/// Returns the capital of a state from its two-letter code (sigla).
///
/// The match ignores case and surrounding whitespace. The capital of the
/// Distrito Federal is Brasília.
///
/// # Examples
///
/// ```
/// use brazilian_utils::state::get_capital;
///
/// let capital = get_capital("to").unwrap();
/// assert_eq!(capital.name, "Palmas");
/// assert_eq!(capital.code, "1721000");
///
/// assert_eq!(get_capital("ZZ"), None);
/// ```
pub fn get_capital(state_code: &str) -> Option<Municipality> {
    let target = mask::trim(state_code).to_uppercase();
    CAPITALS
        .iter()
        .find(|(state, _)| *state == target)
        .and_then(|(_, code)| municipality::get_by_code(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_by_ibge_code() {
        let sp = get_by_ibge_code(35).unwrap();
        assert_eq!(sp.code, "SP");
        assert_eq!(sp.region_code, "SE");

        let df = get_by_ibge_code(53).unwrap();
        assert_eq!(df.code, "DF");

        assert_eq!(get_by_ibge_code(0), None);
        assert_eq!(get_by_ibge_code(99), None);
    }

    #[test]
    fn test_get_code_by_name() {
        assert_eq!(get_code_by_name("São Paulo"), Some("SP".to_string()));
        assert_eq!(get_code_by_name("Sao Paulo"), Some("SP".to_string()));
        assert_eq!(get_code_by_name("sao paulo"), Some("SP".to_string()));
        assert_eq!(get_code_by_name("  São Paulo  "), Some("SP".to_string()));
        assert_eq!(
            get_code_by_name("Rio Grande do Norte"),
            Some("RN".to_string())
        );
        assert_eq!(get_code_by_name("Distrito Federal"), Some("DF".to_string()));
        assert_eq!(get_code_by_name("Neverland"), None);
        assert_eq!(get_code_by_name(""), None);
    }

    #[test]
    fn test_get_name_by_code() {
        assert_eq!(get_name_by_code("SP"), Some("São Paulo".to_string()));
        assert_eq!(get_name_by_code("sp"), Some("São Paulo".to_string()));
        assert_eq!(
            get_name_by_code("  RJ  "),
            Some("Rio de Janeiro".to_string())
        );
        assert_eq!(get_name_by_code("DF"), Some("Distrito Federal".to_string()));
        assert_eq!(get_name_by_code("ZZ"), None);
        assert_eq!(get_name_by_code(""), None);
    }

    #[test]
    fn test_get_timezone() {
        assert_eq!(get_timezone("SP"), Some("America/Sao_Paulo".to_string()));
        assert_eq!(get_timezone("AM"), Some("America/Manaus".to_string()));
        assert_eq!(get_timezone("AC"), Some("America/Rio_Branco".to_string()));
        assert_eq!(get_timezone("BA"), Some("America/Bahia".to_string()));
        assert_eq!(get_timezone("sp"), Some("America/Sao_Paulo".to_string()));
        assert_eq!(
            get_timezone("  SP  "),
            Some("America/Sao_Paulo".to_string())
        );
        assert_eq!(get_timezone("ZZ"), None);
        assert_eq!(get_timezone(""), None);
    }

    #[test]
    fn test_list() {
        let states = list();
        assert_eq!(states.len(), 27);

        let expected_order = [
            "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA",
            "PB", "PR", "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
        ];
        let actual: Vec<&str> = states.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(actual, expected_order);
    }

    #[test]
    fn test_get_capital_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("SP", Some(("3550308", "São Paulo", "SP"))),
            ("to", Some(("1721000", "Palmas", "TO"))),
            ("ZZ", None),
            ("TO", Some(("1721000", "Palmas", "TO"))),
            ("RR", Some(("1400100", "Boa Vista", "RR"))),
            ("DF", Some(("5300108", "Brasília", "DF"))),
            (" mg ", Some(("3106200", "Belo Horizonte", "MG"))),
            ("rj", Some(("3304557", "Rio de Janeiro", "RJ"))),
            ("PE", Some(("2611606", "Recife", "PE"))),
            ("", None),
            ("   ", None),
            ("__proto__", None),
            ("S P", None),
            ("SPX", None),
        ];
        for (value, expected) in cases {
            let result = get_capital(value);
            assert_eq!(
                result
                    .as_ref()
                    .map(|m| (m.code.as_str(), m.name.as_str(), m.state_code.as_str())),
                expected,
                "{value:?}"
            );
        }
    }

    #[test]
    fn test_list_by_region_contract_cases() {
        let cases: Vec<(&str, Vec<&str>)> = vec![
            ("co", vec!["DF", "GO", "MT", "MS"]),
            ("X", vec![]),
            ("N", vec!["AC", "AP", "AM", "PA", "RO", "RR", "TO"]),
            (
                "NE",
                vec!["AL", "BA", "CE", "MA", "PB", "PE", "PI", "RN", "SE"],
            ),
            ("SE", vec!["ES", "MG", "RJ", "SP"]),
            ("S", vec!["PR", "RS", "SC"]),
            ("CO", vec!["DF", "GO", "MT", "MS"]),
            (" co ", vec!["DF", "GO", "MT", "MS"]),
            ("s", vec!["PR", "RS", "SC"]),
            ("", vec![]),
            ("Norte", vec![]),
            ("C O", vec![]),
            ("constructor", vec![]),
        ];
        for (value, expected) in cases {
            let result = list_by_region(value);
            assert_eq!(
                result.iter().map(|s| s.code.as_str()).collect::<Vec<_>>(),
                expected,
                "{value:?}"
            );
        }
    }

    #[test]
    fn test_get_regions() {
        let regions = get_regions();
        let actual: Vec<(&str, &str, u32)> = regions
            .iter()
            .map(|r| (r.code.as_str(), r.name.as_str(), r.ibge_code))
            .collect();
        assert_eq!(actual, REGIONS);
        assert_eq!(
            REGIONS
                .iter()
                .map(|(code, _, _)| list_by_region(code).len())
                .sum::<usize>(),
            27
        );
    }

    #[test]
    fn test_get_by_ibge_code_str() {
        assert_eq!(get_by_ibge_code_str("35"), get_by_ibge_code(35));
        assert_eq!(get_by_ibge_code_str(" 53 "), get_by_ibge_code(53));
        for value in ["", "abc", "99", "99999999999999999999"] {
            assert_eq!(get_by_ibge_code_str(value), None, "{}", value);
        }
    }
}
