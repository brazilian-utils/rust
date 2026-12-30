//! GTIN (Global Trade Item Number, the number of a product barcode) utilities.
//!
//! Covers the GTIN-8, GTIN-12, GTIN-13 and GTIN-14 of the GS1 General
//! Specifications.

use crate::mask;
const VALID_LENGTHS: [usize; 4] = [8, 12, 13, 14];

/// GS1 Prefixes of GS1 Brasil.
const BRAZILIAN_PREFIXES: [&str; 2] = ["789", "790"];

/// Parsed fields of a GTIN, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct GtinInfo {
    /// One of `"GTIN-8"`, `"GTIN-12"`, `"GTIN-13"` or `"GTIN-14"`.
    pub gtin_type: String,
    pub length: usize,
    /// The 3-digit GS1 Prefix.
    pub prefix: String,
    pub is_brazilian: bool,
    pub is_restricted_circulation: bool,
    pub check_digit: u32,
}

/// Computes the GS1 check digit (modulus 10, weights 3 and 1 from the
/// rightmost digit) of the digits before it.
fn compute_check_digit(base: &str) -> u32 {
    let sum: u32 = base
        .chars()
        .rev()
        .zip([3, 1].into_iter().cycle())
        .map(|(c, weight)| c.to_digit(10).unwrap_or(0) * weight)
        .sum();
    (10 - sum % 10) % 10
}

/// Checks whether a GTIN is valid: only digits, one of the 4 lengths and a
/// matching check digit. A number of only zeros is not valid.
///
/// The check does not tell whether the number was assigned to a product: other
/// GS1 numbers, an ISSN or an ISBN share the same structure.
///
/// # Arguments
///
/// * `value` - The GTIN, only digits.
/// * `lengths` - The accepted lengths among 8, 12, 13 and 14; all of them by
///   default. An empty list accepts nothing.
///
/// # Examples
///
/// ```
/// use brazilian_utils::gtin::is_valid;
///
/// assert!(is_valid("7890000000017", None));
/// assert!(is_valid("17890000000014", None));
/// assert!(!is_valid("17890000000014", Some(&[8, 12, 13])));
/// assert!(!is_valid("7890000000018", None));
/// ```
pub fn is_valid(value: &str, lengths: Option<&[usize]>) -> bool {
    let digits = mask::trim(value);
    if !digits.chars().all(|c| c.is_ascii_digit())
        || !VALID_LENGTHS.contains(&digits.len())
        || lengths.is_some_and(|lengths| !lengths.contains(&digits.len()))
        || digits.chars().all(|c| c == '0')
    {
        return false;
    }

    let (base, check_digit) = digits.split_at(digits.len() - 1);
    compute_check_digit(base).to_string() == check_digit
}

/// Reads the fields of a GTIN: its type, its length, its GS1 Prefix and its
/// check digit.
///
/// `is_brazilian` tells whether the prefix is one of GS1 Brasil (789 and 790):
/// it identifies where the company got the number, not where the product was
/// made. `is_restricted_circulation` tells the numbers for internal use, such
/// as the ones of products weighed in a store.
///
/// # Examples
///
/// ```
/// use brazilian_utils::gtin::get_info;
///
/// let info = get_info("17890000000014").unwrap();
/// assert_eq!(info.gtin_type, "GTIN-14");
/// assert_eq!(info.prefix, "789");
/// assert!(info.is_brazilian);
/// assert_eq!(info.check_digit, 4);
///
/// assert_eq!(get_info("123"), None);
/// ```
pub fn get_info(value: &str) -> Option<GtinInfo> {
    if !is_valid(value, None) {
        return None;
    }

    let digits = mask::trim(value);
    let padded = format!("{:0>14}", digits);
    // A GTIN-8 has a GS1-8 Prefix, after the 6 zeros of its 14-digit form.
    let (prefix, restricted_prefixes): (&str, &[&str]) = if &padded[1..6] == "00000" {
        (&padded[6..9], &["0", "2"])
    } else {
        (&padded[1..4], &["02", "04", "2"])
    };

    Some(GtinInfo {
        gtin_type: format!("GTIN-{}", digits.len()),
        length: digits.len(),
        prefix: prefix.to_string(),
        is_brazilian: BRAZILIAN_PREFIXES.contains(&prefix),
        is_restricted_circulation: restricted_prefixes.iter().any(|p| prefix.starts_with(p)),
        check_digit: padded[13..].parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, Option<&[usize]>, _)> = vec![
            ("7890000000017", None, true),
            ("17890000000014", Some(&[8, 12, 13]), false),
            ("78912342", None, true),
            ("061414112345", None, true),
            ("7901234567891", None, true),
            ("17890000000014", None, true),
            ("6291041500213", None, true),
            ("09524141234564", None, true),
            ("7880000000018", None, true),
            ("2000000000015", None, true),
            ("9771234567003", None, true),
            ("9780000000019", None, true),
            (" 7890000000017\t", None, true),
            ("", None, false),
            ("SEM GTIN", None, false),
            ("78912343", None, false),
            ("061414112346", None, false),
            ("7890000000018", None, false),
            ("17890000000015", None, false),
            ("789000017", None, false),
            ("78900000017", None, false),
            ("376104250021234569", None, false),
            ("7 890000 000017", None, false),
            ("789000000001X", None, false),
            ("7890000000017", Some(&[13]), true),
            ("78912342", Some(&[13]), false),
            ("78912342", Some(&[8, 14]), true),
            ("17890000000014", Some(&[8, 14]), true),
            ("7890000000017", Some(&[]), false),
            ("7890000000018", Some(&[13]), false),
            ("0000000000000", None, false),
            ("00000000", None, false),
            ("00000000000000", None, false),
        ];
        for (value, option, expected) in cases {
            assert_eq!(is_valid(value, option), expected, "{value:?} {option:?}");
        }
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "17890000000014",
                Some(GtinInfo {
                    gtin_type: "GTIN-14".to_string(),
                    length: 14,
                    prefix: "789".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 4,
                }),
            ),
            (
                "2000000000015",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "200".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 5,
                }),
            ),
            (
                "10000078912349",
                Some(GtinInfo {
                    gtin_type: "GTIN-14".to_string(),
                    length: 14,
                    prefix: "789".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 9,
                }),
            ),
            (
                "7890000000017",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "789".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 7,
                }),
            ),
            (
                "7901234567891",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "790".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 1,
                }),
            ),
            (
                "6291041500213",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "629".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: false,
                    check_digit: 3,
                }),
            ),
            (
                "78912342",
                Some(GtinInfo {
                    gtin_type: "GTIN-8".to_string(),
                    length: 8,
                    prefix: "789".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 2,
                }),
            ),
            (
                "061414112345",
                Some(GtinInfo {
                    gtin_type: "GTIN-12".to_string(),
                    length: 12,
                    prefix: "006".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: false,
                    check_digit: 5,
                }),
            ),
            (
                "09524141234564",
                Some(GtinInfo {
                    gtin_type: "GTIN-14".to_string(),
                    length: 14,
                    prefix: "952".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: false,
                    check_digit: 4,
                }),
            ),
            (
                "00000078912342",
                Some(GtinInfo {
                    gtin_type: "GTIN-14".to_string(),
                    length: 14,
                    prefix: "789".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 2,
                }),
            ),
            (
                "  7890000000017\n",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "789".to_string(),
                    is_brazilian: true,
                    is_restricted_circulation: false,
                    check_digit: 7,
                }),
            ),
            (
                "12345670",
                Some(GtinInfo {
                    gtin_type: "GTIN-8".to_string(),
                    length: 8,
                    prefix: "123".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: false,
                    check_digit: 0,
                }),
            ),
            (
                "7880000000018",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "788".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: false,
                    check_digit: 8,
                }),
            ),
            (
                "0789000000004",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "078".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: false,
                    check_digit: 4,
                }),
            ),
            (
                "0200000000011",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "020".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 1,
                }),
            ),
            (
                "0400000000015",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "040".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 5,
                }),
            ),
            (
                "12000000000012",
                Some(GtinInfo {
                    gtin_type: "GTIN-14".to_string(),
                    length: 14,
                    prefix: "200".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 2,
                }),
            ),
            (
                "200000000004",
                Some(GtinInfo {
                    gtin_type: "GTIN-12".to_string(),
                    length: 12,
                    prefix: "020".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 4,
                }),
            ),
            (
                "01234565",
                Some(GtinInfo {
                    gtin_type: "GTIN-8".to_string(),
                    length: 8,
                    prefix: "012".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 5,
                }),
            ),
            (
                "20000004",
                Some(GtinInfo {
                    gtin_type: "GTIN-8".to_string(),
                    length: 8,
                    prefix: "200".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 4,
                }),
            ),
            (
                "10000008912340",
                Some(GtinInfo {
                    gtin_type: "GTIN-14".to_string(),
                    length: 14,
                    prefix: "089".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 0,
                }),
            ),
            (
                "0000000123457",
                Some(GtinInfo {
                    gtin_type: "GTIN-13".to_string(),
                    length: 13,
                    prefix: "001".to_string(),
                    is_brazilian: false,
                    is_restricted_circulation: true,
                    check_digit: 7,
                }),
            ),
            ("", None),
            ("   ", None),
            ("SEM GTIN", None),
            ("7 890000 000017", None),
            ("789-0000-000017", None),
            ("+7890000000017", None),
            ("78900000000:0", None),
            ("789123457", None),
            ("178900000000143", None),
            ("7890000000018", None),
            ("17890000000013", None),
            ("9521234500011", None),
            ("0000000000000", None),
        ];
        for (value, expected) in cases {
            assert_eq!(get_info(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_only_one_check_digit_is_valid() {
        for base in ["7891234", "06141411234", "789000000001", "1789000000001"] {
            let valid: Vec<_> = (0..10)
                .filter(|digit| is_valid(&format!("{base}{digit}"), None))
                .collect();
            assert_eq!(valid, vec![compute_check_digit(base)], "{base}");
        }
    }

    #[test]
    fn test_malformed_values_are_not_valid() {
        for value in [
            "",
            " ",
            "٧٨٩١٢٣٤٢",
            "é8912342",
            "7890-000000017",
            "00000000",
        ] {
            assert!(!is_valid(value, None), "{value:?}");
            assert_eq!(get_info(value), None, "{value:?}");
        }
        assert!(!is_valid("7890000000017", Some(&[])));
    }
}
