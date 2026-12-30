//! Brazilian Voter ID (Título de Eleitor) utilities.
//!
//! This module provides functions to validate, format, and generate Brazilian
//! voter registration numbers (Título de Eleitor).

use crate::mask;
use rand::Rng;
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Validates a Brazilian voter ID number.
///
/// A valid voter ID must:
/// - Contain only digits
/// - Have 12 digits (or 13 for SP and MG in special cases)
/// - Have a valid federative union code (01-28)
/// - Have valid check digits
///
/// # Arguments
///
/// * `voter_id` - A string slice containing the voter ID to validate
///
/// # Returns
///
/// `true` if the voter ID is valid, `false` otherwise
///
/// # Example
///
/// ```
/// use brazilian_utils::voter_id::is_valid;
///
/// assert_eq!(is_valid("690847092828"), true);
/// assert_eq!(is_valid("163204010922"), true);
/// assert_eq!(is_valid("123456789012"), false);
/// ```
pub fn is_valid(voter_id: &str) -> bool {
    // Must contain only digits
    if !voter_id.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Check length validity
    if !is_length_valid(voter_id) {
        return false;
    }

    // Extract parts
    let sequential_number = get_sequential_number(voter_id);
    let federative_union = get_federative_union(voter_id);
    let verifying_digits = get_verifying_digits(voter_id);

    // Ensure federative union is valid
    if !is_federative_union_valid(&federative_union) {
        return false;
    }

    // Validate first check digit
    let vd1 = calculate_vd1(&sequential_number, &federative_union);
    if vd1
        != verifying_digits
            .chars()
            .next()
            .and_then(|c| c.to_digit(10))
            .unwrap_or(99) as u8
    {
        return false;
    }

    // Validate second check digit
    let vd2 = calculate_vd2(&federative_union, vd1);
    vd2 == verifying_digits
        .chars()
        .nth(1)
        .and_then(|c| c.to_digit(10))
        .unwrap_or(99) as u8
}

/// Removes voter ID formatting and keeps only digits, capped to 12 digits
/// (13 when the UF digits are SP or MG).
///
/// # Examples
///
/// ```
/// use brazilian_utils::voter_id::parse;
///
/// assert_eq!(parse("1234 5678 01 24"), "123456780124");
/// assert_eq!(parse("1234 5678 8 01 91"), "1234567880191");
/// assert_eq!(parse(""), "");
/// ```
pub fn parse(value: &str) -> String {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();

    if digits.len() > 12 {
        let candidate13: String = digits.chars().take(13).collect();
        if candidate13.len() == 13 {
            let uf = &candidate13[9..11];
            if uf == "01" || uf == "02" {
                return candidate13;
            }
        }
    }

    digits.chars().take(12).collect()
}

/// Removes the formatting symbols (whitespace and dots; keeps everything
/// else).
///
/// # Examples
///
/// ```
/// use brazilian_utils::voter_id::remove_symbols;
///
/// assert_eq!(remove_symbols("6908 4709 28 28"), "690847092828");
/// ```
pub fn remove_symbols(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect()
}

/// Formats a voter ID for display with visual spaces.
///
/// See [`format()`] to format without validating, or with options.
///
/// # Arguments
///
/// * `voter_id` - A string slice containing the voter ID to format
///
/// # Returns
///
/// `Some(String)` with formatted voter ID as "XXXX XXXX XX XX", or `None` if invalid
///
/// # Example
///
/// ```
/// use brazilian_utils::voter_id::format_voter_id;
///
/// assert_eq!(format_voter_id("690847092828"), Some("6908 4709 28 28".to_string()));
/// assert_eq!(format_voter_id("163204010922"), Some("1632 0401 09 22".to_string()));
/// assert_eq!(format_voter_id("123456789012"), None);
/// ```
pub fn format_voter_id(voter_id: &str) -> Option<String> {
    if !is_valid(voter_id) {
        return None;
    }

    Some(format!(
        "{} {} {} {}",
        &voter_id[0..4],
        &voter_id[4..8],
        &voter_id[8..10],
        &voter_id[10..12]
    ))
}

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatVoterIdOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
    /// Hides the first three digits and the check digits. Default: `false`.
    pub obfuscate: Option<bool>,
}

/// Formats a voter ID with the mask `0000 0000 00 00`, as far as the digits go.
///
/// Only the structure changes: unlike [`format_voter_id`], it does not validate the
/// value (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::voter_id::{format, FormatVoterIdOptions};
///
/// assert_eq!(format("690847092828", None), "6908 4709 28 28");
/// assert_eq!(format("47092828", None), "4709 2828");
/// assert_eq!(format("", None), "");
///
/// let options = FormatVoterIdOptions { pad: Some(true), ..Default::default() };
/// assert_eq!(format("47092828", Some(options)), "0000 4709 28 28");
///
/// let options = FormatVoterIdOptions { obfuscate: Some(true), ..Default::default() };
/// assert_eq!(format("690847092828", Some(options)), "***8 4709 28 **");
/// ```
pub fn format(value: &str, options: Option<FormatVoterIdOptions>) -> String {
    let options = options.unwrap_or_default();
    let pattern = if options.obfuscate.unwrap_or(false) {
        "***0 0000 00 **"
    } else {
        "0000 0000 00 00"
    };
    mask::apply(
        &mask::only_digits(value),
        pattern,
        options.pad.unwrap_or(false),
    )
}

/// Generates a random valid Brazilian voter registration.
///
/// # Arguments
///
/// * `federative_union` - Optional UF code (e.g., "SP", "RJ"). Default is "ZZ" for foreigners.
///
/// # Returns
///
/// `Some(String)` with a valid voter ID, or `None` if the UF is invalid
///
/// # Example
///
/// ```
/// use brazilian_utils::voter_id::{generate, is_valid};
///
/// let voter_id = generate(Some("SP")).unwrap();
/// assert_eq!(voter_id.len(), 12);
/// assert!(is_valid(&voter_id));
///
/// let voter_id_zz = generate(None).unwrap();
/// assert!(is_valid(&voter_id_zz));
/// ```
pub fn generate(federative_union: Option<&str>) -> Option<String> {
    let ufs = get_uf_map();

    let uf = federative_union.unwrap_or("ZZ").to_uppercase();

    if let Some(uf_number) = ufs.get(uf.as_str()) {
        if is_federative_union_valid(uf_number) {
            let mut rng = rand::thread_rng();
            let sequential_number = format!("{:08}", rng.gen_range(0..100000000));

            let vd1 = calculate_vd1(&sequential_number, uf_number);
            let vd2 = calculate_vd2(uf_number, vd1);

            return Some(format!("{}{}{}{}", sequential_number, uf_number, vd1, vd2));
        }
    }

    None
}

/// Check if the length of the voter ID is valid.
///
/// Typically 12 digits, but can be 13 for SP and MG (edge case with 9-digit sequential number).
fn is_length_valid(voter_id: &str) -> bool {
    let len = voter_id.len();

    if len == 12 {
        return true;
    }

    // Edge case: SP and MG with 9-digit sequential number
    if len == 13 {
        let federative_union = get_federative_union(voter_id);
        return federative_union == "01" || federative_union == "02";
    }

    false
}

/// Get the sequential number (first 8 digits) from a voter ID.
fn get_sequential_number(voter_id: &str) -> String {
    voter_id[..8].to_string()
}

/// Get the federative union code (2 digits) from a voter ID.
///
/// Indexed backwards since sequential number can be 8 or 9 digits.
fn get_federative_union(voter_id: &str) -> String {
    let len = voter_id.len();
    voter_id[len - 4..len - 2].to_string()
}

/// Get the verifying digits (last 2 digits) from a voter ID.
fn get_verifying_digits(voter_id: &str) -> String {
    let len = voter_id.len();
    voter_id[len - 2..].to_string()
}

/// Check if a federative union code is valid (01-28).
fn is_federative_union_valid(federative_union: &str) -> bool {
    if let Ok(num) = federative_union.parse::<u8>() {
        (1..=28).contains(&num)
    } else {
        false
    }
}

/// Calculate the first verifying digit.
///
/// Uses weights [2, 3, 4, 5, 6, 7, 8, 9] for the 8-digit sequential number.
pub fn calculate_vd1(sequential_number: &str, federative_union: &str) -> u8 {
    if sequential_number.len() < 8 {
        return 0;
    }

    let weights = [2, 3, 4, 5, 6, 7, 8, 9];
    let mut sum = 0;

    for (i, weight) in weights.iter().enumerate() {
        if let Some(digit) = sequential_number
            .chars()
            .nth(i)
            .and_then(|c| c.to_digit(10))
        {
            sum += digit * weight;
        }
    }

    let rest = (sum % 11) as u8;
    let mut vd1 = rest;

    // Edge case: rest == 0 and UF is SP (01) or MG (02)
    if rest == 0 && (federative_union == "01" || federative_union == "02") {
        vd1 = 1;
    }

    // Edge case: rest == 10
    if rest == 10 {
        vd1 = 0;
    }

    vd1
}

/// Calculate the second verifying digit.
///
/// Uses weights [7, 8, 9] for the federative union digits and first verifying digit.
pub fn calculate_vd2(federative_union: &str, vd1: u8) -> u8 {
    if federative_union.len() < 2 {
        return 0;
    }

    let weights = [7, 8, 9];
    let mut sum = 0;

    if let Some(d1) = federative_union.chars().next().and_then(|c| c.to_digit(10)) {
        sum += d1 * weights[0];
    }
    if let Some(d2) = federative_union.chars().nth(1).and_then(|c| c.to_digit(10)) {
        sum += d2 * weights[1];
    }
    sum += vd1 as u32 * weights[2];

    let rest = (sum % 11) as u8;
    let mut vd2 = rest;

    // Edge case: rest == 0 and UF is SP (01) or MG (02)
    if rest == 0 && (federative_union == "01" || federative_union == "02") {
        vd2 = 1;
    }

    // Edge case: rest == 10
    if rest == 10 {
        vd2 = 0;
    }

    vd2
}

/// Get the mapping of UF codes to their numeric representations.
fn get_uf_map() -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    map.insert("SP", "01");
    map.insert("MG", "02");
    map.insert("RJ", "03");
    map.insert("RS", "04");
    map.insert("BA", "05");
    map.insert("PR", "06");
    map.insert("CE", "07");
    map.insert("PE", "08");
    map.insert("SC", "09");
    map.insert("GO", "10");
    map.insert("MA", "11");
    map.insert("PB", "12");
    map.insert("PA", "13");
    map.insert("ES", "14");
    map.insert("PI", "15");
    map.insert("RN", "16");
    map.insert("AL", "17");
    map.insert("MT", "18");
    map.insert("MS", "19");
    map.insert("DF", "20");
    map.insert("SE", "21");
    map.insert("AM", "22");
    map.insert("RO", "23");
    map.insert("AC", "24");
    map.insert("AP", "25");
    map.insert("RR", "26");
    map.insert("TO", "27");
    map.insert("ZZ", "28"); // For foreigners
    map
}

/// Parsed fields of a voter ID, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct VoterIdInfo {
    pub sequential_number: String,
    pub federative_union: String,
    /// `None` for the code `28`, the voters abroad.
    pub state_code: Option<String>,
    pub check_digits: String,
}

/// Reads the fields of a voter ID: the sequential number, the federative union
/// of the registration and the check digits.
///
/// # Arguments
///
/// * `voter_id` - The voter ID. Unlike [`is_valid`], spaces, dots, hyphens and
///   slashes between the groups are accepted, a number issued without the
///   leading zeros of its sequential number is left-padded to 12 digits, and
///   the 13-digit form is not accepted.
///
/// # Returns
///
/// The fields, or `None` when the voter ID is not valid.
///
/// # Example
///
/// ```
/// use brazilian_utils::voter_id::get_info;
///
/// let info = get_info("1023 8501 06 71").unwrap();
/// assert_eq!(info.sequential_number, "10238501");
/// assert_eq!(info.federative_union, "06");
/// assert_eq!(info.state_code, Some("PR".to_string()));
/// assert_eq!(info.check_digits, "71");
///
/// assert_eq!(get_info("123456789012"), None);
/// ```
pub fn get_info(voter_id: &str) -> Option<VoterIdInfo> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(concat!(
            r"^[\s.\-/]*(?:(?:[0-9]{1,4}[\s.\-/]*)?[0-9]{4}|[0-9]{1,3})",
            r"[\s.\-/]*[0-9]{2}[\s.\-/]*[0-9]{2}[\s.\-/]*$"
        ))
        .expect("Invalid voter ID regex")
    });
    if !format.is_match(voter_id) {
        return None;
    }

    let digits: String = voter_id.chars().filter(|c| c.is_ascii_digit()).collect();
    let digits = format!("{:0>12}", digits);
    if !is_valid(&digits) {
        return None;
    }

    let federative_union = get_federative_union(&digits);
    let state_code = get_uf_map()
        .into_iter()
        .find(|(state, code)| *state != "ZZ" && *code == federative_union)
        .map(|(state, _)| state.to_string());

    Some(VoterIdInfo {
        sequential_number: get_sequential_number(&digits),
        federative_union,
        state_code,
        check_digits: get_verifying_digits(&digits),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid() {
        // Valid voter IDs
        assert!(is_valid("690847092828"));
        assert!(is_valid("163204010922"));

        // Invalid: wrong check digits
        assert!(!is_valid("123456789012"));
        assert!(!is_valid("690847092829"));

        // Invalid: wrong length
        assert!(!is_valid("123"));
        assert!(!is_valid("12345678901234"));

        // Invalid: contains non-digits
        assert!(!is_valid("6908470928a8"));

        // Invalid: empty
        assert!(!is_valid(""));
    }

    #[test]
    fn test_format_voter_id() {
        assert_eq!(
            format_voter_id("690847092828"),
            Some("6908 4709 28 28".to_string())
        );
        assert_eq!(
            format_voter_id("163204010922"),
            Some("1632 0401 09 22".to_string())
        );
        assert_eq!(format_voter_id("123456789012"), None);
        assert_eq!(format_voter_id("123"), None);
    }

    #[test]
    fn test_generate() {
        // Generate for SP
        let voter_id = generate(Some("SP")).unwrap();
        assert_eq!(voter_id.len(), 12);
        assert!(is_valid(&voter_id));
        assert_eq!(get_federative_union(&voter_id), "01");

        // Generate for default (ZZ)
        let voter_id_zz = generate(None).unwrap();
        assert_eq!(voter_id_zz.len(), 12);
        assert!(is_valid(&voter_id_zz));
        assert_eq!(get_federative_union(&voter_id_zz), "28");

        // Invalid UF
        assert_eq!(generate(Some("XX")), None);
    }

    #[test]
    fn test_generate_uniqueness() {
        let mut voter_ids = std::collections::HashSet::new();
        for _ in 0..100 {
            let voter_id = generate(Some("RJ")).unwrap();
            assert!(is_valid(&voter_id));
            voter_ids.insert(voter_id);
        }
        // Should have generated at least 95 unique voter IDs
        assert!(voter_ids.len() >= 95);
    }

    #[test]
    fn test_calculate_vd1() {
        // Test with known valid voter ID: 690847092828
        assert_eq!(calculate_vd1("69084709", "28"), 2);

        // Test with known valid voter ID: 163204010922
        assert_eq!(calculate_vd1("16320401", "09"), 2);
    }

    #[test]
    fn test_calculate_vd2() {
        // Test with known valid voter ID: 690847092828
        assert_eq!(calculate_vd2("28", 2), 8);

        // Test with known valid voter ID: 163204010922
        assert_eq!(calculate_vd2("09", 2), 2);
    }

    #[test]
    fn test_get_sequential_number() {
        assert_eq!(get_sequential_number("690847092828"), "69084709");
        assert_eq!(get_sequential_number("163204010922"), "16320401");
    }

    #[test]
    fn test_get_federative_union() {
        assert_eq!(get_federative_union("690847092828"), "28");
        assert_eq!(get_federative_union("163204010922"), "09");
    }

    #[test]
    fn test_get_verifying_digits() {
        assert_eq!(get_verifying_digits("690847092828"), "28");
        assert_eq!(get_verifying_digits("163204010922"), "22");
    }

    #[test]
    fn test_is_federative_union_valid() {
        assert!(is_federative_union_valid("01"));
        assert!(is_federative_union_valid("28"));
        assert!(!is_federative_union_valid("00"));
        assert!(!is_federative_union_valid("29"));
        assert!(!is_federative_union_valid("XX"));
    }

    #[test]
    fn test_is_length_valid() {
        assert!(is_length_valid("690847092828")); // 12 digits
        assert!(!is_length_valid("123")); // Too short
        assert!(!is_length_valid("12345678901234")); // Too long (14)
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("1234 5678 01 24"), "123456780124");
        assert_eq!(parse("123456780124"), "123456780124");
        assert_eq!(parse(""), "");
        assert_eq!(parse("1234 5678 8 01 91"), "1234567880191");
    }

    #[test]
    fn test_remove_symbols() {
        assert_eq!(remove_symbols("6908 4709 28 28"), "690847092828");
    }

    #[test]
    fn test_edge_case_sp_mg() {
        // Test edge case for SP (01) and MG (02) where rest = 0
        // When rest % 11 = 0, VD should be 1 for SP and MG

        // Generate some voter IDs for SP and MG
        for _ in 0..10 {
            let voter_id_sp = generate(Some("SP")).unwrap();
            assert!(is_valid(&voter_id_sp));

            let voter_id_mg = generate(Some("MG")).unwrap();
            assert!(is_valid(&voter_id_mg));
        }
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "1023 8501 06 71",
                Some(VoterIdInfo {
                    sequential_number: "10238501".to_string(),
                    federative_union: "06".to_string(),
                    state_code: Some("PR".to_string()),
                    check_digits: "71".to_string(),
                }),
            ),
            (
                "000000002801",
                Some(VoterIdInfo {
                    sequential_number: "00000000".to_string(),
                    federative_union: "28".to_string(),
                    state_code: None,
                    check_digits: "01".to_string(),
                }),
            ),
            ("123456780124", None),
            ("", None),
            (
                "102385010671",
                Some(VoterIdInfo {
                    sequential_number: "10238501".to_string(),
                    federative_union: "06".to_string(),
                    state_code: Some("PR".to_string()),
                    check_digits: "71".to_string(),
                }),
            ),
            ("10238501", None),
            (
                "123456780191",
                Some(VoterIdInfo {
                    sequential_number: "12345678".to_string(),
                    federative_union: "01".to_string(),
                    state_code: Some("SP".to_string()),
                    check_digits: "91".to_string(),
                }),
            ),
            (" 1234 5678 01 91\\n", None),
            (
                "1234.5678-01/91",
                Some(VoterIdInfo {
                    sequential_number: "12345678".to_string(),
                    federative_union: "01".to_string(),
                    state_code: Some("SP".to_string()),
                    check_digits: "91".to_string(),
                }),
            ),
            ("12345678", None),
            ("00012345", None),
            (
                "000123450159",
                Some(VoterIdInfo {
                    sequential_number: "00012345".to_string(),
                    federative_union: "01".to_string(),
                    state_code: Some("SP".to_string()),
                    check_digits: "59".to_string(),
                }),
            ),
            (
                "123450159",
                Some(VoterIdInfo {
                    sequential_number: "00012345".to_string(),
                    federative_union: "01".to_string(),
                    state_code: Some("SP".to_string()),
                    check_digits: "59".to_string(),
                }),
            ),
            (
                "12345 01 59",
                Some(VoterIdInfo {
                    sequential_number: "00012345".to_string(),
                    federative_union: "01".to_string(),
                    state_code: Some("SP".to_string()),
                    check_digits: "59".to_string(),
                }),
            ),
            (
                "12340639",
                Some(VoterIdInfo {
                    sequential_number: "00001234".to_string(),
                    federative_union: "06".to_string(),
                    state_code: Some("PR".to_string()),
                    check_digits: "39".to_string(),
                }),
            ),
            ("00001234", None),
            (
                "000000000116",
                Some(VoterIdInfo {
                    sequential_number: "00000000".to_string(),
                    federative_union: "01".to_string(),
                    state_code: Some("SP".to_string()),
                    check_digits: "16".to_string(),
                }),
            ),
            ("00000000", None),
            (
                "122844",
                Some(VoterIdInfo {
                    sequential_number: "00000012".to_string(),
                    federative_union: "28".to_string(),
                    state_code: None,
                    check_digits: "44".to_string(),
                }),
            ),
            ("00000012", None),
            ("123456780013", None),
            ("123456782913", None),
            ("1234567880191", None),
            ("0191", None),
            ("ab102385010671", None),
            ("1023_8501_06_71", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get_info(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_info_malformed_values_do_not_panic() {
        for value in [
            "",
            " ",
            "٠٠٠",
            "é",
            "123.456.789-٠9",
            "ção/0001-42",
            "\u{a0}",
            "-./",
        ] {
            assert_eq!(get_info(value), None, "{value:?}");
        }
    }

    #[test]
    fn test_get_info_of_generated_voter_ids() {
        for (state, code) in get_uf_map() {
            let info = get_info(&generate(Some(state)).unwrap()).unwrap();
            assert_eq!(info.federative_union, code);
            assert_eq!(info.state_code.as_deref(), (state != "ZZ").then_some(state));
        }
    }

    #[test]
    fn test_format() {
        assert_eq!(format("690847092828", None), "6908 4709 28 28");
        assert_eq!(format("6908 4709 28 28", None), "6908 4709 28 28");
        assert_eq!(format("69084709282899", None), "6908 4709 28 28");
        assert_eq!(format("47092828", None), "4709 2828");
        assert_eq!(format("", None), "");
        assert_eq!(format("abc", None), "");

        let pad = || {
            Some(FormatVoterIdOptions {
                pad: Some(true),
                ..Default::default()
            })
        };
        assert_eq!(format("47092828", pad()), "0000 4709 28 28");
        assert_eq!(format("", pad()), "");

        let hidden = Some(FormatVoterIdOptions {
            obfuscate: Some(true),
            ..Default::default()
        });
        assert_eq!(format("690847092828", hidden), "***8 4709 28 **");
    }
}
