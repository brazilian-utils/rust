use crate::mask;
use rand::Rng;

const SIZE: usize = 14;

// FORMATTING
// ==========

/// Removes specific symbols from a CNPJ (Brazilian Company Registration Number) string.
///
/// This function takes a CNPJ string as input and removes all occurrences of
/// the '.', '/' and '-' characters from it.
///
/// # Arguments
///
/// * `dirty` - The CNPJ string containing symbols to be removed.
///
/// # Returns
///
/// A new string with the specified symbols removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::remove_symbols;
///
/// assert_eq!(remove_symbols("12.345.678/9012-34"), "12345678901234");
/// assert_eq!(remove_symbols("98.765.432/1098-76"), "98765432109876");
/// ```
#[deprecated(note = "use `parse`")]
pub fn remove_symbols(dirty: &str) -> String {
    dirty
        .chars()
        .filter(|c| *c != '.' && *c != '/' && *c != '-')
        .collect()
}

/// Formats a CNPJ (Brazilian Company Registration Number) string for visual display.
///
/// This function takes a CNPJ string as input, validates its format, and
/// formats it with standard visual aid symbols for display purposes.
///
/// See [`format()`] to format without validating, or with options.
///
/// # Arguments
///
/// * `cnpj` - The CNPJ string to be formatted for display.
///
/// # Returns
///
/// The formatted CNPJ with visual aid symbols if it's valid, None if it's not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::format_cnpj;
///
/// assert_eq!(format_cnpj("03560714000142"), Some("03.560.714/0001-42".to_string()));
/// assert_eq!(format_cnpj("98765432100100"), None);
/// ```
#[deprecated(note = "use `format`")]
pub fn format_cnpj(cnpj: &str) -> Option<String> {
    if !validate(cnpj) {
        return None;
    }

    Some(format!(
        "{}.{}.{}/{}-{}",
        &cnpj[0..2],
        &cnpj[2..5],
        &cnpj[5..8],
        &cnpj[8..12],
        &cnpj[12..14]
    ))
}

/// Options of [`format()`].
#[derive(Debug, Clone, Default)]
pub struct FormatCnpjOptions {
    /// `1` (the default) keeps only digits; `2` also keeps letters, for the
    /// alphanumeric CNPJ of IN RFB 2.119.
    pub version: Option<u8>,
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
    /// Hides the first two digits and the check digits. Default: `false`.
    pub obfuscate: Option<bool>,
}

/// Formats a CNPJ with the mask `00.000.000/0000-00`, as far as the digits go.
///
/// Only the structure changes: unlike [`format_cnpj`], it does not validate the
/// value (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::{format, FormatCnpjOptions};
///
/// assert_eq!(format("03560714000142", None), "03.560.714/0001-42");
/// assert_eq!(format("3560714000142", None), "35.607.140/0014-2");
/// assert_eq!(format("", None), "");
///
/// let options = FormatCnpjOptions { pad: Some(true), ..Default::default() };
/// assert_eq!(format("3560714000142", Some(options)), "03.560.714/0001-42");
///
/// let options = FormatCnpjOptions { obfuscate: Some(true), ..Default::default() };
/// assert_eq!(format("03560714000142", Some(options)), "**.560.714/0001-**");
/// ```
pub fn format(value: &str, options: Option<FormatCnpjOptions>) -> String {
    let options = options.unwrap_or_default();
    let pattern = if options.obfuscate.unwrap_or(false) {
        "**.000.000/0000-**"
    } else {
        "00.000.000/0000-00"
    };
    mask::apply(
        &sanitize(value, options.version),
        pattern,
        options.pad.unwrap_or(false),
    )
}

/// Removes CNPJ formatting and returns the normalized value (digits only),
/// capped to 14 characters.
///
/// # Arguments
///
/// * `value` - A CNPJ string that may contain formatting symbols or other characters.
///
/// # Returns
///
/// A string with only the digits of `value`, capped to 14 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::parse;
///
/// assert_eq!(parse("46.843.485/0001-86"), "46843485000186");
/// assert_eq!(parse("46843485000186123"), "46843485000186");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(14)
        .collect()
}

/// Keeps the characters that a CNPJ of `version` can have, in upper case.
fn sanitize(value: &str, version: Option<u8>) -> String {
    if version == Some(2) {
        value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect()
    } else {
        mask::only_digits(value)
    }
}

/// Removes CNPJ formatting like [`parse`], for a given version of the CNPJ.
///
/// `version` is `1` (the default, digits only) or `2` (the alphanumeric format
/// of IN RFB 2.119, which keeps letters, in upper case).
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::parse_with_version;
///
/// assert_eq!(parse_with_version("12.abc.345/01de-35", Some(2)), "12ABC34501DE35");
/// assert_eq!(parse_with_version("46.843.485/0001-86", None), "46843485000186");
/// ```
pub fn parse_with_version(value: &str, version: Option<u8>) -> String {
    sanitize(value, version).chars().take(SIZE).collect()
}

// OPERATIONS
// ==========

/// Validates a CNPJ (Brazilian Company Registration Number) by comparing its
/// verifying checksum digits to its base number.
///
/// This function checks the validity of a CNPJ by comparing its verifying
/// checksum digits to its base number. The input should be a string of digits
/// with the appropriate length.
///
/// # Arguments
///
/// * `cnpj` - The CNPJ to be validated.
///
/// # Returns
///
/// `true` if the checksum digits match the base number, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::validate;
///
/// assert_eq!(validate("03560714000142"), true);
/// assert_eq!(validate("00111222000133"), false);
/// ```
pub fn validate(cnpj: &str) -> bool {
    if !cnpj.chars().all(|c| c.is_ascii_digit()) || cnpj.len() != SIZE {
        return false;
    }

    // Check if all digits are the same
    if cnpj.chars().all(|c| c == cnpj.chars().next().unwrap()) {
        return false;
    }

    // Validate both checksum digits
    let digit_13 = hashdigit(cnpj, 13);
    let digit_14 = hashdigit(cnpj, 14);

    cnpj.chars().nth(12).unwrap().to_digit(10).unwrap() == digit_13 as u32
        && cnpj.chars().nth(13).unwrap().to_digit(10).unwrap() == digit_14 as u32
}

/// The 12-character alphanumeric weights (positions 0-11) used to compute
/// the first check digit of a v2 (IN RFB 2.119) CNPJ.
const ALNUM_WEIGHTS_1: [u32; 12] = [5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];

/// The 13-character alphanumeric weights (positions 0-12, i.e. including the
/// just-computed first check digit) used to compute the second check digit
/// of a v2 (IN RFB 2.119) CNPJ.
const ALNUM_WEIGHTS_2: [u32; 13] = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];

/// The alphanumeric alphabet used by the base of a v2 CNPJ.
const ALNUM_ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// Value of a single alphanumeric CNPJ character: `ascii_code - 48`, so
/// `'0'..'9'` map to `0..9` and `'A'..'Z'` map to `17..42`. Returns `None` for
/// anything outside `0-9A-Z` (the caller must upper-case first).
fn alnum_char_value(c: char) -> Option<u32> {
    if c.is_ascii_digit() || c.is_ascii_uppercase() {
        Some(c as u32 - '0' as u32)
    } else {
        None
    }
}

/// Computes a modulus-11 check digit over `chars`, weighted by `weights`
/// (same rule as [`hashdigit`], generalized to alphanumeric characters).
fn alnum_check_digit(chars: &[char], weights: &[u32]) -> u32 {
    let sum: u32 = chars
        .iter()
        .zip(weights.iter())
        .map(|(c, w)| alnum_char_value(*c).unwrap_or(0) * w)
        .sum();
    let remainder = sum % 11;
    if remainder < 2 {
        0
    } else {
        11 - remainder
    }
}

/// Validates a 14-character CNPJ under the v2 (IN RFB 2.119) alphanumeric
/// format: the first 12 characters may be digits or uppercase letters, and
/// the 2 check digits (always numeric) are a modulus-11 checksum over the
/// preceding characters, treating each as `ascii_code - 48`.
fn is_valid_checksum_alnum(cnpj: &str) -> bool {
    if cnpj.len() != SIZE {
        return false;
    }

    let upper: Vec<char> = cnpj.chars().map(|c| c.to_ascii_uppercase()).collect();
    if !upper
        .iter()
        .all(|c: &char| c.is_ascii_digit() || c.is_ascii_uppercase())
    {
        return false;
    }

    // The check digits themselves are always numeric.
    if !upper[12].is_ascii_digit() || !upper[13].is_ascii_digit() {
        return false;
    }

    let dv1 = alnum_check_digit(&upper[0..12], &ALNUM_WEIGHTS_1);
    let dv2 = alnum_check_digit(&upper[0..13], &ALNUM_WEIGHTS_2);

    upper[12].to_digit(10) == Some(dv1) && upper[13].to_digit(10) == Some(dv2)
}

/// Returns whether or not the verifying checksum digits of the given CNPJ
/// match its base number.
///
/// This function does not verify the existence of the CNPJ; it only
/// validates the format of the string.
///
/// Use [`validate`] to accept only the 14 bare digits.
///
/// # Arguments
///
/// * `cnpj` - The CNPJ to be validated, with or without the mask. White space,
///   `.`, `-` and `/` are accepted between the printed groups, and white space
///   around the value.
/// * `version` - The CNPJ format: `1` (the default, numeric-only) or `2`
///   (the alphanumeric format of IN RFB 2.119, which additionally accepts
///   letters in the first 12 characters).
///
/// # Returns
///
/// `true` if the checksum digits match the base number, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::is_valid;
///
/// assert_eq!(is_valid("03560714000142", None), true);
/// assert_eq!(is_valid("03.560.714/0001-42", None), true);
/// assert_eq!(is_valid("00111222000133", None), false);
/// ```
pub fn is_valid(cnpj: &str, version: Option<u8>) -> bool {
    let characters = match mask::groups(cnpj, &[2, 3, 3, 4, 2]) {
        Some(characters) => characters,
        None => return false,
    };

    if characters.bytes().all(|b| b.is_ascii_digit()) {
        validate(&characters)
    } else {
        version == Some(2) && is_valid_checksum_alnum(&characters)
    }
}

/// The branch number, or a random one when it is missing or outside 1 to 9999.
fn branch_or_random(branch: Option<u32>) -> String {
    let number = branch
        .filter(|number| (1..=9999).contains(number))
        .unwrap_or_else(|| rand::thread_rng().gen_range(1..=9999));
    format!("{:04}", number)
}

/// Generates a random valid numeric (v1) CNPJ digit string.
///
/// An optional branch number parameter can be given; it defaults to 1.
fn generate_numeric(branch: Option<u32>) -> String {
    let mut rng = rand::thread_rng();
    loop {
        let base = format!(
            "{:08}{}",
            rng.gen_range(0..=99_999_999),
            branch_or_random(branch)
        );
        if !mask::is_repeated(&base) {
            return format!("{}{}", base, compute_checksum(&base));
        }
    }
}

/// Computes the 2 check digits for a 12-character alphanumeric CNPJ base
/// (v2, IN RFB 2.119).
fn compute_checksum_alnum(base12: &str) -> String {
    let mut chars: Vec<char> = base12.chars().map(|c| c.to_ascii_uppercase()).collect();
    let dv1 = alnum_check_digit(&chars, &ALNUM_WEIGHTS_1);
    chars.push(std::char::from_digit(dv1, 10).unwrap());
    let dv2 = alnum_check_digit(&chars, &ALNUM_WEIGHTS_2);
    format!("{}{}", dv1, dv2)
}

/// Generates a random valid alphanumeric (v2, IN RFB 2.119) CNPJ string: 8
/// random alphanumeric characters, followed by a 4-digit zero-padded branch
/// number (1-9999, random when `branch` is not given), followed by the 2
/// computed check digits.
fn generate_alnum(branch: Option<u32>) -> String {
    let mut rng = rand::thread_rng();
    let mut characters = |length: usize| -> String {
        (0..length)
            .map(|_| ALNUM_ALPHABET[rng.gen_range(0..ALNUM_ALPHABET.len())] as char)
            .collect()
    };

    loop {
        let root = characters(8);
        let branch = match branch {
            Some(number) if (1..=9999).contains(&number) => format!("{:04}", number),
            _ => characters(4),
        };
        let base = format!("{}{}", root, branch);
        if branch != "0000" && !mask::is_repeated(&base) {
            return format!("{}{}", base, compute_checksum_alnum(&base));
        }
    }
}

/// Generates a random valid CNPJ digit string.
///
/// The branch is random when it is missing or outside 1 to 9999. In the
/// alphanumeric (v2) format, a random branch may have letters.
///
/// # Arguments
///
/// * `branch` - An optional branch number to be included in the CNPJ.
/// * `version` - The CNPJ format to generate: `1` (the default, numeric-only)
///   or `2` (the alphanumeric format of IN RFB 2.119).
///
/// # Returns
///
/// A randomly generated valid CNPJ string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::{generate, is_valid};
///
/// let cnpj = generate(Some(1), None);
/// assert!(is_valid(&cnpj, None));
///
/// let cnpj2 = generate(None, None);
/// assert!(is_valid(&cnpj2, None));
///
/// let cnpj3 = generate(None, Some(2));
/// assert!(is_valid(&cnpj3, Some(2)));
/// ```
pub fn generate(branch: Option<u32>, version: Option<u8>) -> String {
    match version.unwrap_or(1) {
        2 => generate_alnum(branch),
        _ => generate_numeric(branch),
    }
}

/// Calculates the checksum digit at the given position for the provided CNPJ.
///
/// The input must contain all elements before position.
///
/// # Arguments
///
/// * `cnpj` - The CNPJ for which the checksum digit is calculated.
/// * `position` - The position of the checksum digit to be calculated (13 or 14).
///
/// # Returns
///
/// The calculated checksum digit.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::hashdigit;
///
/// assert_eq!(hashdigit("12345678901234", 13), 3);
/// assert_eq!(hashdigit("00000000000000", 13), 0);
/// ```
pub fn hashdigit(cnpj: &str, position: usize) -> usize {
    let weights: Vec<usize> = if position == 13 {
        vec![5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]
    } else {
        vec![6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]
    };

    let sum: usize = cnpj
        .chars()
        .take(position - 1)
        .enumerate()
        .map(|(i, c)| c.to_digit(10).unwrap() as usize * weights[i])
        .sum();

    let remainder = sum % 11;
    if remainder < 2 {
        0
    } else {
        11 - remainder
    }
}

/// Calculates the verifying checksum digits for a given CNPJ base number.
///
/// This function computes the verifying checksum digits for a provided CNPJ
/// base number. The `basenum` should be a digit-string of the appropriate length.
///
/// # Arguments
///
/// * `basenum` - The base number of the CNPJ for which verifying checksum digits are calculated.
///
/// # Returns
///
/// The verifying checksum digits as a string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::compute_checksum;
///
/// assert_eq!(compute_checksum("123456789012"), "30");
/// assert_eq!(compute_checksum("000000000000"), "00");
/// ```
pub fn compute_checksum(basenum: &str) -> String {
    let digit1 = hashdigit(basenum, 13);
    let with_digit1 = format!("{}{}", basenum, digit1);
    let digit2 = hashdigit(&with_digit1, 14);

    format!("{}{}", digit1, digit2)
}

/// Parsed fields of a CNPJ, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct CnpjInfo {
    pub root: String,
    pub branch: String,
    pub check_digits: String,
    pub is_initial_headquarters: bool,
}

/// Reads the fields of a CNPJ: root, branch and check digits, and whether the
/// branch is `0001`.
///
/// `is_initial_headquarters` tells the headquarters (matriz) only at the time
/// the CNPJ was created: a branch can become the headquarters later without
/// changing its number.
///
/// # Arguments
///
/// * `cnpj` - The CNPJ, with or without its mask: unlike [`is_valid`], spaces,
///   dots, hyphens and slashes between the groups are accepted.
/// * `version` - The CNPJ format, as in [`is_valid`]: `1` (the default,
///   numeric-only) or `2` (numeric or alphanumeric).
///
/// # Returns
///
/// The fields, in upper case, or `None` when the CNPJ is not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::cnpj::get_info;
///
/// let info = get_info("03.560.714/0001-42", None).unwrap();
/// assert_eq!(info.root, "03560714");
/// assert_eq!(info.branch, "0001");
/// assert_eq!(info.check_digits, "42");
/// assert!(info.is_initial_headquarters);
///
/// assert_eq!(get_info("00000000000000", None), None);
/// ```
pub fn get_info(cnpj: &str, version: Option<u8>) -> Option<CnpjInfo> {
    if !is_valid(cnpj, version) {
        return None;
    }

    let clean = mask::only_alphanumerics(cnpj);

    Some(CnpjInfo {
        root: clean[0..8].to_string(),
        branch: clean[8..12].to_string(),
        check_digits: clean[12..].to_string(),
        is_initial_headquarters: &clean[8..12] == "0001",
    })
}

#[cfg(test)]
#[allow(deprecated)] // the old names still work
mod tests {
    use super::*;

    #[test]
    fn test_remove_symbols() {
        assert_eq!(remove_symbols("00000000000"), "00000000000");
        assert_eq!(remove_symbols("12.345.678/0001-90"), "12345678000190");
        assert_eq!(remove_symbols("134..2435/.-1892.-"), "13424351892");
        assert_eq!(remove_symbols("abc1230916*!*&#"), "abc1230916*!*&#");
        assert_eq!(
            remove_symbols("ab.c1.--.2-3/09.-1-./6/-.*.-!*&#"),
            "abc1230916*!*&#"
        );
        assert_eq!(remove_symbols("/...---.../"), "");
    }

    #[test]
    fn test_format_cnpj() {
        // Valid CNPJs should be formatted
        assert_eq!(
            format_cnpj("03560714000142"),
            Some("03.560.714/0001-42".to_string())
        );
        assert_eq!(
            format_cnpj("01838723000127"),
            Some("01.838.723/0001-27".to_string())
        );
        assert_eq!(
            format_cnpj("34665388000161"),
            Some("34.665.388/0001-61".to_string())
        );

        // Invalid CNPJs should return None
        assert_eq!(format_cnpj("98765432100100"), None);
        assert_eq!(format_cnpj("00111222000133"), None);
        assert_eq!(format_cnpj("00000000000000"), None);
        assert_eq!(format_cnpj("12345"), None);
    }

    #[test]
    fn test_validate() {
        // Valid CNPJs
        assert!(validate("34665388000161"));
        assert!(validate("03560714000142"));
        assert!(validate("01838723000127"));

        // Invalid CNPJs
        assert!(!validate("52599927000100"));
        assert!(!validate("00000000000"));
        assert!(!validate("00000000000000"));
        assert!(!validate("11111111111111"));
        assert!(!validate("00111222000133"));
    }

    #[test]
    fn test_is_valid() {
        // When CNPJ's len is different of 14, returns False
        assert!(!is_valid("1", None));

        // When CNPJ does not contain only digits, returns False
        assert!(!is_valid("1112223334445-", None));

        // When CNPJ has only the same digit, returns false
        assert!(!is_valid("11111111111111", None));

        // When rest_1 is lt 2 and the 13th digit is not 0, returns False
        assert!(!is_valid("1111111111315", None));

        // When rest_1 is gte 2 and the 13th digit is not (11 - rest), returns False
        assert!(!is_valid("1111111111115", None));

        // When rest_2 is lt 2 and the 14th digit is not 0, returns False
        assert!(!is_valid("11111111121205", None));

        // When rest_2 is gte 2 and the 14th digit is not (11 - rest), returns False
        assert!(!is_valid("11111111113105", None));

        // When CNPJ is valid
        assert!(is_valid("34665388000161", None));
        assert!(is_valid("01838723000127", None));
    }

    #[test]
    fn test_generate() {
        // Test that generate creates valid CNPJs
        for _ in 0..1000 {
            let cnpj = generate(None, None);
            assert!(is_valid(&cnpj, None));
            assert_eq!(cnpj.len(), 14);
        }

        // Test with specific branch numbers
        for branch in [1, 100, 1234, 9999] {
            let cnpj = generate(Some(branch), None);
            assert!(is_valid(&cnpj, None));
            assert_eq!(cnpj.len(), 14);
        }
    }

    #[test]
    fn test_v2_alnum_round_trip() {
        // A v2-generated CNPJ must validate as v2.
        for _ in 0..200 {
            let cnpj = generate(None, Some(2));
            assert_eq!(cnpj.len(), 14);
            assert!(is_valid(&cnpj, Some(2)));
        }

        // Specific branch numbers still work for v2.
        for branch in [1, 100, 1234, 9999] {
            let cnpj = generate(Some(branch), Some(2));
            assert!(is_valid(&cnpj, Some(2)));
            assert_eq!(&cnpj[8..12], format!("{:04}", branch));
        }
    }

    #[test]
    fn test_v1_rejects_alnum() {
        // The default (v1, numeric-only) path must keep rejecting
        // alphanumeric strings, even ones that are valid v2 CNPJs.
        let alnum_cnpj = generate(None, Some(2));
        assert!(!is_valid(&alnum_cnpj, None));
        assert!(!is_valid(&alnum_cnpj, Some(1)));
        assert!(!is_valid("12ABC34501DE35", None));
    }

    #[test]
    fn test_v2_checksum_matches_known_base() {
        // Base "12ABC34501DE" (12 chars). Check digits computed by hand
        // following the same rule as Go's `isValidChecksumAlnum` /
        // `GenerateChecksumAlnum` (ascii_code - 48 per character, weights
        // [5,4,3,2,9,8,7,6,5,4,3,2] then [6,5,4,3,2,9,8,7,6,5,4,3,2], mod 11):
        // dv1 = 3, dv2 = 5, so the full CNPJ is "12ABC34501DE35".
        let base = "12ABC34501DE";
        let checksum = compute_checksum_alnum(base);
        assert_eq!(checksum, "35");

        let cnpj = format!("{}{}", base, checksum);
        assert_eq!(cnpj, "12ABC34501DE35");
        assert!(is_valid_checksum_alnum(&cnpj));
        assert!(is_valid(&cnpj, Some(2)));
    }

    #[test]
    fn test_hashdigit() {
        assert_eq!(hashdigit("00000000000000", 13), 0);
        assert_eq!(hashdigit("00000000000000", 14), 0);
        assert_eq!(hashdigit("52513127000292", 13), 9);
        assert_eq!(hashdigit("52513127000292", 14), 9);
        assert_eq!(hashdigit("12345678901234", 13), 3);
    }

    #[test]
    fn test_compute_checksum() {
        assert_eq!(compute_checksum("000000000000"), "00");
        assert_eq!(compute_checksum("525131270002"), "99");
        assert_eq!(compute_checksum("123456789012"), "30");
    }

    #[test]
    fn test_edge_cases() {
        // Empty string
        assert!(!is_valid("", None));

        // Too short
        assert!(!is_valid("123456789012", None));

        // Too long
        assert!(!is_valid("123456789012345", None));

        // Contains letters
        assert!(!is_valid("1234567890123a", None));

        // All same digit
        assert!(!is_valid("00000000000000", None));
        assert!(!is_valid("99999999999999", None));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("46.843.485/0001-86"), "46843485000186");
        assert_eq!(parse("46843485000186"), "46843485000186");
        assert_eq!(parse("46.?ABC843.485/0001-86abc"), "46843485000186");
        assert_eq!(parse(""), "");
        assert_eq!(parse("46843485000186123"), "46843485000186");
    }

    #[test]
    fn test_generate_with_random_branch() {
        for branch in [None, Some(0), Some(10000)] {
            for version in [1, 2] {
                let branches: std::collections::HashSet<String> = (0..50)
                    .map(|_| generate(branch, Some(version)))
                    .inspect(|cnpj| assert!(is_valid(cnpj, Some(version)), "{}", cnpj))
                    .map(|cnpj| cnpj[8..12].to_string())
                    .collect();
                assert!(branches.len() > 1);
                assert!(!branches.contains("0000"));
            }
        }
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, Option<u8>, _)> = vec![
            (
                "12.345.678/0001-95",
                None,
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "0001".to_string(),
                    check_digits: "95".to_string(),
                    is_initial_headquarters: true,
                }),
            ),
            (
                "12.abc.345/01de-35",
                Some(2),
                Some(CnpjInfo {
                    root: "12ABC345".to_string(),
                    branch: "01DE".to_string(),
                    check_digits: "35".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            ("12.ABC.345/01DE-35", None, None),
            (
                "12345678000195",
                None,
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "0001".to_string(),
                    check_digits: "95".to_string(),
                    is_initial_headquarters: true,
                }),
            ),
            (
                "12345678000276",
                None,
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "0002".to_string(),
                    check_digits: "76".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            (
                "00000001000136",
                None,
                Some(CnpjInfo {
                    root: "00000001".to_string(),
                    branch: "0001".to_string(),
                    check_digits: "36".to_string(),
                    is_initial_headquarters: true,
                }),
            ),
            (
                "  12 345 678 0002 76  ",
                None,
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "0002".to_string(),
                    check_digits: "76".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            (
                "12.345.678/0001-95",
                Some(2),
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "0001".to_string(),
                    check_digits: "95".to_string(),
                    is_initial_headquarters: true,
                }),
            ),
            (
                "12345678000195",
                Some(3),
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "0001".to_string(),
                    check_digits: "95".to_string(),
                    is_initial_headquarters: true,
                }),
            ),
            (
                "12.ABC.345/01DE-35",
                Some(2),
                Some(CnpjInfo {
                    root: "12ABC345".to_string(),
                    branch: "01DE".to_string(),
                    check_digits: "35".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            (
                "12abc34501de35",
                Some(2),
                Some(CnpjInfo {
                    root: "12ABC345".to_string(),
                    branch: "01DE".to_string(),
                    check_digits: "35".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            (
                "AB.12C.D34/0001-84",
                Some(2),
                Some(CnpjInfo {
                    root: "AB12CD34".to_string(),
                    branch: "0001".to_string(),
                    check_digits: "84".to_string(),
                    is_initial_headquarters: true,
                }),
            ),
            (
                "AA345678/000A-29",
                Some(2),
                Some(CnpjInfo {
                    root: "AA345678".to_string(),
                    branch: "000A".to_string(),
                    check_digits: "29".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            (
                "12.345.678/000A-08",
                Some(2),
                Some(CnpjInfo {
                    root: "12345678".to_string(),
                    branch: "000A".to_string(),
                    check_digits: "08".to_string(),
                    is_initial_headquarters: false,
                }),
            ),
            ("12.ABC.345/01DE-35", Some(1), None),
            ("12345678000190", None, None),
            ("12ABC34501DE34", Some(2), None),
            ("12ABC34501DE3A", Some(2), None),
            ("00000000000000", None, None),
            ("11111111111111", Some(2), None),
            ("1234567800019", None, None),
            ("123456780001955", None, None),
            ("12.345.678/0001-95x", None, None),
            ("12_345_678_0001_95", None, None),
            ("", None, None),
        ];
        for (value, option, expected) in cases {
            assert_eq!(get_info(value, option), expected, "{value:?} {option:?}");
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
            assert_eq!(get_info(value, Some(2)), None, "{value:?}");
        }
    }

    #[test]
    fn test_get_info_of_generated_cnpjs() {
        for version in [None, Some(1), Some(2)] {
            for _ in 0..200 {
                let cnpj = generate(None, version);
                let info = get_info(&cnpj, version).unwrap();
                assert_eq!(info.is_initial_headquarters, info.branch == "0001");
                assert_eq!(info.root + &info.branch + &info.check_digits, cnpj);
            }
        }
    }

    #[test]
    fn test_format() {
        assert_eq!(format("03560714000142", None), "03.560.714/0001-42");
        assert_eq!(format("03.560.714/0001-42", None), "03.560.714/0001-42");
        assert_eq!(format("0356071400014299", None), "03.560.714/0001-42");
        assert_eq!(format("3560714000142", None), "35.607.140/0014-2");
        assert_eq!(format("", None), "");
        assert_eq!(format("abc", None), "");

        let pad = || {
            Some(FormatCnpjOptions {
                pad: Some(true),
                ..Default::default()
            })
        };
        assert_eq!(format("3560714000142", pad()), "03.560.714/0001-42");
        assert_eq!(format("", pad()), "");

        let hidden = Some(FormatCnpjOptions {
            obfuscate: Some(true),
            ..Default::default()
        });
        assert_eq!(format("03560714000142", hidden), "**.560.714/0001-**");
    }

    #[test]
    fn test_format_alphanumeric() {
        let version = |version| {
            Some(FormatCnpjOptions {
                version: Some(version),
                ..Default::default()
            })
        };
        assert_eq!(format("12abc34501de35", version(2)), "12.ABC.345/01DE-35");
        assert_eq!(format("12ABC34501DE35", version(1)), "12.345.013/5");
    }

    #[test]
    fn test_parse_with_version() {
        assert_eq!(
            parse_with_version("12.ABC.345/01DE-35", Some(2)),
            "12ABC34501DE35"
        );
        assert_eq!(
            parse_with_version("12abc34501de3599", Some(2)),
            "12ABC34501DE35"
        );
        assert_eq!(
            parse_with_version("12.ABC.345/01DE-35", Some(1)),
            "123450135"
        );
        assert_eq!(parse_with_version("", Some(2)), "");
    }

    #[test]
    fn test_is_valid_with_mask() {
        assert!(is_valid(" 03.560.714/0001-42 ", None));
        assert!(is_valid("03560714 0001 42", None));
        assert!(!is_valid("0356.0714/0001-42", None));
        assert!(!is_valid("03_560.714/0001-42", None));
        assert!(is_valid("12.abc.345/01de-35", Some(2)));
        assert!(!is_valid("12.ABC.345/01DE-35", None));
        assert!(!is_valid("11.111.111/1111-11", Some(2)));
        assert_eq!(format_cnpj("03.560.714/0001-42"), None);
    }
}
