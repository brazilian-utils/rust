/// Inscrição Estadual (IE, state tax registration) utilities.
///
/// Each state defines the length, the prefixes and the check digits of its own
/// registration number, published in the SINTEGRA rules.
use crate::mask;

/// Prefixes that Goiás gives to its registrations.
const GO_PREFIXES: &[&str] = &[
    "10", "11", "15", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29",
];
const PA_PREFIXES: &[&str] = &["15", "75", "76", "77", "78", "79"];

/// Weights of the 14-digit registration that Pernambuco no longer issues.
const PE_LEGACY_WEIGHTS: [u32; 13] = [5, 4, 3, 2, 1, 9, 8, 7, 6, 5, 4, 3, 2];

const SP_FIRST_WEIGHTS: [u32; 8] = [1, 3, 4, 5, 6, 7, 8, 10];
const SP_SECOND_WEIGHTS: [u32; 11] = [3, 2, 10, 9, 8, 7, 6, 5, 4, 3, 2];

/// Sums the digits of `body` by weights that fall by 1 from `start`. After the
/// weight 2, the count goes on from `wrap_to`.
fn weighted_sum(body: &[u32], start: u32, wrap_to: u32) -> u32 {
    let mut weight = start;
    let mut sum = 0;
    for digit in body {
        sum += digit * weight;
        weight -= 1;
        if weight == 1 {
            weight = wrap_to;
        }
    }
    sum
}

/// Sums the digits of `body` by weights that fall from `body.len() + 1` to 2.
fn descending_sum(body: &[u32]) -> u32 {
    weighted_sum(body, body.len() as u32 + 1, 1)
}

fn sum_with_weights(body: &[u32], weights: &[u32]) -> u32 {
    body.iter().zip(weights).map(|(d, w)| d * w).sum()
}

/// `modulus` minus the remainder, with 10 and above written as 0.
fn check_digit(sum: u32, modulus: u32) -> u32 {
    match modulus - sum % modulus {
        digit if digit >= 10 => 0,
        digit => digit,
    }
}

/// `body` followed by `digit`.
fn with_digit(body: &[u32], digit: u32) -> Vec<u32> {
    let mut extended = body.to_vec();
    extended.push(digit);
    extended
}

/// The most common rule: 9 digits, the last one being a modulus-11 check digit.
fn is_valid_mod_11(ie: &[u32]) -> bool {
    ie.len() == 9 && ie[8] == check_digit(descending_sum(&ie[..8]), 11)
}

/// Rule of Acre and the Federal District: 13 digits, 2 of them check digits.
fn is_valid_ac_df(ie: &[u32]) -> bool {
    if ie.len() != 13 {
        return false;
    }
    let first = check_digit(weighted_sum(&ie[..11], 4, 9), 11);
    let second = check_digit(weighted_sum(&with_digit(&ie[..11], first), 5, 9), 11);
    ie[11..] == [first, second]
}

fn is_valid_ap(ie: &[u32], number: u64) -> bool {
    if ie.len() != 9 {
        return false;
    }
    // Two ranges of older registrations add a constant to the sum.
    let (addend, digit_for_11) = match number / 10 {
        3_000_001..=3_017_000 => (5, 0),
        3_017_001..=3_019_022 => (9, 1),
        _ => (0, 0),
    };
    let digit = match 11 - (addend + descending_sum(&ie[..8])) % 11 {
        10 => 0,
        11 => digit_for_11,
        digit => digit,
    };
    ie[8] == digit
}

fn is_valid_ba(ie: &[u32]) -> bool {
    if !matches!(ie.len(), 8 | 9) {
        return false;
    }
    // The digit that picks the modulus is the first one, or the second one in
    // the 9-digit registrations.
    let modulus = match ie[ie.len() - 8] {
        6 | 7 | 9 => 11,
        _ => 10,
    };
    let body = &ie[..ie.len() - 2];
    let second = check_digit(descending_sum(body), modulus);
    let first = check_digit(descending_sum(&with_digit(body, second)), modulus);
    ie[ie.len() - 2..] == [first, second]
}

fn is_valid_go(ie: &[u32], number: u64) -> bool {
    if ie.len() != 9 {
        return false;
    }
    let body = number / 10;
    if body == 11_094_402 {
        return ie[8] <= 1;
    }
    let digit = match descending_sum(&ie[..8]) % 11 {
        0 => 0,
        1 => u32::from((10_103_105..=10_119_997).contains(&body)),
        rest => 11 - rest,
    };
    ie[8] == digit
}

fn is_valid_mg(ie: &[u32]) -> bool {
    if ie.len() != 13 {
        return false;
    }
    // The first digit is a modulus 10 over the body with a 0 after the third
    // digit, adding the digits of each product.
    let with_zero = [&ie[..3], &[0], &ie[3..11]].concat();
    let sum: u32 = with_zero
        .iter()
        .zip([1, 2].iter().cycle())
        .map(|(digit, weight)| digit * weight)
        .map(|product| product / 10 + product % 10)
        .sum();
    let first = (10 - sum % 10) % 10;
    let second = check_digit(weighted_sum(&with_digit(&ie[..11], first), 3, 11), 11);
    ie[11..] == [first, second]
}

fn is_valid_mt(ie: &[u32]) -> bool {
    if !matches!(ie.len(), 9 | 11) {
        return false;
    }
    let mut padded = vec![0; 11 - ie.len()];
    padded.extend_from_slice(ie);
    padded[10] == check_digit(weighted_sum(&padded[..10], 3, 9), 11)
}

fn is_valid_pe(ie: &[u32]) -> bool {
    match ie.len() {
        14 => {
            let digit = 11 - sum_with_weights(&ie[..13], &PE_LEGACY_WEIGHTS) % 11;
            ie[13] == digit % 10
        }
        9 => {
            let first = check_digit(descending_sum(&ie[..7]), 11);
            let second = check_digit(descending_sum(&with_digit(&ie[..7], first)), 11);
            ie[7..] == [first, second]
        }
        _ => false,
    }
}

fn is_valid_pr(ie: &[u32]) -> bool {
    if ie.len() != 10 {
        return false;
    }
    let first = check_digit(weighted_sum(&ie[..8], 3, 7), 11);
    let second = check_digit(weighted_sum(&with_digit(&ie[..8], first), 4, 7), 11);
    ie[8..] == [first, second]
}

fn is_valid_rn(ie: &[u32]) -> bool {
    let position = ie.len().saturating_sub(1);
    matches!(ie.len(), 9 | 10) && ie[position] == check_digit(descending_sum(&ie[..position]), 11)
}

fn is_valid_ro(ie: &[u32]) -> bool {
    ie.len() == 14 && ie[13] == (11 - weighted_sum(&ie[..13], 6, 9) % 11) % 10
}

fn is_valid_rr(ie: &[u32]) -> bool {
    ie.len() == 9 && ie[8] == sum_with_weights(&ie[..8], &[1, 2, 3, 4, 5, 6, 7, 8]) % 9
}

fn is_valid_sp(ie: &[u32]) -> bool {
    if ie.len() != 12 {
        return false;
    }
    let first = sum_with_weights(&ie[..8], &SP_FIRST_WEIGHTS) % 11 % 10;
    let second = sum_with_weights(&ie[..11], &SP_SECOND_WEIGHTS) % 11 % 10;
    ie[8] == first && ie[11] == second
}

/// The registration of a rural producer in São Paulo: `P0`, 7 more digits, the
/// check digit and 3 digits.
fn is_valid_sp_rural(digits: &str) -> bool {
    let ie = to_digits(digits);
    ie.len() == 12 && ie[0] == 0 && ie[8] == sum_with_weights(&ie[..8], &SP_FIRST_WEIGHTS) % 11 % 10
}

fn is_valid_to(ie: &[u32]) -> bool {
    match ie.len() {
        9 => is_valid_mod_11(ie),
        // The older registrations carry a type after the first 2 digits, which
        // does not enter the check digit.
        11 => {
            let is_type_known = matches!(ie[2..4], [0, 1..=3] | [9, 9]);
            is_type_known && is_valid_mod_11(&[&ie[..2], &ie[4..]].concat())
        }
        _ => false,
    }
}

fn to_digits(value: &str) -> Vec<u32> {
    value.chars().filter_map(|c| c.to_digit(10)).collect()
}

/// Validates a Brazilian Inscrição Estadual (state tax registration number) by
/// the rules of the given state (UF): length, prefix and check digits.
///
/// Everything that is not a digit is ignored, except in São Paulo, where the
/// `P` of the rural producers counts.
///
/// # Arguments
///
/// * `value` - The IE to validate, with or without mask characters.
/// * `state` - The 2-letter UF the IE belongs to (case-insensitive).
///
/// # Examples
///
/// ```
/// use brazilian_utils::ie::is_valid;
///
/// assert!(is_valid("110.042.490.114", "SP"));
/// assert!(is_valid("P-01100424.3/002", "SP"));
/// assert!(is_valid("99999993", "RJ"));
/// assert!(!is_valid("99999994", "RJ"));
/// assert!(!is_valid("110042490114", "XX"));
/// assert!(!is_valid("", "SP"));
/// ```
pub fn is_valid(value: &str, state: &str) -> bool {
    let uf = mask::trim(state).to_uppercase();

    if uf == "SP" {
        let ie = mask::only_alphanumerics(value);
        return match ie.strip_prefix('P') {
            Some(digits) => digits.len() == 12 && is_valid_sp_rural(digits),
            None => ie.len() == 12 && is_valid_sp(&to_digits(&ie)),
        };
    }

    let digits = mask::only_digits(value);
    let ie = &to_digits(&digits)[..];
    let starts_with = |prefixes: &[&str]| prefixes.iter().any(|p| digits.starts_with(p));
    // Too long for a number means too long for every state.
    let number: u64 = digits.parse().unwrap_or(0);

    match uf.as_str() {
        "AC" => starts_with(&["01"]) && is_valid_ac_df(ie),
        "AL" => starts_with(&["240", "243", "245", "247", "248"]) && is_valid_mod_11(ie),
        "AM" | "CE" | "ES" | "PB" | "PI" | "SC" | "SE" => is_valid_mod_11(ie),
        "AP" => starts_with(&["03"]) && is_valid_ap(ie, number),
        "BA" => is_valid_ba(ie),
        "DF" => starts_with(&["07", "08"]) && is_valid_ac_df(ie),
        "GO" => starts_with(GO_PREFIXES) && is_valid_go(ie, number),
        "MA" => starts_with(&["12"]) && is_valid_mod_11(ie),
        "MG" => is_valid_mg(ie),
        "MS" => starts_with(&["28", "50"]) && is_valid_mod_11(ie),
        "MT" => is_valid_mt(ie),
        "PA" => starts_with(PA_PREFIXES) && is_valid_mod_11(ie),
        "PE" => is_valid_pe(ie),
        "PR" => is_valid_pr(ie),
        "RJ" => ie.len() == 8 && ie[7] == check_digit(weighted_sum(&ie[..7], 2, 7), 11),
        "RN" => starts_with(&["20"]) && is_valid_rn(ie),
        "RO" => is_valid_ro(ie),
        "RR" => starts_with(&["24"]) && is_valid_rr(ie),
        "RS" => ie.len() == 10 && ie[9] == check_digit(weighted_sum(&ie[..9], 2, 9), 11),
        "TO" => is_valid_to(ie),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &[(&str, &str)] = &[
        ("AC", "0108368143106"),
        ("AC", "01.349.541/474-57"),
        ("AL", "248659758"),
        ("AL", "247424170"),
        ("AL", "240000005"),
        ("AM", "48.063.523-4"),
        ("AM", "036029572"),
        ("AM", "000000019"),
        ("AP", "036029572"),
        ("AP", "030123459"),
        ("AP", "030000080"),
        ("BA", "12345663"),
        ("BA", "74219145"),
        ("BA", "038343081"),
        ("CE", "853511942"),
        ("DF", "0754002000176"),
        ("DF", "0754002000508"),
        ("DF", "0830000100172"),
        ("ES", "639191444"),
        ("GO", "109161793"),
        ("GO", "159876540"),
        ("GO", "101031051"),
        ("MA", "120000008"),
        ("MA", "120000040"),
        ("MA", "120000130"),
        ("MG", "4333908330177"),
        ("MG", "4333908330410"),
        ("MG", "7489439278602"),
        ("MS", "280000006"),
        ("MS", "280000090"),
        ("MS", "280000030"),
        ("MT", "60474120469"),
        ("MT", "130000019"),
        ("MT", "13.000.001-9"),
        ("PA", "150000006"),
        ("PA", "150000260"),
        ("PA", "150000030"),
        ("PB", "853511942"),
        ("PB", "853512230"),
        ("PB", "853511950"),
        ("PE", "288625706"),
        ("PE", "123456797"),
        ("PE", "18.1.001.0000004-9"),
        ("PI", "052364534"),
        ("PR", "4447953604"),
        ("PR", "0000000191"),
        ("PR", "0000000000"),
        ("RJ", "62545372"),
        ("RJ", "62545470"),
        ("RJ", "62545380"),
        ("RN", "2007693232"),
        ("RN", "2003569880"),
        ("RN", "203569881"),
        ("RO", "01078042249629"),
        ("RO", "01078042249670"),
        ("RO", "01078042249751"),
        ("RR", "240061536"),
        ("RR", "240000001"),
        ("RS", "0305169149"),
        ("RS", "1202762660"),
        ("RS", "1202762120"),
        ("SC", "330430572"),
        ("SE", "017682606"),
        ("SP", "110042490114"),
        ("SP", "P011004243002"),
        ("SP", "P-01100424.3/002"),
        ("TO", "01027737427"),
        ("TO", "294467696"),
        ("TO", "294150870"),
        ("go", "109161793"),
    ];

    const INVALID: &[(&str, &str)] = &[
        ("AC", "0187634580933"),
        ("AC", "0187634580924"),
        ("AL", "248659759"),
        ("AL", "258659750"),
        ("AM", "036029573"),
        ("AM", "0036029572"),
        ("AP", "036029573"),
        ("AP", "0306029570"),
        ("BA", "12345636"),
        ("BA", "74219154"),
        ("CE", "853511943"),
        ("CE", "0853511942"),
        ("DF", "0108368143017"),
        ("DF", "07008368143094"),
        ("ES", "639191445"),
        ("ES", "0639191444"),
        ("GO", "109161794"),
        ("GO", "121031131"),
        ("MA", "120000007"),
        ("MA", "109161793"),
        ("MG", "4333908330167"),
        ("MG", "04333908330177"),
        ("MS", "280000031"),
        ("MS", "0280000006"),
        ("MT", "12345678901"),
        ("MT", "1234567890112"),
        ("PA", "120000008"),
        ("PA", "0150000006"),
        ("PB", "0853511942"),
        ("PB", "853511943"),
        ("PE", "0925870110"),
        ("PE", "925870101"),
        ("PR", "04447953604"),
        ("PR", "4447953640"),
        ("RJ", "20441620"),
        ("RJ", "020441623"),
        ("RN", "2007693231"),
        ("RN", "0203569881"),
        ("RO", "01078042249756"),
        ("RO", "001078042249627"),
        ("RR", "240061537"),
        ("RR", "2400615366"),
        ("RS", "2007693232"),
        ("RS", "02007693230"),
        ("SP", "1110042494114"),
        ("SP", "110042490113"),
        ("TO", "01047737427"),
        ("TO", "29000000947"),
    ];

    #[test]
    fn test_is_valid_per_state() {
        for (state, value) in VALID {
            assert!(is_valid(value, state), "{} {}", state, value);
        }
        for (state, value) in INVALID {
            assert!(!is_valid(value, state), "{} {}", state, value);
        }
    }

    #[test]
    fn test_sp_produtor_rural() {
        assert!(is_valid("P011004243002", "SP"));
        assert!(is_valid("p-01100424.3/002", "SP"));
        assert!(!is_valid("P011004244002", "SP"));
        assert!(!is_valid("P01100424300", "SP"));
        assert!(!is_valid("P111004244002", "SP"));
    }

    #[test]
    fn test_unknown_state() {
        assert!(!is_valid("110042490114", "XX"));
        assert!(!is_valid("110042490114", ""));
        assert!(is_valid("110042490114", " sp "));
    }

    #[test]
    fn test_out_of_the_ordinary_values() {
        for state in ["SP", "RJ", "RN", "BA", "MT", "GO"] {
            assert!(!is_valid("", state));
            assert!(!is_valid("   ", state));
            assert!(!is_valid("ç😀", state));
            assert!(!is_valid(&"9".repeat(40), state));
        }
    }
}
