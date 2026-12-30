use crate::mask;

/// Legal process (processo jurídico) utilities for Brazilian legal system.
use chrono::Datelike;
use rand::Rng;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Structure to hold legal process validation data for each organ.
#[derive(Debug, Deserialize, Serialize)]
struct OrgaoData {
    id_tribunal: Vec<u32>,
    id_foro: Vec<u32>,
}

/// Load legal process validation data from JSON.
fn load_legal_process_data() -> HashMap<String, OrgaoData> {
    const JSON_DATA: &str = include_str!("data/legal_process_ids.json");
    serde_json::from_str(JSON_DATA).expect("Failed to parse legal_process_ids.json")
}

/// Removes specific symbols from a given legal process.
///
/// This function takes a legal process as input and removes all occurrences
/// of the '.' and '-' characters from it.
///
/// # Arguments
///
/// * `legal_process` - A legal process containing symbols to be removed.
///
/// # Returns
///
/// The legal process string with the specified symbols removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::remove_symbols;
///
/// assert_eq!(remove_symbols("123.45-678.901.234-56.7890"), "12345678901234567890");
/// assert_eq!(remove_symbols("9876543-21.0987.6.54.3210"), "98765432109876543210");
/// ```
pub fn remove_symbols(legal_process: &str) -> String {
    legal_process.replace(['.', '-'], "")
}

/// Removes legal process formatting and keeps only digits, capped to 20 digits.
///
/// # Arguments
///
/// * `value` - A legal process string that may contain formatting symbols.
///
/// # Returns
///
/// A string with only the digits of `value`, capped to 20 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::parse;
///
/// assert_eq!(parse("0002080-25.2012.5.15.0049"), "00020802520125150049");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(20)
        .collect()
}

/// Format a legal process ID into a standard format.
///
/// This function formats a 20-digit string into the standard Brazilian legal
/// process format: NNNNNNN-DD.AAAA.J.TR.OOOO
///
/// See [`format()`] to format without validating, or with options.
///
/// # Arguments
///
/// * `legal_process_id` - A 20-digits string representing the legal process ID.
///
/// # Returns
///
/// The formatted legal process ID or `None` if the input is invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::format_legal_process;
///
/// assert_eq!(
///     format_legal_process("12345678901234567890"),
///     Some("1234567-89.0123.4.56.7890".to_string())
/// );
/// assert_eq!(
///     format_legal_process("98765432109876543210"),
///     Some("9876543-21.0987.6.54.3210".to_string())
/// );
/// assert_eq!(format_legal_process("123"), None);
/// ```
pub fn format_legal_process(legal_process_id: &str) -> Option<String> {
    if legal_process_id.len() == 20 && legal_process_id.chars().all(|c| c.is_ascii_digit()) {
        let nnnnnnn = &legal_process_id[0..7];
        let dd = &legal_process_id[7..9];
        let aaaa = &legal_process_id[9..13];
        let j = &legal_process_id[13..14];
        let tr = &legal_process_id[14..16];
        let oooo = &legal_process_id[16..20];

        Some(format!("{}-{}.{}.{}.{}.{}", nnnnnnn, dd, aaaa, j, tr, oooo))
    } else {
        None
    }
}

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatProcessoJuridicoOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a legal process number with the mask `0000000-00.0000.0.00.0000`, as far as the digits go.
///
/// Only the structure changes: unlike [`format_legal_process`], it does not validate the
/// value (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::{format, FormatProcessoJuridicoOptions};
///
/// assert_eq!(format("00020802520125150049", None), "0002080-25.2012.5.15.0049");
/// assert_eq!(format("2520125150049", None), "2520125-15.0049");
/// assert_eq!(format("", None), "");
///
/// let options = FormatProcessoJuridicoOptions { pad: Some(true) };
/// assert_eq!(format("2520125150049", Some(options)), "0000000-25.2012.5.15.0049");
/// ```
pub fn format(value: &str, options: Option<FormatProcessoJuridicoOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    mask::apply(&mask::only_digits(value), "0000000-00.0000.0.00.0000", pad)
}

/// Calculate the checksum for a legal process ID.
///
/// The checksum follows ISO 7064 MOD 97-10, as required by CNJ Resolução
/// 65/2008, art. 1º, § 2º: DD = 98 − ((N × 100) mod 97).
///
/// # Arguments
///
/// * `basenum` - The base number (without verification digits) as a string.
///
/// # Returns
///
/// The checksum value as a 2-digit string.
fn checksum(basenum: &str) -> String {
    if let Ok(num) = basenum.parse::<u128>() {
        let result = 98 - ((num * 100) % 97);
        format!("{:02}", result)
    } else {
        "00".to_string()
    }
}

/// Check if a legal process ID is valid.
///
/// This function validates the format and checksum of a legal process ID.
/// It does not verify if the legal process ID corresponds to a real legal process;
/// it only validates the format of the string.
///
/// # Arguments
///
/// * `legal_process_id` - A string representing the legal process ID (with or without symbols).
///
/// # Returns
///
/// `true` if the legal process ID is valid, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::is_valid;
///
/// assert_eq!(is_valid("00020802520125150049"), true);
/// assert_eq!(is_valid("123"), false);
/// assert_eq!(is_valid("00000000000000000000"), false);
/// ```
pub fn is_valid(legal_process_id: &str) -> bool {
    let clean = remove_symbols(legal_process_id);

    // Check length
    if clean.len() != 20 || !clean.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Extract components
    let nnnnnnn = &clean[0..7];
    let dd = &clean[7..9];
    let aaaa = &clean[9..13];
    let j = &clean[13..14];
    let tr = &clean[14..16];
    let oooo = &clean[16..20];

    // Parse components
    let j_num = match j.parse::<u32>() {
        Ok(n) => n,
        Err(_) => return false,
    };

    let tr_num = match tr.parse::<u32>() {
        Ok(n) => n,
        Err(_) => return false,
    };

    let oooo_num = match oooo.parse::<u32>() {
        Ok(n) => n,
        Err(_) => return false,
    };

    // Load validation data
    let data = load_legal_process_data();
    let orgao_key = format!("orgao_{}", j_num);

    // Check if orgao exists
    let orgao_data = match data.get(&orgao_key) {
        Some(d) => d,
        None => return false,
    };

    // Validate tribunal and foro
    let valid_process =
        orgao_data.id_tribunal.contains(&tr_num) && orgao_data.id_foro.contains(&oooo_num);

    if !valid_process {
        return false;
    }

    // Validate checksum
    let base_for_checksum = format!("{}{}{}{}{}", nnnnnnn, aaaa, j, tr, oooo);
    let expected_dd = checksum(&base_for_checksum);

    dd == expected_dd
}

/// Parameters for [`generate`].
#[derive(Debug, Clone, Default)]
pub struct GenerateProcessoJuridicoParams {
    /// The year for the legal process ID (default is the current year).
    /// The year should not be in the past.
    pub year: Option<i32>,
    /// The organization/segment code (1-9) for the legal process ID.
    pub court: Option<u32>,
}

/// Generate a random legal process ID number.
///
/// # Arguments
///
/// * `options` - Optionally sets the year and the segment (`court`); see
///   [`GenerateProcessoJuridicoParams`].
///
/// # Returns
///
/// A randomly generated legal process ID, or `None` if the arguments are invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::{generate, GenerateProcessoJuridicoParams};
///
/// // Generate with current year and random orgao
/// let id = generate(None);
/// assert!(id.is_some());
/// assert_eq!(id.unwrap().len(), 20);
///
/// // Generate with current year and specific orgao
/// let id = generate(Some(GenerateProcessoJuridicoParams { year: None, court: Some(5) }));
/// assert!(id.is_some());
/// ```
pub fn generate(options: Option<GenerateProcessoJuridicoParams>) -> Option<String> {
    let opts = options.unwrap_or_default();
    let orgao = opts.court;
    let current_year = chrono::Local::now().year();
    let year = opts.year.unwrap_or(current_year);

    // Validate year (not in the past)
    if year < current_year {
        return None;
    }

    // Random orgao if not provided
    let mut rng = rand::thread_rng();
    let orgao = orgao.unwrap_or_else(|| rng.gen_range(1..=9));

    // Validate orgao (1-9)
    if !(1..=9).contains(&orgao) {
        return None;
    }

    // Load validation data
    let data = load_legal_process_data();
    let orgao_key = format!("orgao_{}", orgao);

    let orgao_data = data.get(&orgao_key)?;

    // Generate random components
    let nnnnnnn = format!("{:07}", rng.gen_range(0..10000000));

    // Pick random tribunal and foro
    let tr_idx = rng.gen_range(0..orgao_data.id_tribunal.len());
    let tr = format!("{:02}", orgao_data.id_tribunal[tr_idx]);

    let foro_idx = rng.gen_range(0..orgao_data.id_foro.len());
    let oooo = format!("{:04}", orgao_data.id_foro[foro_idx]);

    // Calculate checksum
    let base_for_checksum = format!("{}{}{}{}{}", nnnnnnn, year, orgao, tr, oooo);
    let dd = checksum(&base_for_checksum);

    Some(format!("{}{}{}{}{}{}", nnnnnnn, dd, year, orgao, tr, oooo))
}

/// Name of each segment of the Judiciary (órgão `J`), from `1` to `9`.
const SEGMENTS: [&str; 9] = [
    "supreme-federal-court",
    "national-council-of-justice",
    "superior-court-of-justice",
    "federal",
    "labor",
    "electoral",
    "military",
    "state",
    "state-military",
];

/// Whether a tribunal (`TR`) exists in a segment (`J`), per CNJ Resolução
/// 65/2008. `00` is the superior court of the segment and `90` its council.
fn is_known_tribunal(segment: u32, tribunal: u32) -> bool {
    match segment {
        1..=3 => tribunal == 0,
        4 => matches!(tribunal, 1..=6 | 90),
        5 => matches!(tribunal, 0..=24 | 90),
        6 => tribunal <= 27,
        7 => tribunal <= 12,
        8 => matches!(tribunal, 1..=27),
        9 => matches!(tribunal, 13 | 21 | 26),
        _ => false,
    }
}

/// Parsed fields of a legal process ID, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct LegalProcessInfo {
    pub sequential_number: String,
    pub check_digits: String,
    pub year: i32,
    pub segment: String,
    pub segment_code: String,
    pub tribunal_code: String,
    pub origin_unit: String,
}

/// Reads the fields of a legal process ID: the sequential number, the check
/// digits, the year, the segment of the Judiciary, the tribunal and the unit
/// of origin.
///
/// The check digits, the segment and the tribunal are validated. The unit of
/// origin is not, because each tribunal codifies its own: a process that
/// [`is_valid`] rejects for an unknown unit of origin still has its fields
/// read. The other way around, [`is_valid`] and [`generate`] use the tribunals
/// `01`, `02` and `03` in the segments `1`, `2` and `3`, whose only tribunal in
/// the CNJ resolution is `00`: this function returns `None` for them.
///
/// `segment` is one of `supreme-federal-court`, `national-council-of-justice`,
/// `superior-court-of-justice`, `federal`, `labor`, `electoral`, `military`,
/// `state` or `state-military`.
///
/// # Arguments
///
/// * `legal_process_id` - The legal process ID, with or without its mask.
///
/// # Returns
///
/// The fields, or `None` when the legal process ID is not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::legal_process::get_info;
///
/// let info = get_info("0002080-25.2012.5.15.0049").unwrap();
/// assert_eq!(info.sequential_number, "0002080");
/// assert_eq!(info.year, 2012);
/// assert_eq!(info.segment, "labor");
/// assert_eq!(info.tribunal_code, "15");
///
/// assert_eq!(get_info("123"), None);
/// ```
pub fn get_info(legal_process_id: &str) -> Option<LegalProcessInfo> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT.get_or_init(|| {
        Regex::new(concat!(
            r"^[0-9]{7}[\s.\-/]*[0-9]{2}[\s.\-/]*[0-9]{4}[\s.\-/]*[0-9]",
            r"[\s.\-/]*[0-9]{2}[\s.\-/]*[0-9]{4}$"
        ))
        .expect("Invalid legal process regex")
    });
    if !format.is_match(legal_process_id.trim()) {
        return None;
    }

    let digits: String = legal_process_id
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let segment: u32 = digits[13..14].parse().ok()?;
    let tribunal: u32 = digits[14..16].parse().ok()?;
    let base = format!("{}{}", &digits[0..7], &digits[9..]);
    if !is_known_tribunal(segment, tribunal) || checksum(&base) != digits[7..9] {
        return None;
    }

    Some(LegalProcessInfo {
        sequential_number: digits[0..7].to_string(),
        check_digits: digits[7..9].to_string(),
        year: digits[9..13].parse().ok()?,
        segment: SEGMENTS[segment as usize - 1].to_string(),
        segment_code: digits[13..14].to_string(),
        tribunal_code: digits[14..16].to_string(),
        origin_unit: digits[16..].to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remove_symbols() {
        assert_eq!(
            remove_symbols("123.45-678.901.234-56.7890"),
            "12345678901234567890"
        );
        assert_eq!(
            remove_symbols("9876543-21.0987.6.54.3210"),
            "98765432109876543210"
        );
        assert_eq!(
            remove_symbols("6439067-89.2023.4.04.5902"),
            "64390678920234045902"
        );
        assert_eq!(
            remove_symbols("64390678920234045902"),
            "64390678920234045902"
        );
    }

    #[test]
    fn test_format_legal_process() {
        assert_eq!(
            format_legal_process("12345678901234567890"),
            Some("1234567-89.0123.4.56.7890".to_string())
        );
        assert_eq!(
            format_legal_process("98765432109876543210"),
            Some("9876543-21.0987.6.54.3210".to_string())
        );
        assert_eq!(
            format_legal_process("23141945820055070079"),
            Some("2314194-58.2005.5.07.0079".to_string())
        );
        assert_eq!(
            format_legal_process("00000000000000000000"),
            Some("0000000-00.0000.0.00.0000".to_string())
        );
    }

    #[test]
    fn test_format_legal_process_invalid() {
        assert_eq!(format_legal_process("123"), None);
        assert_eq!(format_legal_process("0000000000000000000"), None); // 19 digits
        assert_eq!(format_legal_process("000000000000000000000"), None); // 21 digits
        assert_eq!(format_legal_process("0000000000000000000a"), None); // contains letter
    }

    #[test]
    fn test_checksum() {
        // ISO 7064 MOD 97-10: DD = 98 - ((N * 100) mod 97) (CNJ Res. 65/2008, art. 1o, par. 2o)
        assert_eq!(checksum("546611720238150014"), "78");
        assert_eq!(checksum("403818720238230498"), "51");
        // Official CNJ example (Res. 65/2008): 0002080-25.2012.5.15.0049
        assert_eq!(checksum("000208020125150049"), "25");
    }

    #[test]
    fn test_is_valid() {
        // Valid cases
        assert!(is_valid("10188748320234018200"));
        assert!(is_valid("45532347020234025107"));

        // Official CNJ example (Res. 65/2008)
        assert!(is_valid("00020802520125150049"));

        // Invalid checksum
        assert!(!is_valid("10188748220239918200"));

        // All zeros
        assert!(!is_valid("00000000000000000000"));

        // Wrong length
        assert!(!is_valid("455323469202340251"));
        assert!(!is_valid("455323469202340257123123123"));

        // Contains non-digits
        assert!(!is_valid("455323423QQWEQWSsasd&*(()"));
    }

    #[test]
    fn test_is_valid_with_symbols() {
        // Valid formatted
        assert!(is_valid("1018874-83.2023.4.01.8200"));
        assert!(is_valid("4553234-70.2023.4.02.5107"));
    }

    #[test]
    fn test_generate() {
        let current_year = chrono::Local::now().year();

        // Generate with defaults
        let id = generate(None);
        assert!(id.is_some());
        let id_str = id.unwrap();
        assert_eq!(id_str.len(), 20);

        // Check year in generated ID
        let year_part = &id_str[9..13];
        assert_eq!(year_part, current_year.to_string());

        // Generate with specific year
        let id = generate(Some(GenerateProcessoJuridicoParams {
            year: Some(3000),
            court: None,
        }));
        assert!(id.is_some());
        let id_str = id.unwrap();
        assert_eq!(&id_str[9..13], "3000");

        // Generate with specific orgao
        let id = generate(Some(GenerateProcessoJuridicoParams {
            year: None,
            court: Some(4),
        }));
        assert!(id.is_some());
        let id_str = id.unwrap();
        assert_eq!(&id_str[13..14], "4");
    }

    #[test]
    fn test_generate_invalid() {
        let current_year = chrono::Local::now().year();

        // Year in the past
        assert_eq!(
            generate(Some(GenerateProcessoJuridicoParams {
                year: Some(current_year - 1),
                court: None,
            })),
            None
        );

        // Invalid orgao (0 or > 9)
        assert_eq!(
            generate(Some(GenerateProcessoJuridicoParams {
                year: None,
                court: Some(0),
            })),
            None
        );
        assert_eq!(
            generate(Some(GenerateProcessoJuridicoParams {
                year: None,
                court: Some(10),
            })),
            None
        );
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("0002080-25.2012.5.15.0049"), "00020802520125150049");
        assert_eq!(parse("00020802520125150049"), "00020802520125150049");
        assert_eq!(parse(""), "");
        assert_eq!(parse("00020802520125150049123"), "00020802520125150049");
    }

    #[test]
    fn test_generate_is_valid() {
        // Generated IDs should be valid
        for _ in 0..10 {
            let id = generate(None);
            assert!(id.is_some());
            let id_str = id.unwrap();
            assert!(
                is_valid(&id_str),
                "Generated ID should be valid: {}",
                id_str
            );
        }
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "0002080-25.2012.5.15.0049",
                Some(LegalProcessInfo {
                    sequential_number: "0002080".to_string(),
                    check_digits: "25".to_string(),
                    year: 2012,
                    segment: "labor".to_string(),
                    segment_code: "5".to_string(),
                    tribunal_code: "15".to_string(),
                    origin_unit: "0049".to_string(),
                }),
            ),
            ("0000100-23.2008.8.28.0000", None),
            ("", None),
            (
                "0000100-85.2008.1.00.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "85".to_string(),
                    year: 2008,
                    segment: "supreme-federal-court".to_string(),
                    segment_code: "1".to_string(),
                    tribunal_code: "00".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            ("0000100", None),
            ("0000", None),
            (
                "0000100-04.2008.2.00.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "04".to_string(),
                    year: 2008,
                    segment: "national-council-of-justice".to_string(),
                    segment_code: "2".to_string(),
                    tribunal_code: "00".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-20.2008.3.00.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "20".to_string(),
                    year: 2008,
                    segment: "superior-court-of-justice".to_string(),
                    segment_code: "3".to_string(),
                    tribunal_code: "00".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-09.2008.4.01.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "09".to_string(),
                    year: 2008,
                    segment: "federal".to_string(),
                    segment_code: "4".to_string(),
                    tribunal_code: "01".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            ("0002080", None),
            ("0049", None),
            (
                "0000100-18.2008.6.27.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "18".to_string(),
                    year: 2008,
                    segment: "electoral".to_string(),
                    segment_code: "6".to_string(),
                    tribunal_code: "27".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-51.2008.7.12.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "51".to_string(),
                    year: 2008,
                    segment: "military".to_string(),
                    segment_code: "7".to_string(),
                    tribunal_code: "12".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-73.2008.8.01.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "73".to_string(),
                    year: 2008,
                    segment: "state".to_string(),
                    segment_code: "8".to_string(),
                    tribunal_code: "01".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-93.2008.9.26.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "93".to_string(),
                    year: 2008,
                    segment: "state-military".to_string(),
                    segment_code: "9".to_string(),
                    tribunal_code: "26".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "00020802520125150049",
                Some(LegalProcessInfo {
                    sequential_number: "0002080".to_string(),
                    check_digits: "25".to_string(),
                    year: 2012,
                    segment: "labor".to_string(),
                    segment_code: "5".to_string(),
                    tribunal_code: "15".to_string(),
                    origin_unit: "0049".to_string(),
                }),
            ),
            (
                "0002080/25.2012.5.15.0049",
                Some(LegalProcessInfo {
                    sequential_number: "0002080".to_string(),
                    check_digits: "25".to_string(),
                    year: 2012,
                    segment: "labor".to_string(),
                    segment_code: "5".to_string(),
                    tribunal_code: "15".to_string(),
                    origin_unit: "0049".to_string(),
                }),
            ),
            (
                "0002080-25.2012.515.0049",
                Some(LegalProcessInfo {
                    sequential_number: "0002080".to_string(),
                    check_digits: "25".to_string(),
                    year: 2012,
                    segment: "labor".to_string(),
                    segment_code: "5".to_string(),
                    tribunal_code: "15".to_string(),
                    origin_unit: "0049".to_string(),
                }),
            ),
            (" 0002080-25.2012.5.15.0049\\n", None),
            (
                "0000100-68.2008.4.06.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "68".to_string(),
                    year: 2008,
                    segment: "federal".to_string(),
                    segment_code: "4".to_string(),
                    tribunal_code: "06".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-31.2008.4.90.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "31".to_string(),
                    year: 2008,
                    segment: "federal".to_string(),
                    segment_code: "4".to_string(),
                    tribunal_code: "90".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-47.2008.5.90.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "47".to_string(),
                    year: 2008,
                    segment: "labor".to_string(),
                    segment_code: "5".to_string(),
                    tribunal_code: "90".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-52.2008.5.00.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "52".to_string(),
                    year: 2008,
                    segment: "labor".to_string(),
                    segment_code: "5".to_string(),
                    tribunal_code: "00".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-68.2008.6.00.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "68".to_string(),
                    year: 2008,
                    segment: "electoral".to_string(),
                    segment_code: "6".to_string(),
                    tribunal_code: "00".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-84.2008.7.00.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "84".to_string(),
                    year: 2008,
                    segment: "military".to_string(),
                    segment_code: "7".to_string(),
                    tribunal_code: "00".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-56.2008.9.13.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "56".to_string(),
                    year: 2008,
                    segment: "state-military".to_string(),
                    segment_code: "9".to_string(),
                    tribunal_code: "13".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            (
                "0000100-34.2008.9.21.0000",
                Some(LegalProcessInfo {
                    sequential_number: "0000100".to_string(),
                    check_digits: "34".to_string(),
                    year: 2008,
                    segment: "state-military".to_string(),
                    segment_code: "9".to_string(),
                    tribunal_code: "21".to_string(),
                    origin_unit: "0000".to_string(),
                }),
            ),
            ("0002080-26.2012.5.15.0049", None),
            ("0000100-68.2008.4.07.0000", None),
            ("0002080252012515004", None),
            ("000208025201251500490", None),
            ("ab00020802520125150049", None),
            ("0002080_25.2012.5.15.0049", None),
            (" ", None),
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
    fn test_get_info_of_generated_legal_processes() {
        // The segments 1 to 3 are left out: see the documentation of `get_info`.
        for i in 0..200 {
            let id = generate(Some(GenerateProcessoJuridicoParams {
                court: Some(4 + i % 6),
                ..Default::default()
            }))
            .unwrap();
            let info = get_info(&id).unwrap();
            assert_eq!(get_info(&format_legal_process(&id).unwrap()), Some(info));
        }
    }

    #[test]
    fn test_format() {
        assert_eq!(
            format("00020802520125150049", None),
            "0002080-25.2012.5.15.0049"
        );
        assert_eq!(
            format("0002080-25.2012.5.15.0049", None),
            "0002080-25.2012.5.15.0049"
        );
        assert_eq!(
            format("0002080252012515004999", None),
            "0002080-25.2012.5.15.0049"
        );
        assert_eq!(format("2520125150049", None), "2520125-15.0049");
        assert_eq!(format("", None), "");
        assert_eq!(format("abc", None), "");

        let pad = || Some(FormatProcessoJuridicoOptions { pad: Some(true) });
        assert_eq!(format("2520125150049", pad()), "0000000-25.2012.5.15.0049");
        assert_eq!(format("", pad()), "");
    }
}
