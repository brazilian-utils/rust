//! ISBN-13 (International Standard Book Number) utilities.
//!
//! Data source: International ISBN Agency, RangeMessage; see
//! `src/data/isbnRanges.json` for provenance.
use crate::mask;
use serde::Deserialize;
use std::sync::OnceLock;

const ISBN_LENGTH: usize = 13;
const PREFIX_LENGTH: usize = 3;

/// Digits compared with the ranges of the RangeMessage.
const RANGE_LENGTH: usize = 7;

/// Prefix of the ISMN, the number of printed music.
const ISMN_PREFIX: &str = "9790";

const BRAZILIAN_AGENCY: &str = "Brazil";

#[derive(Debug, Deserialize)]
struct PrefixEntry {
    prefix: String,
    rules: String,
}

#[derive(Debug, Deserialize)]
struct GroupEntry {
    prefix: String,
    group: String,
    agency: String,
    rules: String,
}

#[derive(Debug, Deserialize)]
struct IsbnRangesFile {
    prefixes: Vec<PrefixEntry>,
    data: Vec<GroupEntry>,
}

/// Parsed fields of an ISBN, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct IsbnInfo {
    /// The 13 digits.
    pub isbn: String,
    pub prefix: String,
    pub registration_group: String,
    pub registrant: String,
    pub publication: String,
    pub check_digit: u32,
    /// Name of the registration group: a country, a region or a language.
    pub agency: String,
    pub is_brazilian: bool,
}

fn table() -> &'static IsbnRangesFile {
    static TABLE: OnceLock<IsbnRangesFile> = OnceLock::new();
    TABLE.get_or_init(|| {
        const JSON_DATA: &str = include_str!("data/isbnRanges.json");
        serde_json::from_str(JSON_DATA).expect("Failed to parse isbnRanges.json")
    })
}

/// Finds the length of the element that opens `digits`, or `None` when its
/// range is not assigned. Each rule is the last value of a range, without the
/// 9s it ends in, followed by the length as one digit (`0`: not assigned).
fn element_length(rules: &str, digits: &str) -> Option<usize> {
    let value = format!("{:0<width$}", digits, width = RANGE_LENGTH);
    let rule = rules.split(',').find(|rule| {
        let last = format!("{:9<width$}", &rule[..rule.len() - 1], width = RANGE_LENGTH);
        value[..RANGE_LENGTH] <= last[..]
    })?;
    rule[rule.len() - 1..]
        .parse()
        .ok()
        .filter(|&length| length > 0)
}

/// Computes the GS1 check digit (modulus 10, weights 1 and 3) of the first 12
/// digits.
fn compute_check_digit(base: &str) -> u32 {
    let sum: u32 = base
        .chars()
        .zip([1, 3].into_iter().cycle())
        .map(|(c, weight)| c.to_digit(10).unwrap_or(0) * weight)
        .sum();
    (10 - sum % 10) % 10
}

/// Removes the formatting of an ISBN and keeps only its digits, up to 13.
///
/// # Examples
///
/// ```
/// use brazilian_utils::isbn::parse;
///
/// assert_eq!(parse("978-85-333-0227-3"), "9788533302273");
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(ISBN_LENGTH)
        .collect()
}

/// Checks whether an ISBN-13 is valid: the 978 or 979 prefix, 13 digits and a
/// matching check digit. Hyphens, spaces, dots and slashes are accepted between
/// the digits. An ISBN-10 and an ISMN (979-0) are not valid.
///
/// It does not check whether the publisher range is assigned (see
/// [`get_info`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::isbn::is_valid;
///
/// assert!(is_valid("978-85-333-0227-3"));
/// assert!(is_valid("9788533302273"));
/// assert!(!is_valid("9788533302274"));
/// assert!(!is_valid("8533302274"));
/// ```
pub fn is_valid(value: &str) -> bool {
    let digits = match mask::separated_digits(value) {
        Some(digits) if digits.len() == ISBN_LENGTH => digits,
        _ => return false,
    };
    if !digits.starts_with("978") && !digits.starts_with("979") {
        return false;
    }
    let (base, check_digit) = digits.split_at(ISBN_LENGTH - 1);
    !digits.starts_with(ISMN_PREFIX) && compute_check_digit(base).to_string() == check_digit
}

/// Splits an ISBN into its elements, by the ranges of the International ISBN
/// Agency: prefix, registration group, registrant (publisher), publication and
/// check digit.
///
/// # Returns
///
/// The fields, or `None` when the ISBN is not valid or its range is not
/// assigned yet.
///
/// # Examples
///
/// ```
/// use brazilian_utils::isbn::get_info;
///
/// let info = get_info("9788533302273").unwrap();
/// assert_eq!(info.registration_group, "85");
/// assert_eq!(info.registrant, "333");
/// assert_eq!(info.publication, "0227");
/// assert!(info.is_brazilian);
///
/// assert_eq!(get_info("9786503000006"), None);
/// ```
pub fn get_info(value: &str) -> Option<IsbnInfo> {
    if !is_valid(value) {
        return None;
    }

    let isbn = parse(value);
    let (prefix, rest) = isbn[..ISBN_LENGTH - 1].split_at(PREFIX_LENGTH);
    let ranges = table();

    let prefix_entry = ranges.prefixes.iter().find(|e| e.prefix == prefix)?;
    let (group, rest) = rest.split_at(element_length(&prefix_entry.rules, rest)?);

    let group_entry = ranges
        .data
        .iter()
        .find(|e| e.prefix == prefix && e.group == group)?;
    let (registrant, publication) = rest.split_at(element_length(&group_entry.rules, rest)?);

    Some(IsbnInfo {
        prefix: prefix.to_string(),
        registration_group: group.to_string(),
        registrant: registrant.to_string(),
        publication: publication.to_string(),
        check_digit: isbn[ISBN_LENGTH - 1..].parse().ok()?,
        agency: group_entry.agency.clone(),
        is_brazilian: group_entry.agency == BRAZILIAN_AGENCY,
        isbn,
    })
}

/// Formats an ISBN with a hyphen between its elements, whose lengths depend on
/// the registration group and on the publisher.
///
/// # Returns
///
/// The formatted ISBN, or an empty string when [`get_info`] cannot split it.
///
/// # Examples
///
/// ```
/// use brazilian_utils::isbn::format;
///
/// assert_eq!(format("9788533302273"), "978-85-333-0227-3");
/// assert_eq!(format("978853330227"), "");
/// ```
pub fn format(value: &str) -> String {
    get_info(value).map_or_else(String::new, |info| {
        format!(
            "{}-{}-{}-{}-{}",
            info.prefix,
            info.registration_group,
            info.registrant,
            info.publication,
            info.check_digit
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_white_space() {
        assert!(is_valid("\u{feff}978-85-333\u{a0}0227-3"));
        assert!(!is_valid("978-85-333\u{85}0227-3"));
        assert!(!is_valid("978-85-333-0227-3-"));
        assert!(!is_valid("9708533302273"));
    }

    #[test]
    fn test_ranges_leave_room_for_the_publication() {
        assert_eq!(table().data.len(), 287);
        for entry in &table().data {
            for rule in entry.rules.split(',') {
                let length: usize = rule[rule.len() - 1..].parse().unwrap();
                assert!(entry.group.len() + length < 9, "{entry:?}");
            }
        }
    }

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("ISBN 978-65-89999-01-0", false),
            ("8533302274", false),
            ("9790260000438", false),
            ("978-65-89999-01-3", false),
            ("9776589999014", false),
            ("979-0-2600-0043-8", false),
            ("979 0 2600 0043 8", false),
            ("9798886450026", true),
            ("9789295055124", true),
            ("978-92-95055-12-4", true),
            ("978-85-333-0227-3", true),
            ("979-10-90636-07-1", true),
            ("ISBN-13: 978-85-333-0227-3", false),
            ("isbn 9788533302273", false),
            (" ISBN:9788533302273 ", false),
            ("978 85 333 0227 3", true),
            ("9-7-8-8-5-3-3-3-0-2-2-7-3", true),
            ("9x788533302273", false),
            ("978-85-333-0227-4", false),
            ("85-333-0227-6", false),
            ("030640615X", false),
            ("978--85-333-0227-3", true),
            ("-978-85-333-0227-3", false),
            ("978-85-333-0227-3-", false),
            ("978.85.333.0227.3", true),
            ("978853330227", false),
            ("97885333022730", false),
            ("", false),
            ("ISBN", false),
            ("9786503000006", true),
            (" 9788533302273 ", true),
            ("9 788533302273", true),
            ("97x88533302273", false),
            ("978/8533302273", true),
            ("978_85_333_0227_3", false),
            ("0306406152", false),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("ISBN 978-65-89999-01-0", None),
            (
                "9788533302273",
                Some(IsbnInfo {
                    isbn: "9788533302273".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "85".to_string(),
                    registrant: "333".to_string(),
                    publication: "0227".to_string(),
                    check_digit: 3,
                    agency: "Brazil".to_string(),
                    is_brazilian: true,
                }),
            ),
            (
                "9788519999992",
                Some(IsbnInfo {
                    isbn: "9788519999992".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "85".to_string(),
                    registrant: "19".to_string(),
                    publication: "99999".to_string(),
                    check_digit: 2,
                    agency: "Brazil".to_string(),
                    is_brazilian: true,
                }),
            ),
            (
                "9788520000007",
                Some(IsbnInfo {
                    isbn: "9788520000007".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "85".to_string(),
                    registrant: "200".to_string(),
                    publication: "0000".to_string(),
                    check_digit: 7,
                    agency: "Brazil".to_string(),
                    is_brazilian: true,
                }),
            ),
            (
                "9789295055124",
                Some(IsbnInfo {
                    isbn: "9789295055124".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "92".to_string(),
                    registrant: "95055".to_string(),
                    publication: "12".to_string(),
                    check_digit: 4,
                    agency: "International NGO Publishers and EU Organizations".to_string(),
                    is_brazilian: false,
                }),
            ),
            (
                "9780306406157",
                Some(IsbnInfo {
                    isbn: "9780306406157".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "0".to_string(),
                    registrant: "306".to_string(),
                    publication: "40615".to_string(),
                    check_digit: 7,
                    agency: "English language".to_string(),
                    is_brazilian: false,
                }),
            ),
            (
                "979-10-90636-07-1",
                Some(IsbnInfo {
                    isbn: "9791090636071".to_string(),
                    prefix: "979".to_string(),
                    registration_group: "10".to_string(),
                    registrant: "90636".to_string(),
                    publication: "07".to_string(),
                    check_digit: 1,
                    agency: "France".to_string(),
                    is_brazilian: false,
                }),
            ),
            ("9790000000001", None),
            ("9786503000006", None),
            ("9789680000005", None),
            (
                "9789680100002",
                Some(IsbnInfo {
                    isbn: "9789680100002".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "968".to_string(),
                    registrant: "01".to_string(),
                    publication: "0000".to_string(),
                    check_digit: 2,
                    agency: "Mexico".to_string(),
                    is_brazilian: false,
                }),
            ),
            ("9788533302274", None),
            ("8533302276", None),
            ("", None),
            (
                "978-65-89999-01-0",
                Some(IsbnInfo {
                    isbn: "9786589999010".to_string(),
                    prefix: "978".to_string(),
                    registration_group: "65".to_string(),
                    registrant: "89999".to_string(),
                    publication: "01".to_string(),
                    check_digit: 0,
                    agency: "Brazil".to_string(),
                    is_brazilian: true,
                }),
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(get_info(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_format_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("9788533302273", "978-85-333-0227-3"),
            ("9786589999010", "978-65-89999-01-0"),
            ("9780306406157", "978-0-306-40615-7"),
            ("9789295055124", "978-92-95055-12-4"),
            ("978853330227", ""),
            ("9788533302274", ""),
            ("", ""),
            ("9786503000006", ""),
            ("979-10-90636-07-1", "979-10-90636-07-1"),
            ("ISBN 978 85 333 0227 3", ""),
            ("978 85 333 0227 3", "978-85-333-0227-3"),
            ("978.85.333.0227.3", "978-85-333-0227-3"),
        ];
        for (value, expected) in cases {
            assert_eq!(format(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_parse_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("ISBN-13: 978-85-333-0227-3", "1397885333022"),
            ("978-85-333-0227-3", "9788533302273"),
            ("978 85 333 0227 3", "9788533302273"),
            ("ISBN 978-85-333-0227-3", "9788533302273"),
            ("isbn-13 9788533302273", "1397885333022"),
            ("97885333022731234", "9788533302273"),
            ("978-85", "97885"),
            ("", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(parse(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_every_assigned_range_round_trips() {
        for entry in &table().data {
            for rule in entry.rules.split(',') {
                let (last, length) = rule.split_at(rule.len() - 1);
                let base = format!("{}{}{:9<9}", entry.prefix, entry.group, last);
                let base = &base[..ISBN_LENGTH - 1];
                let isbn = format!("{base}{}", compute_check_digit(base));
                let info = get_info(&isbn);
                if length == "0" {
                    assert_eq!(info, None, "{isbn}");
                    continue;
                }
                let info = info.unwrap();
                assert_eq!(info.registration_group, entry.group, "{isbn}");
                assert_eq!(info.registrant.len().to_string(), length, "{isbn}");
                assert_eq!(parse(&format(&isbn)), isbn);
            }
        }
    }

    #[test]
    fn test_malformed_values_are_not_valid() {
        for value in ["", " ", "٩٧٨٨٥٣٣٣٠٢٢٧٣", "é788533302273", "978"] {
            assert!(!is_valid(value), "{value:?}");
            assert_eq!(format(value), "", "{value:?}");
        }
    }
}
