//! Module for Brazilian Boleto (payment slip) utilities
//!
//! This module provides validation functions for boleto digitable lines.
//! A boleto digitable line is a 47-digit numeric string that contains
//! payment information and verification digits.

use crate::mask;
use chrono::{Duration, Local, NaiveDate};
use regex::Regex;
use std::sync::OnceLock;

/// Length of a valid boleto digitable line (47 digits)
const DIGITABLE_LINE_LENGTH: usize = 47;

/// Position of the check digit in the parsed barcode (mod 11)
const CHECK_DIGIT_MOD11_POSITION: usize = 4;

/// Weights used for mod 10 calculation (alternating 2 and 1)
const MOD10_WEIGHTS: [u32; 2] = [2, 1];

/// Configuration for mod 11 weights
const MOD11_WEIGHT_INITIAL: u32 = 2;
const MOD11_WEIGHT_END: u32 = 9;

/// Positions used to convert digitable line to barcode format
const DIGITABLE_LINE_TO_BOLETO_CONVERT_POSITIONS: [(usize, usize); 5] =
    [(0, 4), (32, 47), (4, 9), (10, 20), (21, 31)];

/// Partials to verify using mod 10 algorithm
const PARTIALS_TO_VERIFY_MOD10: [(usize, usize, usize); 3] = [
    (0, 9, 9), // start, end, digit_index
    (10, 20, 20),
    (21, 31, 31),
];

// HELPER FUNCTIONS
// ================

/// Removes all non-numeric characters from a string
///
/// # Arguments
///
/// * `input` - The input string
///
/// # Returns
///
/// A string containing only numeric characters
fn only_numbers(input: &str) -> String {
    input.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Reverses a string
///
/// # Arguments
///
/// * `input` - The input string
///
/// # Returns
///
/// The reversed string
fn reverse(input: &str) -> String {
    input.chars().rev().collect()
}

/// Validates if the length is correct
///
/// # Arguments
///
/// * `digitable_line` - The digitable line with only numbers
///
/// # Returns
///
/// `true` if length is 47, `false` otherwise
fn is_valid_length(digitable_line: &str) -> bool {
    digitable_line.len() == DIGITABLE_LINE_LENGTH
}

/// Calculate mod 10 check digit for a given partial string
///
/// The algorithm:
/// 1. Reverse the string
/// 2. Multiply each digit by alternating weights (2, 1, 2, 1, ...)
/// 3. If result > 9, add 1 + (result % 10), else add result
/// 4. Return (10 - (sum % 10)) if sum % 10 > 0, else 0
///
/// # Arguments
///
/// * `partial` - The partial string to calculate mod 10 for
///
/// # Returns
///
/// The calculated mod 10 digit
fn get_mod10(partial: &str) -> u32 {
    let partial_reversed = reverse(partial);
    let mut sum: u32 = 0;

    for (index, ch) in partial_reversed.chars().enumerate() {
        let digit = ch.to_digit(10).unwrap_or(0);
        let weight = MOD10_WEIGHTS[index % 2];
        let multiplier = digit * weight;

        if multiplier > 9 {
            sum += 1 + (multiplier % 10);
        } else {
            sum += multiplier;
        }
    }

    let mod10 = sum % 10;
    if mod10 > 0 {
        10 - mod10
    } else {
        0
    }
}

/// Validates the three partial sections using mod 10 algorithm
///
/// # Arguments
///
/// * `digitable_line` - The complete digitable line (47 digits)
///
/// # Returns
///
/// `true` if all three partials are valid, `false` otherwise
fn validate_digitable_line_partials(digitable_line: &str) -> bool {
    for &(start, end, digit_index) in &PARTIALS_TO_VERIFY_MOD10 {
        let partial = &digitable_line[start..end];
        let mod10 = get_mod10(partial);

        let digit_char = digitable_line.chars().nth(digit_index).unwrap();
        let digit = digit_char.to_digit(10).unwrap_or(0);

        if digit != mod10 {
            return false;
        }
    }
    true
}

/// Parse digitable line to barcode format by extracting specific positions
///
/// # Arguments
///
/// * `digitable_line` - The complete digitable line (47 digits)
///
/// # Returns
///
/// The parsed barcode string
fn parse_digitable_line(digitable_line: &str) -> String {
    let mut result = String::new();

    for &(start, end) in &DIGITABLE_LINE_TO_BOLETO_CONVERT_POSITIONS {
        result.push_str(&digitable_line[start..end]);
    }

    result
}

/// Calculate mod 11 check digit
///
/// The algorithm:
/// 1. Reverse the string
/// 2. Multiply each digit by weights cycling from 2 to 9
/// 3. Sum all results
/// 4. Calculate mod 11 of the sum
/// 5. If mod11 != 0 and != 1, return 11 - mod11, else return 1
///
/// # Arguments
///
/// * `value` - The value string to calculate mod 11 for
///
/// # Returns
///
/// The calculated mod 11 digit
fn get_mod11(value: &str) -> u32 {
    let mut weight = MOD11_WEIGHT_INITIAL;
    let mut sum: u32 = 0;
    let value_reversed = reverse(value);

    for ch in value_reversed.chars() {
        let digit = ch.to_digit(10).unwrap_or(0);
        sum += digit * weight;

        if weight < MOD11_WEIGHT_END {
            weight += 1;
        } else {
            weight = MOD11_WEIGHT_INITIAL;
        }
    }

    let mod11 = sum % 11;
    if mod11 != 0 && mod11 != 1 {
        11 - mod11
    } else {
        1
    }
}

/// Validates the mod 11 check digit
///
/// # Arguments
///
/// * `digitable_line` - The complete digitable line (47 digits)
///
/// # Returns
///
/// `true` if the mod 11 check digit is valid, `false` otherwise
fn validate_mod11_check_digit(digitable_line: &str) -> bool {
    let parsed = parse_digitable_line(digitable_line);

    // Concatenate everything except the check digit at position 4
    let value_without_check_digit = format!(
        "{}{}",
        &parsed[0..CHECK_DIGIT_MOD11_POSITION],
        &parsed[CHECK_DIGIT_MOD11_POSITION + 1..]
    );

    let mod11 = get_mod11(&value_without_check_digit);
    let check_digit_char = parsed.chars().nth(CHECK_DIGIT_MOD11_POSITION).unwrap();
    let check_digit = check_digit_char.to_digit(10).unwrap_or(0);

    check_digit == mod11
}

use rand::Rng;

/// Applies a grouped mask to a digit string, as far as the digits go.
fn apply_grouped_mask(digits: &str, group_sizes: &[usize], separators: &[&str]) -> String {
    let mut result = String::new();
    let mut pos = 0;

    for (i, &size) in group_sizes.iter().enumerate() {
        if pos >= digits.len() {
            break;
        }
        let end = (pos + size).min(digits.len());
        result.push_str(&digits[pos..end]);
        pos = end;

        if pos >= digits.len() {
            break;
        }
        if i < separators.len() {
            result.push_str(separators[i]);
        }
    }

    result
}

/// Removes boleto formatting and keeps only digits, capped to 47 digits (48
/// for a boleto de arrecadação, recognized by a leading `8`).
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::parse;
///
/// assert_eq!(
///     parse("10491.44338 55119.000002 00000.000141 3 25230000093423"),
///     "10491443385511900000200000000141325230000093423"
/// );
/// ```
pub fn parse(value: &str) -> String {
    let digits = only_numbers(value);
    let cap = if digits.starts_with('8') { 48 } else { 47 };
    digits.chars().take(cap).collect()
}

/// Formats a boleto linha digitável with its printed mask.
///
/// The 47-digit cobrança bancária linha digitável is grouped as
/// `00000.00000 00000.000000 00000.000000 0 00000000000000`. A 48-digit
/// linha digitável starting with `8` (boleto de arrecadação) gets four
/// blocks of 11 digits, each followed by its check digit.
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::format;
///
/// assert_eq!(
///     format("10491443385511900000200000000141325230000093423"),
///     "10491.44338 55119.000002 00000.000141 3 25230000093423"
/// );
/// assert_eq!(format("104914"), "10491.4");
/// assert_eq!(format(""), "");
/// ```
pub fn format(value: &str) -> String {
    let digits: String = value.chars().filter(|c| c.is_ascii_digit()).collect();

    if digits.starts_with('8') && digits.len() > 44 {
        apply_grouped_mask(
            &digits,
            &[11, 1, 11, 1, 11, 1, 11, 1],
            &["-", " ", "-", " ", "-", " ", "-"],
        )
    } else {
        apply_grouped_mask(
            &digits,
            &[5, 5, 5, 6, 5, 6, 1, 14],
            &[".", " ", ".", " ", ".", " ", " "],
        )
    }
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatBoletoOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a boleto like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::{format_with_options, FormatBoletoOptions};
///
/// let options = FormatBoletoOptions { pad: Some(true) };
/// assert_eq!(
///     format_with_options("104914", Some(options)),
///     "00000.00000 00000.000000 00000.000000 0 00000000104914"
/// );
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatBoletoOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    let digits = mask::only_digits(value);

    let pattern = if digits.len() == 48 && digits.starts_with('8') {
        "00000000000-0 00000000000-0 00000000000-0 00000000000-0"
    } else {
        "00000.00000 00000.000000 00000.000000 0 00000000000000"
    };
    mask::apply(&digits, pattern, pad)
}

/// Generates a valid random Brazilian bank slip (boleto) number: a 47-digit
/// cobrança bancária linha digitável that passes [`is_valid`].
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::{generate, is_valid};
///
/// let boleto = generate();
/// assert_eq!(boleto.len(), 47);
/// assert!(is_valid(&boleto));
/// ```
pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    let rand_digits = |rng: &mut rand::rngs::ThreadRng, n: usize| -> String {
        (0..n).map(|_| rng.gen_range(0..=9).to_string()).collect()
    };

    let field0_4 = rand_digits(&mut rng, 4);
    let field4_9 = rand_digits(&mut rng, 5);
    let part1_data = format!("{}{}", field0_4, field4_9);
    let check1 = get_mod10(&part1_data);

    let field10_20 = rand_digits(&mut rng, 10);
    let check2 = get_mod10(&field10_20);

    let field21_31 = rand_digits(&mut rng, 10);
    let check3 = get_mod10(&field21_31);

    let field33_47 = rand_digits(&mut rng, 14);

    let barcode_without_dv = format!(
        "{}{}{}{}{}",
        field0_4, field33_47, field4_9, field10_20, field21_31
    );
    let dv = get_mod11(&barcode_without_dv);

    format!(
        "{}{}{}{}{}{}{}{}{}",
        field0_4, field4_9, check1, field10_20, check2, field21_31, check3, dv, field33_47
    )
}

/// Parameters of [`generate_with_params`].
#[derive(Debug, Clone, Default)]
pub struct GenerateBoletoParams {
    /// `"bancario"` (the default) or `"arrecadacao"`.
    pub boleto_type: Option<String>,
}

/// Generates a valid random boleto of a given type: a 47-digit linha digitável
/// de cobrança bancária, or a 48-digit one de arrecadação.
///
/// The boleto bancário is always in reais, and its due date factor is `0000`
/// (no due date) or a number from 1000 to 9999.
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::{generate_with_params, get_info, GenerateBoletoParams};
///
/// let boleto = generate_with_params(Some(GenerateBoletoParams {
///     boleto_type: Some("arrecadacao".to_string()),
/// }));
/// assert_eq!(boleto.len(), 48);
/// assert!(get_info(&boleto, None).is_some());
/// ```
pub fn generate_with_params(params: Option<GenerateBoletoParams>) -> String {
    match params.and_then(|p| p.boleto_type).as_deref() {
        Some("arrecadacao") => generate_arrecadacao(),
        _ => generate_bancario(),
    }
}

/// `length` random digits.
fn random_digits(length: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..length)
        .map(|_| char::from(b'0' + rng.gen_range(0..=9u8)))
        .collect()
}

fn generate_bancario() -> String {
    let field1 = format!("{}9{}", random_digits(3), random_digits(5));
    let field2 = random_digits(10);
    let field3 = random_digits(10);
    // 999 stands for a boleto without due date.
    let factor = match rand::thread_rng().gen_range(999..=9999) {
        999 => 0,
        factor => factor,
    };
    let tail = format!("{:04}{}", factor, random_digits(10));

    let check_digit = get_mod11(&format!(
        "{}{}{}{}{}",
        &field1[..4],
        tail,
        &field1[4..],
        field2,
        field3
    ));

    format!(
        "{}{}{}{}{}{}{}{}",
        field1,
        get_mod10(&field1),
        field2,
        get_mod10(&field2),
        field3,
        get_mod10(&field3),
        check_digit,
        tail
    )
}

fn generate_arrecadacao() -> String {
    let mut rng = rand::thread_rng();
    // Third digit: 6 and 7 use modulo 10, 8 and 9 use modulo 11.
    let identifier = rng.gen_range(6..=9);
    let check_digit = if identifier <= 7 {
        get_mod10
    } else {
        get_mod11_arrecadacao
    };

    let head = format!("8{}{}", rng.gen_range(1..=7), identifier);
    let body = random_digits(40);
    let barcode = format!(
        "{}{}{}",
        head,
        check_digit(&format!("{}{}", head, body)),
        body
    );

    (0..4)
        .map(|i| &barcode[i * 11..(i + 1) * 11])
        .map(|block| format!("{}{}", block, check_digit(block)))
        .collect()
}

// PUBLIC API
// ==========

/// Validates if a given boleto digitable line is valid
///
/// A boleto digitable line is a 47-digit numeric identifier used in Brazilian
/// bank slips (boletos). This function validates:
/// - The length (must be 47 digits after removing non-numeric characters)
/// - Three mod 10 check digits for different sections
/// - One mod 11 check digit for the entire barcode
///
/// # Arguments
///
/// * `digitable_line` - The digitable line to validate (can contain spaces or dots)
///
/// # Returns
///
/// `true` if the digitable line is valid, `false` otherwise
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::is_valid;
///
/// assert!(is_valid("00190000090114971860168524522114675860000102656"));
/// assert!(is_valid("0019000009 01149.718601 68524.522114 6 75860000102656"));
/// assert!(!is_valid("00190000020114971860168524522114675860000102656"));
/// assert!(!is_valid(""));
/// ```
pub fn is_valid(digitable_line: &str) -> bool {
    let digitable_line_numbers = only_numbers(digitable_line);

    if !is_valid_length(&digitable_line_numbers) {
        return false;
    }

    if !validate_digitable_line_partials(&digitable_line_numbers) {
        return false;
    }

    validate_mod11_check_digit(&digitable_line_numbers)
}

/// Alias for `is_valid` function for consistency with other modules
///
/// # Arguments
///
/// * `digitable_line` - The digitable line to validate
///
/// # Returns
///
/// `true` if the digitable line is valid, `false` otherwise
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::validate;
///
/// assert!(validate("00190000090114971860168524522114675860000102656"));
/// assert!(!validate("00190000020114971860168524522114675860000102656"));
/// ```
pub fn validate(digitable_line: &str) -> bool {
    is_valid(digitable_line)
}

/// Base date of the fator de vencimento (due date factor).
const DUE_DATE_BASE: (i32, u32, u32) = (1997, 10, 7);

/// Days between two dates that share the same fator de vencimento.
const DUE_DATE_CYCLE: i64 = 9000;

/// Smallest fator de vencimento: below it, the boleto has no due date.
const DUE_DATE_MIN_FACTOR: i64 = 1000;

/// Days before and after the reference date in which a due date is searched.
const DUE_DATE_RANGE: (i64, i64) = (-3000, 5500);

/// Parsed fields of a boleto, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct BoletoInfo {
    /// Amount in cents.
    pub amount: u64,
    /// `None` when the boleto carries no due date.
    pub expiration_date: Option<NaiveDate>,
    /// 3-digit COMPE code; empty for a boleto de arrecadação.
    pub bank_code: String,
    /// ISPB of the issuer, only for a slip that carries it instead of the
    /// amount (bank `988`).
    pub ispb: Option<String>,
    /// `"arrecadacao"` for a boleto de arrecadação.
    pub boleto_type: Option<String>,
    /// Segment of a boleto de arrecadação.
    pub segment: Option<u32>,
    /// Amount in reais of a boleto de arrecadação.
    pub value: Option<f64>,
    /// Whether the amount of a boleto de arrecadação is an effective value
    /// instead of a reference quantity.
    pub has_effective_value: Option<bool>,
}

/// Calculate the mod 11 check digit of a boleto de arrecadação, whose
/// remainders 0 and 1 give 0 instead of 1
fn get_mod11_arrecadacao(value: &str) -> u32 {
    let sum: u32 = value
        .chars()
        .rev()
        .zip((MOD11_WEIGHT_INITIAL..=MOD11_WEIGHT_END).cycle())
        .map(|(ch, weight)| ch.to_digit(10).unwrap_or(0) * weight)
        .sum();

    match sum % 11 {
        0 | 1 => 0,
        remainder => 11 - remainder,
    }
}

/// Reads a boleto de arrecadação: the 48-digit linha digitável or the 44-digit
/// barcode
fn get_arrecadacao_info(digits: &str) -> Option<BoletoInfo> {
    let blocks: Vec<&str> = match digits.len() {
        48 => (0..4).map(|i| &digits[i * 12..i * 12 + 12]).collect(),
        44 => Vec::new(),
        _ => return None,
    };
    let barcode: String = if blocks.is_empty() {
        digits.to_string()
    } else {
        blocks.iter().map(|block| &block[..11]).collect()
    };

    let check_digit: fn(&str) -> u32 = match &barcode[2..3] {
        "6" | "7" => get_mod10,
        "8" | "9" => get_mod11_arrecadacao,
        _ => return None,
    };
    let matches = |value: &str, digit: &str| digit == check_digit(value).to_string();
    let without_check_digit = format!("{}{}", &barcode[..3], &barcode[4..]);
    if !matches(&without_check_digit, &barcode[3..4])
        || !blocks
            .iter()
            .all(|block| matches(&block[..11], &block[11..]))
    {
        return None;
    }

    let segment: u32 = barcode[1..2].parse().ok()?;
    if segment == 0 || segment == 8 {
        return None;
    }

    let amount: u64 = barcode[4..15].parse().ok()?;
    Some(BoletoInfo {
        amount,
        expiration_date: None,
        bank_code: String::new(),
        ispb: None,
        boleto_type: Some("arrecadacao".to_string()),
        segment: Some(segment),
        value: Some(amount as f64 / 100.0),
        has_effective_value: Some(matches!(&barcode[2..3], "6" | "8")),
    })
}

/// Resolves a fator de vencimento to the date nearest to the reference date
fn get_expiration_date(factor: i64, reference_date: NaiveDate) -> Option<NaiveDate> {
    if factor < DUE_DATE_MIN_FACTOR {
        return None;
    }

    let (year, month, day) = DUE_DATE_BASE;
    let base = NaiveDate::from_ymd_opt(year, month, day)?;
    let reference = (reference_date - base).num_days();
    let cycle = (reference - factor).div_euclid(DUE_DATE_CYCLE).max(0);
    let candidates = [cycle, cycle + 1].map(|c| c * DUE_DATE_CYCLE + factor);

    let (before, after) = DUE_DATE_RANGE;
    let days = candidates
        .into_iter()
        .find(|days| (before..=after).contains(&(days - reference)))
        .or_else(|| {
            candidates
                .into_iter()
                .min_by_key(|days| (days - reference).abs())
        })?;

    base.checked_add_signed(Duration::days(days))
}

/// Reads the amount, the due date and the bank code of a boleto: the linha
/// digitável or the barcode of a cobrança bancária or of a boleto de
/// arrecadação.
///
/// The fator de vencimento was reset on 2025-02-22, so it maps to two dates
/// 9000 days apart. The date from 3000 days before to 5500 days after
/// `reference_date` is chosen. Pass a `reference_date` whenever the answer has
/// to stay the same as time passes.
///
/// # Arguments
///
/// * `value` - The boleto. Unlike [`is_valid`], the 44-digit barcode and the
///   boleto de arrecadação are accepted, only spaces, dots, hyphens and slashes
///   may separate the digits, and the currency code must be `9` (real).
/// * `reference_date` - The date used to resolve the due date; today by
///   default.
///
/// # Returns
///
/// The fields, or `None` when the boleto is not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::boleto::get_info;
/// use chrono::NaiveDate;
///
/// let info = get_info(
///     "00190000090114971860168524522114675860000102656",
///     NaiveDate::from_ymd_opt(2018, 7, 1),
/// )
/// .unwrap();
/// assert_eq!(info.amount, 102656);
/// assert_eq!(info.bank_code, "001");
/// assert_eq!(info.expiration_date, NaiveDate::from_ymd_opt(2018, 7, 15));
///
/// assert_eq!(get_info("123", None), None);
/// ```
pub fn get_info(value: &str, reference_date: Option<NaiveDate>) -> Option<BoletoInfo> {
    static FORMAT: OnceLock<Regex> = OnceLock::new();
    let format = FORMAT
        .get_or_init(|| Regex::new(r"^[0-9]+(?:[\s.\-/]+[0-9]+)*$").expect("Invalid boleto regex"));
    if !format.is_match(value.trim()) {
        return None;
    }

    let digits = only_numbers(value);
    if digits.starts_with('8') && digits.len() != DIGITABLE_LINE_LENGTH {
        return get_arrecadacao_info(&digits);
    }

    let barcode = match digits.len() {
        44 => digits,
        DIGITABLE_LINE_LENGTH if validate_digitable_line_partials(&digits) => {
            parse_digitable_line(&digits)
        }
        _ => return None,
    };

    // Bank 988 with currency code 0 carries the ISPB of the issuer.
    let is_ispb_only = barcode.starts_with("9880") && &barcode[5..11] == "000000";
    let without_check_digit = format!(
        "{}{}",
        &barcode[..CHECK_DIGIT_MOD11_POSITION],
        &barcode[CHECK_DIGIT_MOD11_POSITION + 1..]
    );
    if (&barcode[3..4] != "9" && !is_ispb_only)
        || get_mod11(&without_check_digit).to_string() != barcode[4..5]
    {
        return None;
    }

    let reference_date = reference_date.unwrap_or_else(|| Local::now().date_naive());
    let factor: i64 = barcode[5..9].parse().ok()?;
    Some(BoletoInfo {
        amount: if is_ispb_only {
            0
        } else {
            barcode[9..19].parse().ok()?
        },
        expiration_date: get_expiration_date(factor, reference_date),
        bank_code: barcode[0..3].to_string(),
        ispb: is_ispb_only.then(|| barcode[11..19].to_string()),
        boleto_type: None,
        segment: None,
        value: None,
        has_effective_value: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_only_numbers() {
        assert_eq!(only_numbers("123.456.789-01"), "12345678901");
        assert_eq!(
            only_numbers("0019000009 01149.718601"),
            "001900000901149718601"
        );
        assert_eq!(only_numbers("abc123def456"), "123456");
    }

    #[test]
    fn test_reverse() {
        assert_eq!(reverse("12345"), "54321");
        assert_eq!(reverse("abc"), "cba");
        assert_eq!(reverse(""), "");
    }

    #[test]
    fn test_is_valid_length() {
        assert!(is_valid_length(
            "00190000090114971860168524522114675860000102656"
        ));
        assert!(!is_valid_length(""));
        assert!(!is_valid_length("000111"));
        assert!(!is_valid_length(
            "0019000009011497186016852452211467586000010265600"
        ));
    }

    #[test]
    fn test_get_mod10() {
        // Test cases derived from the validation algorithm
        // For "001900000", the expected mod 10 at position 9 should be 9
        let result = get_mod10("001900000");
        assert_eq!(result, 9);
    }

    #[test]
    fn test_validate_digitable_line_partials() {
        // Valid boleto
        assert!(validate_digitable_line_partials(
            "00190000090114971860168524522114675860000102656"
        ));

        // Invalid first partial (digit at position 9)
        assert!(!validate_digitable_line_partials(
            "00190000020114971860168524522114675860000102656"
        ));
    }

    #[test]
    fn test_parse_digitable_line() {
        let parsed = parse_digitable_line("00190000090114971860168524522114675860000102656");
        // Expected: positions [0..4] + [32..47] + [4..9] + [10..20] + [21..31]
        // = "0019" + "675860000102656" + "00000" + "01149718601" + "68524522114"
        assert_eq!(parsed.len(), 44);
    }

    #[test]
    fn test_validate_mod11_check_digit() {
        // Valid boleto - should pass mod11 check
        assert!(validate_mod11_check_digit(
            "00190000090114971860168524522114675860000102656"
        ));

        // This boleto passes mod10 checks but fails mod11
        // (position 33 changed from 6 to 9, which is in the barcode check digit area)
        assert!(!validate_mod11_check_digit(
            "00190000090114971860168524522114975860000102656"
        ));
    }

    #[test]
    fn test_is_valid_empty_string() {
        assert!(!is_valid(""));
    }

    #[test]
    fn test_is_valid_short_string() {
        assert!(!is_valid("000111"));
    }

    #[test]
    fn test_is_valid_invalid_first_check_digit() {
        assert!(!is_valid("00190000020114971860168524522114675860000102656"));
    }

    #[test]
    fn test_is_valid_invalid_main_check_digit() {
        assert!(!is_valid("00190000090114971860168524522114975860000102656"));
    }

    #[test]
    fn test_is_valid_valid_boleto() {
        assert!(is_valid("00190000090114971860168524522114675860000102656"));
    }

    #[test]
    fn test_is_valid_with_formatting() {
        assert!(is_valid(
            "0019000009 01149.718601 68524.522114 6 75860000102656"
        ));
    }

    #[test]
    fn test_format() {
        assert_eq!(
            format("10491443385511900000200000000141325230000093423"),
            "10491.44338 55119.000002 00000.000141 3 25230000093423"
        );
        assert_eq!(format("104914"), "10491.4");
        assert_eq!(format(""), "");
    }

    #[test]
    fn test_parse() {
        assert_eq!(
            parse("10491.44338 55119.000002 00000.000141 3 25230000093423"),
            "10491443385511900000200000000141325230000093423"
        );
        assert_eq!(
            parse("84610000000-5 24610029110-2 00546033900-4 69589506108-0"),
            "846100000005246100291102005460339004695895061080"
        );
        assert_eq!(parse(""), "");
    }

    #[test]
    fn test_generate() {
        for _ in 0..20 {
            let boleto = generate();
            assert_eq!(boleto.len(), 47);
            assert!(
                is_valid(&boleto),
                "generated boleto should be valid: {}",
                boleto
            );
        }
    }

    #[test]
    fn test_validate_alias() {
        assert!(validate("00190000090114971860168524522114675860000102656"));
        assert!(!validate("00190000020114971860168524522114675860000102656"));
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("", None),
            ("00190000090114971860168524522114775860000102656", None),
            ("00170000010114971860168524522114275860000102656", None),
            (
                "98800000060114971860168524522114100000018236120",
                Some(BoletoInfo {
                    amount: 0,
                    expiration_date: None,
                    bank_code: "988".to_string(),
                    ispb: Some("18236120".to_string()),
                    boleto_type: None,
                    segment: None,
                    value: None,
                    has_effective_value: None,
                }),
            ),
            ("abc", None),
            (
                "846100000005246100291102005460339004695895061080",
                Some(BoletoInfo {
                    amount: 2461,
                    expiration_date: None,
                    bank_code: "".to_string(),
                    ispb: None,
                    boleto_type: Some("arrecadacao".to_string()),
                    segment: Some(4),
                    value: Some(24.61),
                    has_effective_value: Some(true),
                }),
            ),
            ("80491758600001026560000001149718606852452211", None),
            ("84610000000246100291100054603390069589506109", None),
            (
                "abc00190000090114971860168524522114675860000102656zzz",
                None,
            ),
            (
                "00191000000001026560000001149718606852452211",
                Some(BoletoInfo {
                    amount: 102656,
                    expiration_date: None,
                    bank_code: "001".to_string(),
                    ispb: None,
                    boleto_type: None,
                    segment: None,
                    value: None,
                    has_effective_value: None,
                }),
            ),
            (
                "98801000000182361200000001149718606852452211",
                Some(BoletoInfo {
                    amount: 0,
                    expiration_date: None,
                    bank_code: "988".to_string(),
                    ispb: Some("18236120".to_string()),
                    boleto_type: None,
                    segment: None,
                    value: None,
                    has_effective_value: None,
                }),
            ),
            (
                "84610000000246100291100054603390069589506108",
                Some(BoletoInfo {
                    amount: 2461,
                    expiration_date: None,
                    bank_code: "".to_string(),
                    ispb: None,
                    boleto_type: Some("arrecadacao".to_string()),
                    segment: Some(4),
                    value: Some(24.61),
                    has_effective_value: Some(true),
                }),
            ),
            (
                "84610000000-5 24610029110-2 00546033900-4 69589506108-0",
                Some(BoletoInfo {
                    amount: 2461,
                    expiration_date: None,
                    bank_code: "".to_string(),
                    ispb: None,
                    boleto_type: Some("arrecadacao".to_string()),
                    segment: Some(4),
                    value: Some(24.61),
                    has_effective_value: Some(true),
                }),
            ),
            (
                "847900000005246100291102005460339004695895061080",
                Some(BoletoInfo {
                    amount: 2461,
                    expiration_date: None,
                    bank_code: "".to_string(),
                    ispb: None,
                    boleto_type: Some("arrecadacao".to_string()),
                    segment: Some(4),
                    value: Some(24.61),
                    has_effective_value: Some(false),
                }),
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(get_info(value, None), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_info_contract_cases_with_reference_date() {
        // Slip of R$ 1.026,56, with the factor and the check digit changed.
        let cases = [
            ("675860000", (2025, 6, 15), Some((2018, 7, 15))),
            ("100000000", (2025, 6, 15), None),
            ("209990000", (2025, 6, 15), None),
            ("210000000", (2025, 6, 15), Some((2025, 2, 22))),
            ("810010000", (2025, 6, 15), Some((2025, 2, 23))),
            ("799990000", (2025, 6, 15), Some((2025, 2, 21))),
            ("576540000", (2025, 6, 15), Some((2018, 9, 21))),
            ("489990000", (2025, 6, 15), Some((2022, 5, 28))),
            ("350000000", (2025, 6, 15), Some((2036, 2, 5))),
            ("210000000", (2000, 7, 1), Some((2000, 7, 3))),
            // Neither date is inside the range: the nearest one.
            ("466140000", (2025, 6, 15), Some((2015, 11, 16))),
            // The date inside the range wins over the nearest one.
            ("210000000", (2011, 6, 16), Some((2025, 2, 22))),
            ("210000000", (1985, 6, 12), Some((2000, 7, 3))),
            ("970000000", (2000, 1, 1), Some((2016, 12, 6))),
            ("488410000", (2000, 1, 1), Some((2021, 12, 21))),
            ("799990000", (2000, 1, 1), Some((2025, 2, 21))),
            ("488410000", (2003, 1, 1), Some((2021, 12, 21))),
            ("350000000", (2026, 9, 29), Some((2036, 2, 5))),
            ("350000000", (2015, 1, 1), Some((2011, 6, 16))),
        ];
        let date = |(y, m, d)| NaiveDate::from_ymd_opt(y, m, d);
        for (factor, reference, expected) in cases {
            let line = format!("00190000090114971860168524522114{factor}102656");
            let info = get_info(&line, date(reference)).expect(&line);
            assert_eq!(info.amount, 102656, "{line}");
            assert_eq!(info.bank_code, "001", "{line}");
            assert_eq!(
                info.expiration_date,
                expected.and_then(date),
                "{line} {reference:?}"
            );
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
            assert_eq!(get_info(value, None), None, "{value:?}");
        }
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatBoletoOptions { pad: Some(pad) });
        assert_eq!(
            format_with_options("104914", pad(true)),
            "00000.00000 00000.000000 00000.000000 0 00000000104914"
        );
        assert_eq!(format_with_options("104914", pad(false)), format("104914"));
        assert_eq!(format_with_options("104914", None), format("104914"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }

    #[test]
    fn test_generate_with_params() {
        for _ in 0..200 {
            let boleto = generate_with_params(None);
            assert_eq!(boleto.len(), 47);
            assert_eq!(&boleto[3..4], "9");
            assert!(is_valid(&boleto), "{}", boleto);
            assert!(get_info(&boleto, None).is_some(), "{}", boleto);

            let boleto = generate_with_params(Some(GenerateBoletoParams {
                boleto_type: Some("arrecadacao".to_string()),
            }));
            assert_eq!(boleto.len(), 48);
            let info = get_info(&boleto, None).expect("a valid boleto");
            assert_eq!(info.boleto_type.as_deref(), Some("arrecadacao"));
        }
    }
}
