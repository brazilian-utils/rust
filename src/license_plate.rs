/// License plate (placa de veículo) utilities for Brazilian vehicle plates.
///
/// Supports both old format (LLLNNNN) and Mercosul format (LLLNLNN).
use crate::mask;
use rand::Rng;

#[derive(Debug, Clone, Copy, PartialEq)]
enum PlateFormat {
    Old,
    Mercosul,
}

/// The format of the 7 characters of a plate, in upper case.
fn read_format(plate: &str) -> Option<PlateFormat> {
    let kinds: String = plate
        .chars()
        .map(|c| match c {
            'A'..='Z' => 'L',
            '0'..='9' => 'N',
            _ => '?',
        })
        .collect();
    match kinds.as_str() {
        "LLLNNNN" => Some(PlateFormat::Old),
        "LLLNLNN" => Some(PlateFormat::Mercosul),
        _ => None,
    }
}

/// Reads a plate that may have separators after the letters.
fn get_plate(value: &str) -> Option<(String, PlateFormat)> {
    let plate = mask::groups(value, &[3, 4])?;
    let format = read_format(&plate)?;
    Some((plate, format))
}
/// Removes the dash (-) symbol from a license plate string.
///
/// # Arguments
///
/// * `license_plate` - A license plate string that may contain a dash.
///
/// # Returns
///
/// The license plate with the dash removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::remove_symbols;
///
/// assert_eq!(remove_symbols("ABC-1234"), "ABC1234");
/// assert_eq!(remove_symbols("abc123"), "abc123");
/// assert_eq!(remove_symbols("ABCD123"), "ABCD123");
/// ```
#[deprecated(note = "use `parse`")]
pub fn remove_symbols(license_plate: &str) -> String {
    license_plate.replace("-", "")
}

/// Formats a license plate into the correct pattern.
///
/// This function receives a license plate in any pattern (LLLNNNN or LLLNLNN)
/// and returns a formatted version.
///
/// See [`format()`] to format an incomplete plate.
///
/// # Arguments
///
/// * `license_plate` - A license plate string.
///
/// # Returns
///
/// The formatted license plate string or `None` if the input is invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::format_license_plate;
///
/// // Old format (with dash)
/// assert_eq!(format_license_plate("ABC1234"), Some("ABC-1234".to_string()));
///
/// // Mercosul format (uppercase, no dash)
/// assert_eq!(format_license_plate("abc1e34"), Some("ABC1E34".to_string()));
///
/// // Invalid
/// assert_eq!(format_license_plate("ABC123"), None);
/// ```
#[deprecated(note = "use `format`")]
pub fn format_license_plate(license_plate: &str) -> Option<String> {
    let license_plate = license_plate.to_uppercase();
    match read_format(&license_plate)? {
        PlateFormat::Old => Some(format!("{}-{}", &license_plate[0..3], &license_plate[3..])),
        PlateFormat::Mercosul => Some(license_plate),
    }
}

/// Formats a license plate, as far as the characters go: the old format gets
/// its hyphen, the Mercosul format none.
///
/// Unlike [`format_license_plate`], it accepts an incomplete plate. Characters
/// that fit neither format give an empty string.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::format;
///
/// assert_eq!(format("abc1234"), "ABC-1234");
/// assert_eq!(format("abc1e34"), "ABC1E34");
/// assert_eq!(format("abc12"), "ABC-12");
/// assert_eq!(format("1234"), "");
/// ```
pub fn format(value: &str) -> String {
    let plate: String = value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(7)
        .collect();
    let (head, tail) = plate.split_at(plate.len().min(3));

    if head.is_empty() || !head.chars().all(|c| c.is_ascii_uppercase()) {
        return String::new();
    }
    if tail.is_empty() {
        return plate;
    }
    if tail.chars().all(|c| c.is_ascii_digit()) {
        return format!("{}-{}", head, tail);
    }

    let is_mercosul = tail.chars().enumerate().all(|(i, c)| {
        if i == 1 {
            c.is_ascii_uppercase()
        } else {
            c.is_ascii_digit()
        }
    });
    if is_mercosul {
        plate
    } else {
        String::new()
    }
}

/// Returns if a Brazilian license plate number is valid, in either the old
/// format (`LLLNNNN`) or the Mercosul format (`LLLNLNN`), in either case and
/// with or without separators after the letters.
///
/// It does not verify if the plate actually exists.
///
/// # Arguments
///
/// * `license_plate` - The license plate number to be validated.
///
/// # Returns
///
/// `true` if the plate number is valid, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::is_valid;
///
/// // Valid old format
/// assert!(is_valid("ABC1234"));
///
/// // Valid Mercosul format
/// assert!(is_valid("ABC1D23"));
///
/// // Invalid
/// assert!(!is_valid("ABC123"));
/// ```
pub fn is_valid(license_plate: &str) -> bool {
    get_plate(license_plate).is_some()
}

/// Returns if a Brazilian license plate number is valid for a specific format.
///
/// # Arguments
///
/// * `license_plate` - The license plate number to be validated.
/// * `format` - Optional format type: "LLLNNNN" (or "old_format") or "LLLNLNN"
///   (or "mercosul").
///   If not specified, checks for either format.
///
/// # Returns
///
/// `true` if the plate number is valid for the given format, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::is_valid_for_format;
///
/// assert!(is_valid_for_format("ABC1234", Some("old_format")));
/// assert!(is_valid_for_format("ABC1D23", Some("mercosul")));
/// assert!(!is_valid_for_format("ABC1D23", Some("old_format")));
/// ```
pub fn is_valid_for_format(license_plate: &str, format: Option<&str>) -> bool {
    let plate_format = match get_plate(license_plate) {
        Some((_, plate_format)) => plate_format,
        None => return false,
    };
    match format {
        Some("LLLNNNN") | Some("old_format") => plate_format == PlateFormat::Old,
        Some("LLLNLNN") | Some("mercosul") => plate_format == PlateFormat::Mercosul,
        _ => true,
    }
}

/// Returns the format of a license plate.
///
/// # Arguments
///
/// * `license_plate` - A license plate string, with or without symbols.
///
/// # Returns
///
/// The format of the license plate ("LLLNNNN" for old format, "LLLNLNN" for Mercosul)
/// or `None` if the format is invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::get_format;
///
/// assert_eq!(get_format("ABC1234"), Some("LLLNNNN".to_string()));
/// assert_eq!(get_format("ABC1D23"), Some("LLLNLNN".to_string()));
/// assert_eq!(get_format("ABCD123"), None);
/// ```
pub fn get_format(license_plate: &str) -> Option<String> {
    let format = match get_plate(license_plate)?.1 {
        PlateFormat::Old => "LLLNNNN",
        PlateFormat::Mercosul => "LLLNLNN",
    };
    Some(format.to_string())
}

/// Converts an old pattern license plate (LLLNNNN) to Mercosul format (LLLNLNN).
///
/// The conversion works by converting the second digit (position 4) to a letter:
/// 0->A, 1->B, 2->C, 3->D, 4->E, 5->F, 6->G, 7->H, 8->I, 9->J
///
/// # Arguments
///
/// * `license_plate` - A string representing the old pattern license plate.
///
/// # Returns
///
/// The converted Mercosul license plate, or an empty string if the input is not
/// a plate of the old format.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::convert_to_mercosul;
///
/// assert_eq!(convert_to_mercosul("ABC1234"), "ABC1C34");
/// assert_eq!(convert_to_mercosul("ABC4567"), "ABC4F67");
/// assert_eq!(convert_to_mercosul("ABC0000"), "ABC0A00");
/// assert_eq!(convert_to_mercosul("ABC4*67"), "");
/// ```
pub fn convert_to_mercosul(license_plate: &str) -> String {
    match get_plate(license_plate) {
        Some((mut plate, PlateFormat::Old)) => {
            // 0 becomes A, 1 becomes B... and 9 becomes J.
            let letter = char::from(plate.as_bytes()[4] - b'0' + b'A');
            plate.replace_range(4..5, &letter.to_string());
            plate
        }
        _ => String::new(),
    }
}

/// Removes license plate formatting characters, upper-cases the result and
/// caps it to 7 characters.
///
/// # Arguments
///
/// * `value` - A license plate string that may contain formatting symbols.
///
/// # Returns
///
/// The upper-cased, unformatted license plate, capped to 7 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::parse;
///
/// assert_eq!(parse("abc-1234"), "ABC1234");
/// assert_eq!(parse("abc123456"), "ABC1234");
/// ```
pub fn parse(value: &str) -> String {
    mask::only_alphanumerics(value).chars().take(7).collect()
}

/// Generate a valid license plate in the given format.
///
/// In case no format is provided, it will return a license plate in the Mercosul format.
///
/// # Arguments
///
/// * `format` - The desired format for the license plate.
///   "LLLNNNN" for the old pattern or "LLLNLNN" for the Mercosul one.
///   Any other value is read as "LLLNLNN", the default.
///
/// # Returns
///
/// A randomly generated license plate number. In the Mercosul format the second
/// letter group goes from `K` to `Z`: `A` to `J` are the converted old plates.
///
/// # Examples
///
/// ```
/// use brazilian_utils::license_plate::generate;
///
/// // Generate Mercosul format (default)
/// let plate = generate(None);
/// assert_eq!(plate.len(), 7);
///
/// // Generate old format
/// let plate = generate(Some("LLLNNNN"));
/// assert_eq!(plate.len(), 7);
/// ```
pub fn generate(format: Option<&str>) -> String {
    let format = match format {
        Some("LLLNNNN") => "LLLNNNN",
        _ => "LLLNLNN",
    };

    let mut rng = rand::thread_rng();
    format
        .bytes()
        .enumerate()
        .map(|(position, kind)| match (position, kind) {
            // `A` to `J` are the plates converted from the old format.
            (4, b'L') => rng.gen_range(b'K'..=b'Z'),
            (_, b'L') => rng.gen_range(b'A'..=b'Z'),
            _ => rng.gen_range(b'0'..=b'9'),
        })
        .map(char::from)
        .collect()
}

#[cfg(test)]
#[allow(deprecated)] // the old names still work
mod tests {
    use super::*;

    #[test]
    fn test_remove_symbols() {
        assert_eq!(remove_symbols("ABC-1234"), "ABC1234");
        assert_eq!(remove_symbols("abc123"), "abc123");
        assert_eq!(remove_symbols("ABCD123"), "ABCD123");
        assert_eq!(remove_symbols("ABC-1D23"), "ABC1D23");
    }

    #[test]
    fn test_format_license_plate_old() {
        assert_eq!(
            format_license_plate("ABC1234"),
            Some("ABC-1234".to_string())
        );
        assert_eq!(
            format_license_plate("abc1234"),
            Some("ABC-1234".to_string())
        );
        assert_eq!(
            format_license_plate("XYZ9876"),
            Some("XYZ-9876".to_string())
        );
    }

    #[test]
    fn test_format_license_plate_mercosul() {
        assert_eq!(format_license_plate("ABC1D23"), Some("ABC1D23".to_string()));
        assert_eq!(format_license_plate("abc1e34"), Some("ABC1E34".to_string()));
    }

    #[test]
    fn test_format_license_plate_invalid() {
        assert_eq!(format_license_plate("ABC123"), None);
        assert_eq!(format_license_plate("ABCD1234"), None);
        assert_eq!(format_license_plate("AB1234"), None);
        assert_eq!(format_license_plate(""), None);
    }

    #[test]
    fn test_is_valid_old_format() {
        assert!(is_valid_for_format("ABC1234", Some("old_format")));
        assert!(is_valid_for_format("XYZ9876", Some("old_format")));
        assert!(is_valid_for_format("abc1234", Some("old_format")));

        assert!(!is_valid_for_format("ABC1D23", Some("old_format")));
        assert!(!is_valid_for_format("ABC123", Some("old_format")));
        assert!(!is_valid_for_format("ABCD1234", Some("old_format")));
    }

    #[test]
    fn test_is_valid_mercosul() {
        assert!(is_valid_for_format("ABC1D23", Some("mercosul")));
        assert!(is_valid_for_format("XYZ9A99", Some("mercosul")));
        assert!(is_valid_for_format("abc1e34", Some("mercosul")));

        assert!(!is_valid_for_format("ABC1234", Some("mercosul")));
        assert!(!is_valid_for_format("ABC12D3", Some("mercosul")));
        assert!(!is_valid_for_format("ABCD123", Some("mercosul")));
    }

    #[test]
    fn test_is_valid_any_format() {
        assert!(is_valid("ABC1234"));
        assert!(is_valid("ABC1D23"));
        assert!(is_valid("xyz9876"));
        assert!(is_valid("abc1e34"));

        assert!(!is_valid("ABC123"));
        assert!(!is_valid("ABCD1234"));
        assert!(!is_valid(""));
        assert!(!is_valid("   "));
        assert!(!is_valid("abc"));
    }

    #[test]
    fn test_parse() {
        assert_eq!(parse("abc-1234"), "ABC1234");
        assert_eq!(parse("abc1d23"), "ABC1D23");
        assert_eq!(parse(""), "");
        assert_eq!(parse("abc123456"), "ABC1234");
    }

    #[test]
    fn test_get_format() {
        assert_eq!(get_format("ABC1234"), Some("LLLNNNN".to_string()));
        assert_eq!(get_format("abc1234"), Some("LLLNNNN".to_string()));
        assert_eq!(get_format("ABC1D23"), Some("LLLNLNN".to_string()));
        assert_eq!(get_format("abc1e34"), Some("LLLNLNN".to_string()));

        assert_eq!(get_format("ABC123"), None);
        assert_eq!(get_format("ABCD1234"), None);
    }

    #[test]
    fn test_convert_to_mercosul() {
        assert_eq!(convert_to_mercosul("ABC1234"), "ABC1C34");
        assert_eq!(convert_to_mercosul("ABC4567"), "ABC4F67");
        assert_eq!(convert_to_mercosul("ABC0000"), "ABC0A00");
        assert_eq!(convert_to_mercosul("ABC9999"), "ABC9J99");
        assert_eq!(convert_to_mercosul("abc1234"), "ABC1C34");
        assert_eq!(convert_to_mercosul("ABC-1234"), "ABC1C34");
    }

    #[test]
    fn test_convert_to_mercosul_invalid() {
        assert_eq!(convert_to_mercosul("ABC4*67"), "");
        assert_eq!(convert_to_mercosul("ABC123"), "");
        assert_eq!(convert_to_mercosul("ABC1D23"), "");
        assert_eq!(convert_to_mercosul("ABCD1234"), "");
        assert_eq!(convert_to_mercosul(""), "");
    }

    #[test]
    fn test_generate_mercosul() {
        let plate = generate(None);
        assert_eq!(plate.len(), 7);
        assert!(is_valid_for_format(&plate, Some("mercosul")));
    }

    #[test]
    fn test_generate_old_format() {
        let plate = generate(Some("LLLNNNN"));
        assert_eq!(plate.len(), 7);
        assert!(is_valid_for_format(&plate, Some("old_format")));
    }

    #[test]
    fn test_generate_unknown_format() {
        for format in ["invalid", "LLLLNNN", "lllnnnn", ""] {
            let plate = generate(Some(format));
            assert_eq!(get_format(&plate).as_deref(), Some("LLLNLNN"));
        }
    }

    #[test]
    fn test_generate_uniqueness() {
        let plate1 = generate(None);
        let plate2 = generate(None);
        let plate3 = generate(None);

        // Very unlikely to generate the same plate twice
        assert!(plate1 != plate2 || plate2 != plate3);
    }

    #[test]
    fn test_format() {
        for (value, expected) in [
            ("ABC1234", "ABC-1234"),
            ("abc-1234", "ABC-1234"),
            ("abc1d23", "ABC1D23"),
            ("ab", "AB"),
            ("abc", "ABC"),
            ("abc1", "ABC-1"),
            ("abc1d", "ABC1D"),
            ("abc1d2", "ABC1D2"),
            ("ABC12345", "ABC-1234"),
            ("", ""),
            ("1", ""),
            ("AB1", ""),
            ("ABCD", ""),
            ("ABC1DD", ""),
            ("ABC12D", ""),
        ] {
            assert_eq!(format(value), expected, "{}", value);
        }
    }

    #[test]
    fn test_non_ascii_plate_does_not_panic() {
        for plate in ["ÀBC123", "çççç", "ABC1é3", "ÀÀÀ1"] {
            assert!(!is_valid(plate));
            assert_eq!(get_format(plate), None);
            assert_eq!(format_license_plate(plate), None);
        }
    }

    #[test]
    fn test_separators_and_case() {
        for plate in [
            "abc-1234",
            " ABC 1234 ",
            "ABC.1234",
            "ABC - 1234",
            "ABC/1c34",
        ] {
            assert!(is_valid(plate), "{}", plate);
        }
        for plate in ["AB-C1234", "ABC1-234", "ABC1234-", "-ABC1234", "ABC_1234"] {
            assert!(!is_valid(plate), "{}", plate);
        }
        assert_eq!(get_format("abc-1234").as_deref(), Some("LLLNNNN"));
        assert_eq!(convert_to_mercosul("abc-1234"), "ABC1C34");
        assert_eq!(parse("abc.1d23"), "ABC1D23");
        assert_eq!(format_license_plate("ABC 1234"), None);
    }

    #[test]
    fn test_is_valid_for_format_with_the_pattern() {
        assert!(is_valid_for_format("ABC1234", Some("LLLNNNN")));
        assert!(!is_valid_for_format("ABC1D23", Some("LLLNNNN")));
        assert!(is_valid_for_format("ABC1D23", Some("LLLNLNN")));
        assert!(!is_valid_for_format("ABC1234", Some("LLLNLNN")));
    }

    #[test]
    fn test_generate_mercosul_letter() {
        for _ in 0..200 {
            assert!(matches!(generate(None).as_bytes()[4], b'K'..=b'Z'));
        }
    }
}
