//! VIN (Vehicle Identification Number / chassi) utilities.

use crate::mask;
/// Transliterates a VIN character to its check-digit value, per the North
/// American (NHTSA) rule. Returns `None` for `I`, `O`, `Q` or any other
/// non-VIN character.
fn transliterate(c: char) -> Option<u32> {
    match c {
        '0'..='9' => c.to_digit(10),
        'A' => Some(1),
        'B' => Some(2),
        'C' => Some(3),
        'D' => Some(4),
        'E' => Some(5),
        'F' => Some(6),
        'G' => Some(7),
        'H' => Some(8),
        'J' => Some(1),
        'K' => Some(2),
        'L' => Some(3),
        'M' => Some(4),
        'N' => Some(5),
        'P' => Some(7),
        'R' => Some(9),
        'S' => Some(2),
        'T' => Some(3),
        'U' => Some(4),
        'V' => Some(5),
        'W' => Some(6),
        'X' => Some(7),
        'Y' => Some(8),
        'Z' => Some(9),
        _ => None,
    }
}

const WEIGHTS: [u32; 17] = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2];

/// Validates the structure of a VIN (chassi): 17 letters or digits, without
/// `I`, `O` and `Q`, and not all the same. Case and surrounding spaces are
/// ignored.
///
/// The check digit is not checked, as Brazilian rules do not require one; see
/// [`is_valid_with_options`].
///
/// # Arguments
///
/// * `value` - The VIN to validate.
///
/// # Returns
///
/// `true` if `value` has the structure of a VIN.
///
/// # Examples
///
/// ```
/// use brazilian_utils::vin::is_valid;
///
/// assert!(is_valid("1HGCM82633A004352"));
/// assert!(is_valid("1HGCM82643A004352")); // another check digit
/// assert!(!is_valid("IHGCM82633A004352"));
/// ```
pub fn is_valid(value: &str) -> bool {
    is_valid_with_options(value, None)
}

/// Options of [`is_valid_with_options`].
#[derive(Debug, Clone, Default)]
pub struct IsValidVinOptions {
    /// Also checks the check digit and the model year character of the North
    /// American rule. Default: `false`.
    pub check_digit: Option<bool>,
}

/// Validates the structure of a VIN (chassi): 17 letters or digits, without
/// `I`, `O` and `Q`, and not all the same.
///
/// Case and surrounding spaces are ignored. The check digit is only checked when `options` asks for it: Brazilian rules do not
/// require one, and many VINs of cars made in Brazil do not follow it.
///
/// # Examples
///
/// ```
/// use brazilian_utils::vin::{is_valid_with_options, IsValidVinOptions};
///
/// let check_digit = || Some(IsValidVinOptions { check_digit: Some(true) });
/// assert!(is_valid_with_options("1HGCM82633A004353", None));
/// assert!(!is_valid_with_options("1HGCM82633A004353", check_digit()));
/// assert!(is_valid_with_options("1HGCM82633A004352", check_digit()));
/// ```
pub fn is_valid_with_options(value: &str, options: Option<IsValidVinOptions>) -> bool {
    let vin: Vec<char> = mask::trim(value).to_ascii_uppercase().chars().collect();
    if vin.len() != WEIGHTS.len() || vin.iter().all(|c| *c == vin[0]) {
        return false;
    }

    let values: Option<Vec<u32>> = vin.iter().map(|c| transliterate(*c)).collect();
    let values = match values {
        Some(values) => values,
        None => return false,
    };

    if !options.and_then(|o| o.check_digit).unwrap_or(false) {
        return true;
    }

    // Position 10 is the model year, which never uses these.
    if matches!(vin[9], 'U' | 'Z' | '0') {
        return false;
    }

    let sum: u32 = values.iter().zip(WEIGHTS).map(|(v, w)| v * w).sum();
    let expected = match sum % 11 {
        10 => 'X',
        remainder => char::from(b'0' + remainder as u8),
    };
    vin[8] == expected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid() {
        assert!(is_valid("1HGCM82633A004352"));
        assert!(is_valid("1M8GDM9AXKP042788"));
        assert!(is_valid("1m8gdm9axkp042788"));
        assert!(is_valid("1HGCM82633A004353")); // the check digit is optional
        assert!(!is_valid("1HGCM8263IA004352"));
        assert!(!is_valid("1HGCM82633A00435"));
        assert!(!is_valid("00000000000000000"));
        assert!(!is_valid(""));
    }

    #[test]
    fn test_is_valid_with_options() {
        let check_digit = |check_digit| {
            Some(IsValidVinOptions {
                check_digit: Some(check_digit),
            })
        };
        assert!(is_valid_with_options(" 1hgcm82633a004352 ", None));
        assert!(is_valid_with_options(
            "1M8GDM9AXKP042788",
            check_digit(true)
        ));
        assert!(is_valid_with_options(
            "1HGCM82633A004353",
            check_digit(false)
        ));
        assert!(!is_valid_with_options(
            "1HGCM82633A004353",
            check_digit(true)
        ));
        for value in [
            "",
            "1HGCM82633A00435",
            "1HGCM82633A0043522",
            "1HGCM8263IA004352",
            "11111111111111111",
            "1HGCM82633A00435é",
            "1HGCM-82633A00435",
        ] {
            assert!(!is_valid_with_options(value, None), "{}", value);
        }
    }
}
