use crate::mask;
use crate::state::{self, State};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt;

pub use crate::cep_lookup::{
    get_address_info, get_info_by_address, AddressInfo, CepAddressInfo, GetAddressInfoError,
    GetAddressInfoOptions, GetInfoByAddressError, GetInfoByAddressParams,
};

// TYPES
// ======

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Address {
    pub cep: String,
    pub logradouro: String,
    pub complemento: String,
    pub bairro: String,
    pub localidade: String,
    pub uf: String,
    pub ibge: String,
    #[serde(default)]
    pub gia: String,
    pub ddd: String,
    pub siafi: String,
}

// ERRORS
// ======

#[derive(Debug)]
pub struct InvalidCEP {
    pub cep: String,
}

impl fmt::Display for InvalidCEP {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "CEP '{}' is invalid.", self.cep)
    }
}

impl Error for InvalidCEP {}

#[derive(Debug)]
pub struct CEPNotFound {
    pub message: String,
}

impl fmt::Display for CEPNotFound {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for CEPNotFound {}

// FORMATTING
// ==========

/// Removes specific symbols from a given CEP (Postal Code).
///
/// This function takes a CEP (Postal Code) as input and removes all occurrences
/// of the '.' and '-' characters from it.
///
/// # Arguments
///
/// * `dirty` - The input CEP (Postal Code) containing symbols to be removed.
///
/// # Returns
///
/// A new string with the specified symbols removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::remove_symbols;
///
/// assert_eq!(remove_symbols("123-45.678.9"), "123456789");
/// assert_eq!(remove_symbols("abc.xyz"), "abcxyz");
/// ```
#[deprecated(note = "use `parse`")]
pub fn remove_symbols(dirty: &str) -> String {
    dirty.chars().filter(|c| *c != '.' && *c != '-').collect()
}

/// Removes CEP formatting and keeps only digits, capped to 8 digits.
///
/// # Arguments
///
/// * `value` - A CEP string that may contain formatting symbols.
///
/// # Returns
///
/// A string with only the digits of `value`, capped to 8 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::parse;
///
/// assert_eq!(parse("01310-200"), "01310200");
/// assert_eq!(parse(""), "");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(8)
        .collect()
}

/// Formats a Brazilian CEP (Postal Code) into a standard format.
///
/// This function takes a CEP (Postal Code) as input and, if it is a valid
/// 8-digit CEP, formats it into the standard "12345-678" format.
///
/// See [`format()`] to format without validating, or with options.
///
/// # Arguments
///
/// * `cep` - The input CEP (Postal Code) to be formatted.
///
/// # Returns
///
/// The formatted CEP in the "12345-678" format if it's valid, None if it's not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::format_cep;
///
/// assert_eq!(format_cep("12345678"), Some("12345-678".to_string()));
/// assert_eq!(format_cep("12345"), None);
/// ```
#[deprecated(note = "use `format`")]
pub fn format_cep(cep: &str) -> Option<String> {
    if cep.len() == 8 && cep.bytes().all(|b| b.is_ascii_digit()) {
        Some(format!("{}-{}", &cep[0..5], &cep[5..8]))
    } else {
        None
    }
}

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatCepOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a CEP with the mask `00000-000`, as far as the digits go.
///
/// Only the structure changes: unlike [`format_cep`], it does not validate the
/// value (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::{format, FormatCepOptions};
///
/// assert_eq!(format("01310200", None), "01310-200");
/// assert_eq!(format("1310200", None), "13102-00");
/// assert_eq!(format("", None), "");
///
/// let options = FormatCepOptions { pad: Some(true) };
/// assert_eq!(format("1310200", Some(options)), "01310-200");
/// ```
pub fn format(value: &str, options: Option<FormatCepOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "00000-000", pad)
}

// OPERATIONS
// ==========

/// Checks if a CEP (Postal Code) is valid.
///
/// To be considered valid, the input must have exactly 8 digits. White space,
/// `.`, `-` and `/` are ignored.
/// This function does not verify if the CEP is a real postal code; it only
/// validates the format of the string.
///
/// # Arguments
///
/// * `cep` - The string containing the CEP to be checked.
///
/// # Returns
///
/// `true` if the CEP is valid (8 digits), `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::is_valid;
///
/// assert_eq!(is_valid("12345678"), true);
/// assert_eq!(is_valid("12345"), false);
/// assert_eq!(is_valid("abcdefgh"), false);
/// ```
///
/// # Source
///
/// <https://en.wikipedia.org/wiki/Código_de_Endereçamento_Postal>
pub fn is_valid(cep: &str) -> bool {
    let digits = mask::strip_separators(cep);
    digits.len() == 8 && digits.bytes().all(|b| b.is_ascii_digit())
}

/// Generates a random 8-digit CEP (Postal Code) number as a string, inside the
/// range of one of the states.
///
/// # Returns
///
/// A randomly generated 8-digit CEP string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::{generate, is_valid};
///
/// let cep = generate();
/// assert_eq!(cep.len(), 8);
/// assert!(is_valid(&cep));
/// ```
pub fn generate() -> String {
    let total: u32 = STATE_RANGES
        .iter()
        .map(|(_, start, end)| end - start + 1)
        .sum();
    let mut offset = rand::thread_rng().gen_range(0..total);
    for (_, start, end) in STATE_RANGES {
        let size = end - start + 1;
        if offset < size {
            return format!("{:08}", start + offset);
        }
        offset -= size;
    }
    unreachable!("the offset is inside one of the ranges")
}

// API FUNCTIONS
// =============

/// Options for [`get_address_from_cep`].
#[derive(Debug, Clone, Copy, Default)]
pub struct GetAddressInfoByCepOptions {
    /// Whether to raise exceptions when the CEP is invalid or not found.
    pub raise_exceptions: bool,
}

/// Fetches address information from a given CEP (Postal Code) using the ViaCEP API.
///
/// # Arguments
///
/// * `cep` - The CEP (Postal Code) to be used in the search.
/// * `options` - Optionally sets `raise_exceptions`; defaults to `false`.
///
/// # Returns
///
/// An `Address` struct containing the address information if the CEP is found,
/// `None` otherwise.
///
/// # Errors
///
/// * `InvalidCEP` - When the input CEP is invalid and `raise_exceptions` is `true`.
/// * `CEPNotFound` - When the input CEP is not found and `raise_exceptions` is `true`.
///
/// # Examples
///
/// ```no_run
/// use brazilian_utils::cep::get_address_from_cep;
///
/// match get_address_from_cep("01310200", None) {
///     Ok(Some(address)) => println!("CEP: {}", address.cep),
///     Ok(None) => println!("CEP not found"),
///     Err(e) => eprintln!("Error: {}", e),
/// }
/// ```
///
/// # Reference
///
/// <https://viacep.com.br/>
#[deprecated(note = "use `get_address_info`")]
pub fn get_address_from_cep(
    cep: &str,
    options: Option<GetAddressInfoByCepOptions>,
) -> Result<Option<Address>, Box<dyn Error>> {
    let raise_exceptions = options.unwrap_or_default().raise_exceptions;
    let base_api_url = "https://viacep.com.br/ws/{}/json/";

    let clean_cep = mask::strip_separators(cep);
    let cep_is_valid = is_valid(&clean_cep);

    if !cep_is_valid {
        if raise_exceptions {
            return Err(Box::new(InvalidCEP {
                cep: cep.to_string(),
            }));
        }
        return Ok(None);
    }

    let url = base_api_url.replace("{}", &clean_cep);

    match reqwest::blocking::get(&url) {
        Ok(response) => {
            let json: serde_json::Value = response.json()?;

            if json.get("erro").is_some() {
                if raise_exceptions {
                    return Err(Box::new(CEPNotFound {
                        message: cep.to_string(),
                    }));
                }
                return Ok(None);
            }

            let address: Address = serde_json::from_value(json)?;
            Ok(Some(address))
        }
        Err(_e) => {
            if raise_exceptions {
                return Err(Box::new(CEPNotFound {
                    message: cep.to_string(),
                }));
            }
            Ok(None)
        }
    }
}

/// Parameters for [`get_cep_information_from_address`].
#[derive(Debug, Clone, Default)]
pub struct GetCepInfoByAddressParams {
    /// The two-letter abbreviation of the Brazilian state.
    pub federal_unit: String,
    /// The name of the city.
    pub city: String,
    /// The name (or substring) of the street.
    pub street: String,
    /// Whether to raise exceptions when the address is invalid or not found.
    pub raise_exceptions: bool,
}

/// Fetches CEP (Postal Code) options from a given address using the ViaCEP API.
///
/// # Arguments
///
/// * `params` - The federal unit, city, street and `raise_exceptions` flag to search with.
///
/// # Returns
///
/// A list of `Address` structs containing the address information if the address is found,
/// `None` otherwise.
///
/// # Errors
///
/// * `ValueError` - When the input UF is invalid and `raise_exceptions` is `true`.
/// * `CEPNotFound` - When the input address is not found and `raise_exceptions` is `true`.
///
/// # Examples
///
/// ```no_run
/// use brazilian_utils::cep::{get_cep_information_from_address, GetCepInfoByAddressParams};
///
/// let params = GetCepInfoByAddressParams {
///     federal_unit: "SP".to_string(),
///     city: "São Paulo".to_string(),
///     street: "Avenida Paulista".to_string(),
///     raise_exceptions: false,
/// };
///
/// match get_cep_information_from_address(params) {
///     Ok(Some(addresses)) => {
///         for addr in addresses {
///             println!("CEP: {}", addr.cep);
///         }
///     }
///     Ok(None) => println!("Address not found"),
///     Err(e) => eprintln!("Error: {}", e),
/// }
/// ```
///
/// # Reference
///
/// <https://viacep.com.br/>
#[deprecated(note = "use `get_info_by_address`")]
pub fn get_cep_information_from_address(
    params: GetCepInfoByAddressParams,
) -> Result<Option<Vec<Address>>, Box<dyn Error>> {
    let GetCepInfoByAddressParams {
        federal_unit,
        city,
        street,
        raise_exceptions,
    } = params;

    // Valid Brazilian state abbreviations
    const VALID_UFS: &[&str] = &[
        "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA", "PB",
        "PR", "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
    ];

    let federal_unit_upper = federal_unit.to_uppercase();

    if !VALID_UFS.contains(&federal_unit_upper.as_str()) {
        if raise_exceptions {
            return Err(format!("Invalid UF: {}", federal_unit).into());
        }
        return Ok(None);
    }

    let url = build_address_search_url(&federal_unit_upper, &city, &street);

    match reqwest::blocking::get(&url) {
        Ok(response) => {
            let addresses: Vec<Address> = response.json()?;

            if addresses.is_empty() {
                if raise_exceptions {
                    return Err(Box::new(CEPNotFound {
                        message: format!("{} - {} - {}", federal_unit, city, street),
                    }));
                }
                return Ok(None);
            }

            Ok(Some(addresses))
        }
        Err(_e) => {
            if raise_exceptions {
                return Err(Box::new(CEPNotFound {
                    message: format!("{} - {} - {}", federal_unit, city, street),
                }));
            }
            Ok(None)
        }
    }
}

// HELPER FUNCTIONS
// ================

/// Builds the ViaCEP "search by address" URL.
///
/// Built with `format!` on purpose: chaining `str::replace("{}", ...)` per
/// placeholder is wrong here, because `replace` substitutes *every*
/// occurrence on its first call — the UF would fill all three placeholders
/// and the request would go to `/ws/{uf}/{uf}/{uf}/json/` instead of
/// `/ws/{uf}/{city}/{street}/json/`.
fn build_address_search_url(uf: &str, city: &str, street: &str) -> String {
    format!(
        "https://viacep.com.br/ws/{}/{}/{}/json/",
        uf,
        normalize_string(city),
        normalize_string(street)
    )
}

/// Normalizes a string by removing accents and replacing spaces with %20
fn normalize_string(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;

    s.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect::<String>()
        .replace(" ", "%20")
}

/// CEP ranges the Correios assign to each state, as `(state, start, end)`.
///
/// Source: Correios, "Busca Faixa de CEP"
/// (<https://buscacepinter.correios.com.br/app/faixa_cep_uf_localidade/index.php>).
const STATE_RANGES: &[(&str, u32, u32)] = &[
    ("SP", 1_000_000, 19_999_999),
    ("RJ", 20_000_000, 28_999_999),
    ("ES", 29_000_000, 29_999_999),
    ("MG", 30_000_000, 39_999_999),
    ("BA", 40_000_000, 48_999_999),
    ("SE", 49_000_000, 49_999_999),
    ("PE", 50_000_000, 56_999_999),
    ("AL", 57_000_000, 57_999_999),
    ("PB", 58_000_000, 58_999_999),
    ("RN", 59_000_000, 59_999_999),
    ("CE", 60_000_000, 63_999_999),
    ("PI", 64_000_000, 64_999_999),
    ("MA", 65_000_000, 65_999_999),
    ("PA", 66_000_000, 68_899_999),
    ("AP", 68_900_000, 68_999_999),
    ("AM", 69_000_000, 69_299_999),
    ("RR", 69_300_000, 69_399_999),
    ("AM", 69_400_000, 69_899_999),
    ("AC", 69_900_000, 69_999_999),
    ("DF", 70_000_000, 72_799_999),
    ("GO", 72_800_000, 72_999_999),
    ("DF", 73_000_000, 73_699_999),
    ("GO", 73_700_000, 76_799_999),
    ("RO", 76_800_000, 76_999_999),
    ("TO", 77_000_000, 77_999_999),
    ("MT", 78_000_000, 78_899_999),
    ("MS", 79_000_000, 79_999_999),
    ("PR", 80_000_000, 87_999_999),
    ("SC", 88_000_000, 89_999_999),
    ("RS", 90_000_000, 99_999_999),
];

/// Returns the state that owns the CEP range a CEP falls in. The lookup is
/// offline.
///
/// A range is the block assigned to a state: it does not mean that the CEP is
/// in use.
///
/// # Arguments
///
/// * `cep` - The CEP, with or without its mask: unlike [`is_valid`], spaces,
///   dots, hyphens and slashes are ignored.
///
/// # Returns
///
/// The state, or `None` when `cep` does not have 8 digits or is outside every
/// range.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cep::get_state;
///
/// assert_eq!(get_state("01310-100").unwrap().code, "SP");
/// assert_eq!(get_state("72800000").unwrap().code, "GO");
/// assert_eq!(get_state("00000000"), None);
/// ```
pub fn get_state(cep: &str) -> Option<State> {
    if !is_valid(cep) {
        return None;
    }
    let number: u32 = mask::only_digits(cep).parse().ok()?;
    let (code, _, _) = STATE_RANGES
        .iter()
        .find(|(_, start, end)| (*start..=*end).contains(&number))?;
    state::list().into_iter().find(|s| s.code == *code)
}

#[cfg(test)]
#[allow(deprecated)] // the old names still work
mod tests {
    use super::*;

    #[test]
    fn test_remove_symbols() {
        assert_eq!(remove_symbols("00000000"), "00000000");
        assert_eq!(remove_symbols("01310-200"), "01310200");
        assert_eq!(remove_symbols("01..310.-200.-"), "01310200");
        assert_eq!(remove_symbols("abc01310200*!*&#"), "abc01310200*!*&#");
        assert_eq!(
            remove_symbols("ab.c1.--.3-102.-0-.0-.*.-!*&#"),
            "abc1310200*!*&#"
        );
        assert_eq!(remove_symbols("...---..."), "");
    }

    #[test]
    fn test_is_valid() {
        // When CEP's len is different of 8, returns False
        assert!(!is_valid("1"));
        assert!(!is_valid("12345"));
        assert!(!is_valid("123456789"));

        // When CEP does not contain only digits, returns False
        assert!(!is_valid("1234567-"));
        assert!(!is_valid("abcdefgh"));
        assert!(!is_valid("1234567a"));

        // When CEP is valid
        assert!(is_valid("99999999"));
        assert!(is_valid("88390000"));
        assert!(is_valid("01310200"));
        assert!(is_valid("12345678"));
        assert!(is_valid("00000000"));
    }

    #[test]
    fn test_format_cep() {
        // Valid CEPs should be formatted
        assert_eq!(format_cep("01310200"), Some("01310-200".to_string()));
        assert_eq!(format_cep("12345678"), Some("12345-678".to_string()));
        assert_eq!(format_cep("00000000"), Some("00000-000".to_string()));
        assert_eq!(format_cep("99999999"), Some("99999-999".to_string()));

        // Invalid CEPs should return None
        assert_eq!(format_cep("12345"), None);
        assert_eq!(format_cep("013102009"), None);
        assert_eq!(format_cep("abcdefgh"), None);
        assert_eq!(format_cep("1234567-"), None);
        assert_eq!(format_cep(""), None);
    }

    #[test]
    fn test_generate() {
        // Test that generate creates valid CEPs
        for _ in 0..1000 {
            let cep = generate();
            assert_eq!(cep.len(), 8);
            assert!(is_valid(&cep));
            assert!(cep.chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[test]
    fn test_build_address_search_url() {
        // Regression test: UF, city and street must each land in their own
        // placeholder, not have the UF overwrite all three.
        assert_eq!(
            build_address_search_url("SP", "São Paulo", "Avenida Paulista"),
            "https://viacep.com.br/ws/SP/Sao%20Paulo/Avenida%20Paulista/json/"
        );
        assert_eq!(
            build_address_search_url("RJ", "Rio de Janeiro", "Copacabana"),
            "https://viacep.com.br/ws/RJ/Rio%20de%20Janeiro/Copacabana/json/"
        );
    }

    #[test]
    fn test_normalize_string() {
        // Test accent removal
        assert_eq!(normalize_string("São Paulo"), "Sao%20Paulo");
        assert_eq!(normalize_string("Brasília"), "Brasilia");
        assert_eq!(normalize_string("Goiânia"), "Goiania");

        // Test space to %20 conversion
        assert_eq!(normalize_string("Belo Horizonte"), "Belo%20Horizonte");
        assert_eq!(normalize_string("Rio de Janeiro"), "Rio%20de%20Janeiro");

        // Test combined
        assert_eq!(normalize_string("João Pessoa"), "Joao%20Pessoa");
    }

    #[test]
    fn test_remove_symbols_empty() {
        assert_eq!(remove_symbols(""), "");
    }

    #[test]
    fn test_remove_symbols_only_symbols() {
        assert_eq!(remove_symbols(".-.-.-"), "");
        assert_eq!(remove_symbols("..."), "");
        assert_eq!(remove_symbols("---"), "");
    }

    #[test]
    fn test_is_valid_edge_cases() {
        // Empty string
        assert!(!is_valid(""));

        // Only zeros
        assert!(is_valid("00000000"));

        // Only nines
        assert!(is_valid("99999999"));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("01310-200"), "01310200");
        assert_eq!(parse("01310200"), "01310200");
        assert_eq!(parse(""), "");
        assert_eq!(parse("013102009999"), "01310200");
    }

    #[test]
    fn test_format_cep_with_cleaned_input() {
        // Even if input has symbols, format_cep expects clean input
        // So these should fail format validation
        assert_eq!(format_cep("01310-200"), None); // contains dash
    }

    #[test]
    fn test_get_state_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("01310-100", Some("SP")),
            ("72800-000", Some("GO")),
            ("78900-000", None),
            ("20040020", Some("RJ")),
            ("92.500-000", Some("RS")),
            ("70 040 010", Some("DF")),
            (" 01310-100 ", Some("SP")),
            ("69300-000", Some("RR")),
            ("69050000", Some("AM")),
            ("69650000", Some("AM")),
            ("72799999", Some("DF")),
            ("73350000", Some("DF")),
            ("72900000", Some("GO")),
            ("73700000", Some("GO")),
            ("74000000", Some("GO")),
            ("10000000", Some("SP")),
            ("01000000", Some("SP")),
            ("68899999", Some("PA")),
            ("68900000", Some("AP")),
            ("69900000", Some("AC")),
            ("76800000", Some("RO")),
            ("78899999", Some("MT")),
            ("79000000", Some("MS")),
            ("99999999", Some("RS")),
            ("00000000", None),
            ("00999999", None),
            ("78950000", None),
            ("78999999", None),
            ("12345", None),
            ("013101000", None),
            ("", None),
            ("abc01310100", None),
            ("01310-10a", None),
            ("CEP 01310-100", None),
            ("__proto__", None),
            ("1310100", None),
        ];
        for (value, expected) in cases {
            let result = get_state(value);
            assert_eq!(
                result.as_ref().map(|s| s.code.as_str()),
                expected,
                "{value:?}"
            );
        }
    }

    #[test]
    fn test_state_ranges_are_ordered_and_cover_every_state() {
        for pair in STATE_RANGES.windows(2) {
            assert!(pair[0].1 <= pair[0].2 && pair[0].2 < pair[1].1, "{pair:?}");
        }
        for (code, start, end) in STATE_RANGES {
            for cep in [start, end] {
                assert_eq!(get_state(&format!("{cep:08}")).unwrap().code, *code);
            }
        }
        for state in state::list() {
            assert!(STATE_RANGES.iter().any(|(code, _, _)| *code == state.code));
        }
    }

    #[test]
    fn test_format() {
        assert_eq!(format("01310200", None), "01310-200");
        assert_eq!(format("01310-200", None), "01310-200");
        assert_eq!(format("0131020099", None), "01310-200");
        assert_eq!(format("1310200", None), "13102-00");
        assert_eq!(format("", None), "");
        assert_eq!(format("abc", None), "");

        let pad = || Some(FormatCepOptions { pad: Some(true) });
        assert_eq!(format("1310200", pad()), "01310-200");
        assert_eq!(format("", pad()), "");
    }

    #[test]
    fn test_is_valid_accepts_separators() {
        for cep in ["01310-100", " 01.310-100 ", "01310 100", "0131/0100"] {
            assert!(is_valid(cep), "{}", cep);
        }
        for cep in ["01310_100", "0131010", "013101000", "01310-10a", "", "-"] {
            assert!(!is_valid(cep), "{}", cep);
        }
        assert_eq!(format_cep("01310-100"), None);
    }

    #[test]
    fn test_generate_belongs_to_a_state() {
        for _ in 0..500 {
            let cep = generate();
            assert!(get_state(&cep).is_some(), "{}", cep);
        }
    }
}
