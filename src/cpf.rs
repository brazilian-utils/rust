use crate::mask;
use rand::Rng;

const SIZE: usize = 11;

const BLACKLIST: [&str; 12] = [
    "000",
    "00000000000",
    "11111111111",
    "22222222222",
    "33333333333",
    "44444444444",
    "55555555555",
    "66666666666",
    "77777777777",
    "88888888888",
    "99999999999",
    "999999999999",
];

// FORMATTING
// ==========

/// Removes specific symbols from a CPF (Brazilian Individual Taxpayer Number) string.
///
/// This function takes a CPF string as input and removes all occurrences of
/// the '.', '-' characters from it.
///
/// # Arguments
///
/// * `dirty` - The CPF string containing symbols to be removed.
///
/// # Returns
///
/// A new string with the specified symbols removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::remove_symbols;
///
/// assert_eq!(remove_symbols("123.456.789-01"), "12345678901");
/// assert_eq!(remove_symbols("987-654-321.01"), "98765432101");
/// ```
#[deprecated(note = "use `parse`")]
pub fn remove_symbols(dirty: &str) -> String {
    dirty.chars().filter(|c| *c != '.' && *c != '-').collect()
}

/// Format a CPF (Brazilian Individual Taxpayer Number) for display with visual aid symbols.
///
/// This function takes a numbers-only CPF string as input and adds standard
/// formatting visual aid symbols for display.
///
/// See [`format()`] to format without validating, or with options.
///
/// # Arguments
///
/// * `cpf` - A numbers-only CPF string.
///
/// # Returns
///
/// A formatted CPF string with standard visual aid symbols or None if the input is invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::format_cpf;
///
/// assert_eq!(format_cpf("82178537464"), Some("821.785.374-64".to_string()));
/// assert_eq!(format_cpf("55550207753"), Some("555.502.077-53".to_string()));
/// assert_eq!(format_cpf("12345678901"), None);
/// ```
#[deprecated(note = "use `format`")]
pub fn format_cpf(cpf: &str) -> Option<String> {
    if !validate(cpf) {
        return None;
    }

    Some(format!(
        "{}.{}.{}-{}",
        &cpf[0..3],
        &cpf[3..6],
        &cpf[6..9],
        &cpf[9..11]
    ))
}

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatCpfOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
    /// Hides the first three digits and the check digits. Default: `false`.
    pub obfuscate: Option<bool>,
}

/// Formats a CPF with the mask `000.000.000-00`, as far as the digits go.
///
/// Only the structure changes: unlike [`format_cpf`], it does not validate the
/// value (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::{format, FormatCpfOptions};
///
/// assert_eq!(format("82178537464", None), "821.785.374-64");
/// assert_eq!(format("8537464", None), "853.746.4");
/// assert_eq!(format("", None), "");
///
/// let options = FormatCpfOptions { pad: Some(true), ..Default::default() };
/// assert_eq!(format("8537464", Some(options)), "000.085.374-64");
///
/// let options = FormatCpfOptions { obfuscate: Some(true), ..Default::default() };
/// assert_eq!(format("82178537464", Some(options)), "***.785.374-**");
/// ```
pub fn format(value: &str, options: Option<FormatCpfOptions>) -> String {
    let options = options.unwrap_or_default();
    let pattern = if options.obfuscate.unwrap_or(false) {
        "***.000.000-**"
    } else {
        "000.000.000-00"
    };
    mask::apply(
        &mask::only_digits(value),
        pattern,
        options.pad.unwrap_or(false),
    )
}

/// Removes CPF formatting and keeps only digits, capped to 11 digits.
///
/// # Arguments
///
/// * `value` - A CPF string that may contain formatting symbols or other characters.
///
/// # Returns
///
/// A string with only the digits of `value`, capped to 11 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::parse;
///
/// assert_eq!(parse("943.895.751-04"), "94389575104");
/// assert_eq!(parse("94389575104123"), "94389575104");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(11)
        .collect()
}

// OPERATIONS
// ==========

/// Validate the checksum digits of a CPF.
///
/// This function checks whether the verifying checksum digits of the given CPF
/// match its base number. The input should be a digit string of the proper length.
///
/// # Arguments
///
/// * `cpf` - A numbers-only CPF string.
///
/// # Returns
///
/// `true` if the checksum digits are valid, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::validate;
///
/// assert_eq!(validate("82178537464"), true);
/// assert_eq!(validate("55550207753"), true);
/// assert_eq!(validate("00011122233"), false);
/// ```
pub fn validate(cpf: &str) -> bool {
    if !cpf.chars().all(|c| c.is_ascii_digit()) || cpf.len() != SIZE {
        return false;
    }

    if is_blacklisted(cpf) {
        return false;
    }

    is_valid_checksum(cpf)
}

/// Returns whether or not the verifying checksum digits of the given CPF
/// match its base number.
///
/// This function does not verify the existence of the CPF; it only
/// validates the format of the string.
///
/// Use [`validate`] to accept only the 11 bare digits.
///
/// # Arguments
///
/// * `cpf` - The CPF to be validated, with or without the mask. White space,
///   `.`, `-` and `/` are accepted between the printed groups, and white space
///   around the value.
///
/// # Returns
///
/// `true` if the checksum digits match the base number, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::is_valid;
///
/// assert_eq!(is_valid("82178537464"), true);
/// assert_eq!(is_valid("821.785.374-64"), true);
/// assert_eq!(is_valid("8217.85374-64"), false);
/// assert_eq!(is_valid("55550207753"), true);
/// assert_eq!(is_valid("00011122233"), false);
/// ```
pub fn is_valid(cpf: &str) -> bool {
    match mask::digit_groups(cpf, &[3, 3, 3, 2]) {
        Some(digits) => validate(&digits),
        None => false,
    }
}

/// Generate a random valid CPF (Brazilian Individual Taxpayer Number) digit string.
///
/// # Returns
///
/// A random valid CPF string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::{generate, is_valid};
///
/// let cpf = generate();
/// assert_eq!(cpf.len(), 11);
/// assert!(is_valid(&cpf));
/// ```
pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    let base = format!("{:09}", rng.gen_range(1..=999999999));
    let checksum = compute_checksum(&base);
    format!("{}{}", base, checksum)
}

/// Generates a random valid CPF whose ninth digit is the fiscal region of a
/// state.
///
/// The state code ignores case and surrounding spaces. A code that is not of a
/// state gives a CPF of any region, as [`generate`] does.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::{generate_for_state, is_valid};
///
/// let cpf = generate_for_state("SP");
/// assert!(is_valid(&cpf));
/// assert_eq!(&cpf[8..9], "8");
/// ```
pub fn generate_for_state(state_code: &str) -> String {
    let state_code = mask::trim(state_code).to_uppercase();
    let region = FISCAL_REGION_STATES
        .iter()
        .position(|states| states.contains(&state_code.as_str()));
    let mut rng = rand::thread_rng();

    loop {
        let region = region.unwrap_or_else(|| rng.gen_range(0..=9));
        let base = format!("{:08}{}", rng.gen_range(0..=99_999_999), region);
        let cpf = format!("{}{}", base, compute_checksum(&base));
        if is_valid(&cpf) {
            return cpf;
        }
    }
}

/// Compute the given position checksum digit for a CPF.
///
/// This function computes the specified position checksum digit for the CPF input.
/// The input needs to contain all elements previous to the position, or the
/// computation will yield the wrong result.
///
/// # Arguments
///
/// * `cpf` - A CPF string.
/// * `position` - The position to calculate the checksum digit for (10 or 11).
///
/// # Returns
///
/// The calculated checksum digit.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::hashdigit;
///
/// assert_eq!(hashdigit("52599927765", 11), 5);
/// assert_eq!(hashdigit("52599927765", 10), 6);
/// ```
pub fn hashdigit(cpf: &str, position: usize) -> usize {
    let sum: usize = cpf
        .chars()
        .take(position - 1)
        .enumerate()
        .map(|(i, c)| {
            let digit = c.to_digit(10).unwrap() as usize;
            let weight = position - i;
            digit * weight
        })
        .sum();

    let val = sum % 11;
    if val < 2 {
        0
    } else {
        11 - val
    }
}

/// Compute the checksum digits for a given CPF base number.
///
/// This function calculates the checksum digits for a given CPF base number.
/// The base number should be a digit string of adequate length (9 digits).
///
/// # Arguments
///
/// * `basenum` - A digit string of adequate length.
///
/// # Returns
///
/// The calculated checksum digits as a string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::compute_checksum;
///
/// assert_eq!(compute_checksum("335451269"), "51");
/// assert_eq!(compute_checksum("382916331"), "26");
/// ```
pub fn compute_checksum(basenum: &str) -> String {
    let digit1 = hashdigit(basenum, 10);
    let with_digit1 = format!("{}{}", basenum, digit1);
    let digit2 = hashdigit(&with_digit1, 11);

    format!("{}{}", digit1, digit2)
}

fn is_blacklisted(input: &str) -> bool {
    BLACKLIST.contains(&input)
}

fn is_valid_checksum(input: &str) -> bool {
    let digit1 = hashdigit(input, 10);
    let digit2 = hashdigit(input, 11);

    input.chars().nth(9).unwrap().to_digit(10).unwrap() == digit1 as u32
        && input.chars().nth(10).unwrap().to_digit(10).unwrap() == digit2 as u32
}

/// States of each Região Fiscal of the Receita Federal, sorted by state name.
/// The index is the 9th digit of the CPF (`0` is the 10th region).
///
/// Source: Receita Federal,
/// <https://www.gov.br/receitafederal/pt-br/composicao/srrf>.
const FISCAL_REGION_STATES: [&[&str]; 10] = [
    &["RS"],
    &["DF", "GO", "MT", "MS", "TO"],
    &["AC", "AP", "AM", "PA", "RO", "RR"],
    &["CE", "MA", "PI"],
    &["AL", "PB", "PE", "RN"],
    &["BA", "SE"],
    &["MG"],
    &["ES", "RJ"],
    &["SP"],
    &["PR", "SC"],
];

/// Parsed fields of a CPF, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct CpfInfo {
    pub base: String,
    pub fiscal_region: String,
    pub states: Vec<String>,
    pub check_digits: String,
}

/// Reads the fields of a CPF: the 8-digit base, the fiscal region digit with
/// its states, and the 2 check digits.
///
/// The fiscal region is the one of the address given at the first
/// registration, not the place of birth or of residence. `"0"` is the 10th
/// region.
///
/// # Arguments
///
/// * `cpf` - The CPF, with or without its mask: unlike [`is_valid`], spaces,
///   dots, hyphens and slashes between the groups are accepted.
///
/// # Returns
///
/// The fields, or `None` when the CPF is not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cpf::get_info;
///
/// let info = get_info("123.456.789-09").unwrap();
/// assert_eq!(info.base, "12345678");
/// assert_eq!(info.fiscal_region, "9");
/// assert_eq!(info.states, vec!["PR", "SC"]);
/// assert_eq!(info.check_digits, "09");
///
/// assert_eq!(get_info("00000000000"), None);
/// ```
pub fn get_info(cpf: &str) -> Option<CpfInfo> {
    if !is_valid(cpf) {
        return None;
    }

    let digits = mask::only_digits(cpf);
    let region: usize = digits[8..9].parse().ok()?;
    Some(CpfInfo {
        base: digits[0..8].to_string(),
        fiscal_region: digits[8..9].to_string(),
        states: FISCAL_REGION_STATES[region]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        check_digits: digits[9..].to_string(),
    })
}

#[cfg(test)]
#[allow(deprecated)] // the old names still work
mod tests {
    use super::*;

    #[test]
    fn test_remove_symbols() {
        assert_eq!(remove_symbols("00000000000"), "00000000000");
        assert_eq!(remove_symbols("123.456.789-10"), "12345678910");
        assert_eq!(remove_symbols("134..2435.-1892.-"), "13424351892");
        assert_eq!(remove_symbols("abc1230916*!*&#"), "abc1230916*!*&#");
        assert_eq!(
            remove_symbols("ab.c1.--.2-309.-1-.6-.*.-!*&#"),
            "abc1230916*!*&#"
        );
        assert_eq!(remove_symbols("...---..."), "");
    }

    #[test]
    fn test_format_cpf() {
        // Valid CPFs should be formatted
        assert_eq!(
            format_cpf("82178537464"),
            Some("821.785.374-64".to_string())
        );
        assert_eq!(
            format_cpf("55550207753"),
            Some("555.502.077-53".to_string())
        );
        assert_eq!(
            format_cpf("11144477735"),
            Some("111.444.777-35".to_string())
        );

        // Invalid CPFs should return None
        assert_eq!(format_cpf("00000000000"), None);
        assert_eq!(format_cpf("12345678901"), None);
        assert_eq!(format_cpf("1234567890"), None);
        assert_eq!(format_cpf("123456789012"), None);
    }

    #[test]
    fn test_validate() {
        // Valid CPFs
        assert!(validate("52513127765"));
        assert!(validate("52599927765"));
        assert!(validate("82178537464"));
        assert!(validate("55550207753"));

        // Invalid CPFs
        assert!(!validate("00000000000"));
        assert!(!validate("11111111111"));
        assert!(!validate("12345678901"));
        assert!(!validate("123456789"));
        assert!(!validate("12345678901a"));
    }

    #[test]
    fn test_is_valid() {
        // Valid CPFs
        assert!(is_valid("96271845860"));
        assert!(is_valid("40364478829"));
        assert!(is_valid("11144477735"));
        assert!(is_valid("82178537464"));
        assert!(is_valid("55550207753"));

        // Invalid CPFs - wrong length
        assert!(!is_valid("1"));
        assert!(!is_valid("123456789"));
        assert!(!is_valid("123456789012"));

        // Invalid CPFs - non-digits
        assert!(!is_valid("1112223334-"));

        // Invalid CPFs - blacklisted sequences
        for input in BLACKLIST.iter() {
            assert!(!is_valid(input));
        }

        // Invalid CPFs - wrong checksum
        assert!(!is_valid("11144477705"));
        assert!(!is_valid("11144477732"));
        assert!(!is_valid("11111111215"));
    }

    #[test]
    fn test_generate() {
        // Test that generate creates valid CPFs
        for _ in 0..1000 {
            let cpf = generate();
            assert_eq!(cpf.len(), 11);
            assert!(is_valid(&cpf));
            assert!(cpf.chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[test]
    fn test_hashdigit() {
        assert_eq!(hashdigit("000000000", 10), 0);
        assert_eq!(hashdigit("0000000000", 11), 0);
        assert_eq!(hashdigit("52513127765", 10), 6);
        assert_eq!(hashdigit("52513127765", 11), 5);
        assert_eq!(hashdigit("52599927765", 10), 6);
        assert_eq!(hashdigit("52599927765", 11), 5);
    }

    #[test]
    fn test_compute_checksum() {
        assert_eq!(compute_checksum("000000000"), "00");
        assert_eq!(compute_checksum("525131277"), "65");
        assert_eq!(compute_checksum("335451269"), "51");
        assert_eq!(compute_checksum("382916331"), "26");
    }

    #[test]
    fn test_is_blacklisted() {
        assert!(is_blacklisted("00000000000"));
        assert!(is_blacklisted("11111111111"));
        assert!(is_blacklisted("99999999999"));
        assert!(!is_blacklisted("12345678901"));
    }

    #[test]
    fn test_is_valid_checksum() {
        // Valid checksums
        assert!(is_valid_checksum("11144477735"));
        assert!(is_valid_checksum("96271845860"));

        // Invalid checksums
        assert!(!is_valid_checksum("11144477705"));
        assert!(!is_valid_checksum("11144477732"));
    }

    #[test]
    fn test_edge_cases() {
        // Empty string
        assert!(!is_valid(""));

        // Special characters
        assert!(!is_valid("!@#$%^&*()_"));

        // Mixed valid and invalid
        assert!(!is_valid("111444777a5"));
    }

    #[test]
    fn test_format_with_symbols() {
        // Test that formatting after removing symbols works
        let cpf_with_symbols = "821.785.374-64";
        let cpf_clean = remove_symbols(cpf_with_symbols);
        assert_eq!(format_cpf(&cpf_clean), Some("821.785.374-64".to_string()));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("943.895.751-04"), "94389575104");
        assert_eq!(parse("94389575104"), "94389575104");
        assert_eq!(parse("943.?ABC895.751-04abc"), "94389575104");
        assert_eq!(parse(""), "");
        assert_eq!(parse("94389575104123"), "94389575104");
    }

    #[test]
    fn test_generate_uniqueness() {
        // Test that generate creates different CPFs
        let cpf1 = generate();
        let cpf2 = generate();
        let cpf3 = generate();

        // While theoretically they could be the same, the probability is very low
        // Just check they're all valid
        assert!(is_valid(&cpf1));
        assert!(is_valid(&cpf2));
        assert!(is_valid(&cpf3));
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "123.456.789-09",
                Some(CpfInfo {
                    base: "12345678".to_string(),
                    fiscal_region: "9".to_string(),
                    states: vec!["PR".to_string(), "SC".to_string()],
                    check_digits: "09".to_string(),
                }),
            ),
            ("12345678900", None),
            (
                "12345678909",
                Some(CpfInfo {
                    base: "12345678".to_string(),
                    fiscal_region: "9".to_string(),
                    states: vec!["PR".to_string(), "SC".to_string()],
                    check_digits: "09".to_string(),
                }),
            ),
            (
                "40152673113",
                Some(CpfInfo {
                    base: "40152673".to_string(),
                    fiscal_region: "1".to_string(),
                    states: vec![
                        "DF".to_string(),
                        "GO".to_string(),
                        "MT".to_string(),
                        "MS".to_string(),
                        "TO".to_string(),
                    ],
                    check_digits: "13".to_string(),
                }),
            ),
            (
                "73091462200",
                Some(CpfInfo {
                    base: "73091462".to_string(),
                    fiscal_region: "2".to_string(),
                    states: vec![
                        "AC".to_string(),
                        "AP".to_string(),
                        "AM".to_string(),
                        "PA".to_string(),
                        "RO".to_string(),
                        "RR".to_string(),
                    ],
                    check_digits: "00".to_string(),
                }),
            ),
            (
                "20581746317",
                Some(CpfInfo {
                    base: "20581746".to_string(),
                    fiscal_region: "3".to_string(),
                    states: vec!["CE".to_string(), "MA".to_string(), "PI".to_string()],
                    check_digits: "17".to_string(),
                }),
            ),
            (
                "91827364483",
                Some(CpfInfo {
                    base: "91827364".to_string(),
                    fiscal_region: "4".to_string(),
                    states: vec![
                        "AL".to_string(),
                        "PB".to_string(),
                        "PE".to_string(),
                        "RN".to_string(),
                    ],
                    check_digits: "83".to_string(),
                }),
            ),
            (
                "56473829598",
                Some(CpfInfo {
                    base: "56473829".to_string(),
                    fiscal_region: "5".to_string(),
                    states: vec!["BA".to_string(), "SE".to_string()],
                    check_digits: "98".to_string(),
                }),
            ),
            (
                "37192048631",
                Some(CpfInfo {
                    base: "37192048".to_string(),
                    fiscal_region: "6".to_string(),
                    states: vec!["MG".to_string()],
                    check_digits: "31".to_string(),
                }),
            ),
            (
                "84620513717",
                Some(CpfInfo {
                    base: "84620513".to_string(),
                    fiscal_region: "7".to_string(),
                    states: vec!["ES".to_string(), "RJ".to_string()],
                    check_digits: "17".to_string(),
                }),
            ),
            (
                "15937264819",
                Some(CpfInfo {
                    base: "15937264".to_string(),
                    fiscal_region: "8".to_string(),
                    states: vec!["SP".to_string()],
                    check_digits: "19".to_string(),
                }),
            ),
            (
                "60248175920",
                Some(CpfInfo {
                    base: "60248175".to_string(),
                    fiscal_region: "9".to_string(),
                    states: vec!["PR".to_string(), "SC".to_string()],
                    check_digits: "20".to_string(),
                }),
            ),
            (
                "48301692065",
                Some(CpfInfo {
                    base: "48301692".to_string(),
                    fiscal_region: "0".to_string(),
                    states: vec!["RS".to_string()],
                    check_digits: "65".to_string(),
                }),
            ),
            (
                "280012389-38",
                Some(CpfInfo {
                    base: "28001238".to_string(),
                    fiscal_region: "9".to_string(),
                    states: vec!["PR".to_string(), "SC".to_string()],
                    check_digits: "38".to_string(),
                }),
            ),
            (
                " 111 444 777 35\n",
                Some(CpfInfo {
                    base: "11144477".to_string(),
                    fiscal_region: "7".to_string(),
                    states: vec!["ES".to_string(), "RJ".to_string()],
                    check_digits: "35".to_string(),
                }),
            ),
            ("00000000000", None),
            ("111.111.111-11", None),
            ("1234567890", None),
            ("123456789090", None),
            ("123.456.789-09a", None),
            ("123_456_789_09", None),
            ("", None),
            ("__proto__", None),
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
    fn test_get_info_of_generated_cpfs() {
        for _ in 0..200 {
            let cpf = generate();
            let info = get_info(&cpf).unwrap();
            assert_eq!(
                info.base.clone() + &info.fiscal_region + &info.check_digits,
                cpf
            );
            assert!(!info.states.is_empty(), "{cpf}");
            assert_eq!(get_info(&format_cpf(&cpf).unwrap()), Some(info));
        }
        let states: usize = FISCAL_REGION_STATES.iter().map(|s| s.len()).sum();
        assert_eq!(states, 27);
    }

    #[test]
    fn test_format() {
        assert_eq!(format("82178537464", None), "821.785.374-64");
        assert_eq!(format("821.785.374-64", None), "821.785.374-64");
        assert_eq!(format("8217853746499", None), "821.785.374-64");
        assert_eq!(format("8537464", None), "853.746.4");
        assert_eq!(format("", None), "");
        assert_eq!(format("abc", None), "");

        let pad = || {
            Some(FormatCpfOptions {
                pad: Some(true),
                ..Default::default()
            })
        };
        assert_eq!(format("8537464", pad()), "000.085.374-64");
        assert_eq!(format("", pad()), "");

        let hidden = Some(FormatCpfOptions {
            obfuscate: Some(true),
            ..Default::default()
        });
        assert_eq!(format("82178537464", hidden), "***.785.374-**");
    }

    #[test]
    fn test_generate_for_state() {
        for (region, states) in FISCAL_REGION_STATES.iter().enumerate() {
            for state in *states {
                let cpf = generate_for_state(state);
                assert!(is_valid(&cpf), "{}", cpf);
                assert_eq!(cpf[8..9], region.to_string());
            }
        }
        assert_eq!(&generate_for_state(" sp ")[8..9], "8");
        assert!(is_valid(&generate_for_state("XX")));
        assert!(is_valid(&generate_for_state("")));
    }

    #[test]
    fn test_is_valid_with_mask() {
        assert!(is_valid("111.444.777-35"));
        assert!(is_valid(" 111 444 777/35\n"));
        assert!(!is_valid("1114.44.777-35"));
        assert!(!is_valid("111.444.777-35."));
        assert!(!is_valid("111_444_777-35"));
        assert!(!is_valid("111.111.111-11"));
        assert!(!validate("111.444.777-35"));
        assert_eq!(format_cpf("111.444.777-35"), None);
    }
}
