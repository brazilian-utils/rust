/// Brazilian bank account (agência/conta) utilities.
use crate::{bank, mask};

/// Parameters for [`is_valid`].
#[derive(Debug, Clone, Default)]
pub struct IsValidBankAccountParams {
    /// The 3-digit COMPE bank code.
    pub bank_code: String,
    /// The agency number (1 to 5 digits).
    pub agency: String,
    /// The account number (1 to 13 digits).
    pub account: String,
    /// The check digit (1 or 2 characters, or `X`/`P` for some banks).
    pub digit: String,
}

/// Banks whose check digit rule is not public.
const STRUCTURE_ONLY_BANKS: &[&str] = &[
    "077", "085", "102", "136", "197", "208", "212", "290", "318", "323", "336", "380", "403",
    "623", "655", "707", "748", "756",
];

const SANTANDER_WEIGHTS: [u32; 14] = [9, 7, 3, 1, 0, 0, 9, 7, 1, 3, 1, 9, 7, 3];
const BANRISUL_WEIGHTS: [u32; 9] = [3, 2, 4, 7, 6, 5, 4, 3, 2];
const HSBC_WEIGHTS: [u32; 10] = [8, 9, 2, 3, 4, 5, 6, 7, 8, 9];
const CITIBANK_WEIGHTS: [u32; 10] = [11, 10, 9, 8, 7, 6, 5, 4, 3, 2];

/// The first row of the permutation table of Verhoeff. Each other row applies it
/// once more to the row above.
const VERHOEFF_PERMUTATION: [u32; 10] = [1, 5, 7, 6, 2, 8, 3, 0, 9, 4];

fn digits(value: &str) -> impl DoubleEndedIterator<Item = u32> + '_ {
    value.bytes().map(|b| u32::from(b - b'0'))
}

fn weighted_sum(value: &str, weights: &[u32]) -> u32 {
    digits(value).zip(weights).map(|(d, w)| d * w).sum()
}

/// The modulus 10 check digit (Luhn).
fn mod10(value: &str) -> u32 {
    let sum: u32 = digits(value)
        .rev()
        .zip([2, 1].into_iter().cycle())
        .map(|(digit, weight)| digit * weight)
        .map(|product| product / 10 + product % 10)
        .sum();
    (10 - sum % 10) % 10
}

/// The modulus 11 check digit, from 0 to 10, with weights from 2 to
/// `max_weight` that start over, from right to left.
fn mod11(value: &str, max_weight: u32) -> u32 {
    let sum: u32 = digits(value)
        .rev()
        .zip((2..=max_weight).cycle())
        .map(|(digit, weight)| digit * weight)
        .sum();
    (11 - sum % 11) % 11
}

/// The product of two elements of the dihedral group D5.
fn dihedral_product(a: u32, b: u32) -> u32 {
    match (a < 5, b < 5) {
        (true, true) => (a + b) % 5,
        (true, false) => (a + b) % 5 + 5,
        (false, true) => (a - b) % 5 + 5,
        (false, false) => (a + 5 - b) % 5,
    }
}

/// The Verhoeff check digit.
fn verhoeff(value: &str) -> u32 {
    // The zeros on the left are not part of the account.
    let account = match value.trim_start_matches('0') {
        "" => "0",
        account => account,
    };
    let mut checksum = 0;
    for (index, digit) in digits(account).rev().enumerate() {
        let permuted =
            (0..(index + 1) % 8).fold(digit, |digit, _| VERHOEFF_PERMUTATION[digit as usize]);
        checksum = dihedral_product(checksum, permuted);
    }
    // The inverse of the checksum.
    if checksum < 5 {
        (5 - checksum) % 5
    } else {
        checksum
    }
}

/// Validates a Brazilian bank account: bank code, agency, account and check
/// digit.
///
/// The `bank_code` must be the 3-digit code of a Banco Central STR participant
/// (see [`crate::bank::get_by_code`]). The check digit follows the rule of the
/// bank:
///
/// - Banco do Brasil (001), Santander (033), Banrisul (041), Caixa (104),
///   Bradesco (237), Nubank (260), Itaú (341), HSBC/Kirton (399) and Citibank
///   (745) have their own algorithm and lengths. Banco do Brasil uses `X` and
///   Bradesco uses `P` in place of 10.
/// - Banks that do not publish a rule, such as Inter, C6, PicPay, Sicoob and
///   Sicredi, only have the lengths checked.
/// - Any other bank uses the generic rule: modulus 10 or modulus 11 over the
///   account, or one after the other when `digit` has two characters.
///
/// Characters other than digits are ignored in every field, except `X` and `P`
/// in the check digit.
///
/// # Examples
///
/// ```
/// use brazilian_utils::bank_account::{is_valid, IsValidBankAccountParams};
///
/// let params = IsValidBankAccountParams {
///     bank_code: "341".to_string(),
///     agency: "2545".to_string(),
///     account: "02366".to_string(),
///     digit: "1".to_string(),
/// };
/// assert!(is_valid(&params));
/// ```
pub fn is_valid(params: &IsValidBankAccountParams) -> bool {
    let bank_code = mask::only_digits(&params.bank_code);
    let agency = mask::only_digits(&params.agency);
    let account = mask::only_digits(&params.account);
    let digit: String = mask::only_alphanumerics(&params.digit)
        .chars()
        .filter(|c| matches!(c, '0'..='9' | 'P' | 'X'))
        .collect();

    if !(1..=5).contains(&agency.len())
        || !(1..=13).contains(&account.len())
        || !(1..=2).contains(&digit.len())
        || bank_code.len() != 3
        || bank::get_by_code(&bank_code).is_none()
    {
        return false;
    }

    let (agency_lengths, account_lengths) = match bank_code.as_str() {
        "001" => (4..=5, 8..=10),
        "033" => (4..=4, 8..=8),
        "041" => (4..=4, 9..=9),
        "104" => (4..=4, 11..=12),
        "237" => (4..=4, 7..=7),
        "260" => (4..=4, 5..=13),
        "341" => (4..=4, 5..=5),
        "399" => (4..=4, 6..=6),
        "745" => (4..=4, 10..=10),
        code if STRUCTURE_ONLY_BANKS.contains(&code) => {
            return digit.len() == 1 && digit.bytes().all(|b| b.is_ascii_digit());
        }
        _ => return is_valid_generic(&account, &digit),
    };

    agency_lengths.contains(&agency.len())
        && account_lengths.contains(&account.len())
        && check_digits(&bank_code, &agency, &account).contains(&digit)
}

/// The check digits that a bank with its own algorithm accepts.
fn check_digits(bank_code: &str, agency: &str, account: &str) -> Vec<String> {
    let with_agency = format!("{}{}", agency, account);
    let digit = match bank_code {
        "001" => match mod11(account, 9) {
            10 => return vec!["X".to_string()],
            digit => digit,
        },
        "033" => {
            let base = format!("{}00{}", agency, account);
            let sum: u32 = digits(&base)
                .zip(SANTANDER_WEIGHTS)
                .map(|(digit, weight)| digit * weight % 10)
                .sum();
            (10 - sum % 10) % 10
        }
        "041" => match weighted_sum(account, &BANRISUL_WEIGHTS) % 11 {
            0 => 0,
            1 => 6,
            remainder => 11 - remainder,
        },
        "104" => {
            // 10 becomes 0. The accounts of 12 digits may leave the agency out.
            let caixa = |value: &str| (mod11(value, 9) % 10).to_string();
            let mut accepted = vec![caixa(&with_agency)];
            if account.len() == 12 {
                accepted.push(caixa(account));
            }
            return accepted;
        }
        "237" => match mod11(account, 7) {
            10 => return vec!["P".to_string()],
            digit => digit,
        },
        "260" => verhoeff(account),
        "341" => mod10(&with_agency),
        "399" => weighted_sum(&with_agency, &HSBC_WEIGHTS) % 11 % 10,
        _ => match weighted_sum(account, &CITIBANK_WEIGHTS) % 11 {
            0 | 1 => 0,
            remainder => 11 - remainder,
        },
    };
    vec![digit.to_string()]
}

fn is_valid_generic(account: &str, digit: &str) -> bool {
    let first = mod10(account);
    if digit.len() == 2 {
        let second = mod11(&format!("{}{}", account, first), 9) % 10;
        return digit == format!("{}{}", first, second);
    }

    let modulus_11 = mod11(account, 9);
    // Some banks write 1 in place of 0 and of 10.
    let alternative = if matches!(modulus_11, 0 | 10) {
        1
    } else {
        modulus_11
    };
    [first, modulus_11, alternative]
        .iter()
        .any(|accepted| accepted.to_string() == digit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(bank_code: &str, agency: &str, account: &str, digit: &str) -> bool {
        is_valid(&IsValidBankAccountParams {
            bank_code: bank_code.to_string(),
            agency: agency.to_string(),
            account: account.to_string(),
            digit: digit.to_string(),
        })
    }

    /// The check digits accepted for an account.
    fn accepted(bank_code: &str, agency: &str, account: &str) -> String {
        "0123456789PX"
            .chars()
            .filter(|digit| check(bank_code, agency, account, &digit.to_string()))
            .collect()
    }

    #[test]
    fn test_banks_with_their_own_rule() {
        assert_eq!(accepted("001", "1584", "00210169"), "6");
        assert_eq!(accepted("001", "15841", "0021016934"), "6");
        assert_eq!(accepted("001", "1584", "00000006"), "X");
        assert_eq!(accepted("033", "0189", "01017417"), "9");
        assert_eq!(accepted("041", "2664", "358507671"), "8");
        assert_eq!(accepted("041", "2664", "000000006"), "6");
        assert_eq!(accepted("104", "2004", "00100000448"), "6");
        assert_eq!(accepted("104", "0123", "000123456789"), "07");
        assert_eq!(accepted("237", "1425", "0238069"), "2");
        assert_eq!(accepted("237", "1425", "0000006"), "P");
        assert_eq!(accepted("260", "0001", "12345678"), "4");
        assert_eq!(accepted("260", "0001", "0000012345678"), "4");
        assert_eq!(accepted("341", "2545", "02366"), "1");
        assert_eq!(accepted("399", "0007", "853838"), "6");
        assert_eq!(accepted("745", "0075", "0007500465"), "8");
    }

    #[test]
    fn test_lengths() {
        assert!(!check("341", "02545", "02366", "1"));
        assert!(!check("341", "2545", "002366", "1"));
        assert!(!check("341", "2545", "02366", "11"));
        assert!(!check("077", "123456", "1", "1"));
        assert!(!check("077", "1", "12345678901234", "1"));
    }

    #[test]
    fn test_banks_without_a_public_rule() {
        assert_eq!(accepted("077", "0001", "1234567"), "0123456789");
        assert!(!check("077", "0001", "1234567", "12"));
    }

    #[test]
    fn test_generic_rule() {
        assert_eq!(accepted("070", "1234", "123456"), "016");
        assert_eq!(accepted("070", "1234", "6"), "17");
        assert!(check("070", "1234", "123456", "60"));
        assert!(!check("070", "1234", "123456", "66"));
    }

    #[test]
    fn test_ignores_symbols() {
        assert!(check(" 341 ", "25-45", "0.2366", "-1"));
        assert!(!check("341", "", "02366", "1"));
        assert!(!check("341", "2545", "abc", "1"));
        assert!(!check("341", "2545", "02366", ""));
    }

    #[test]
    fn test_digit_outside_ascii() {
        for digit in ["á", "٣", "ç1", "1é", "😀"] {
            assert!(!check("001", "5725", "01055025", digit), "{digit:?}");
        }
    }

    #[test]
    fn test_bank_code() {
        assert!(!check("999", "2545", "02366", "1"));
        assert!(!check("1", "2545", "02366", "1"));
        assert!(!check("", "2545", "02366", "1"));
    }
}
