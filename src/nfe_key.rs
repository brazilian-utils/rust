use crate::mask;

/// NF-e key (DF-e access key / chave de acesso) utilities.
///
/// Covers the 44-digit access key shared by the NF-e, NFC-e, CT-e, MDF-e,
/// CT-e OS, GTV-e, BP-e, NF3e and NFCom (the CF-e-SAT, model 59, is out of
/// scope).
const XML_ID_PREFIXES: &[&str] = &["NFe", "CTe", "MDFe", "BPe", "NF3e", "NFCom"];

/// The emission types (`tpEmis`) that each document model accepts. A model that
/// has no access key accepts none.
fn emission_types(model: &str) -> &'static str {
    match model {
        "55" | "65" => "12345679",
        "57" => "134578",
        "58" => "123",
        "62" | "63" | "66" => "12",
        "64" => "1278",
        "67" => "1578",
        _ => "",
    }
}

fn strip_prefix(value: &str) -> &str {
    let trimmed = value.trim_matches(mask::is_space);
    XML_ID_PREFIXES
        .iter()
        .find_map(|prefix| {
            let start = trimmed.get(..prefix.len())?;
            start
                .eq_ignore_ascii_case(prefix)
                .then(|| &trimmed[prefix.len()..])
        })
        .unwrap_or(trimmed)
}

/// Maps the 2-digit `cUF` field to its state abbreviation.
fn state_code_for_cuf(cuf: &str) -> Option<&'static str> {
    Some(match cuf {
        "11" => "RO",
        "12" => "AC",
        "13" => "AM",
        "14" => "RR",
        "15" => "PA",
        "16" => "AP",
        "17" => "TO",
        "21" => "MA",
        "22" => "PI",
        "23" => "CE",
        "24" => "RN",
        "25" => "PB",
        "26" => "PE",
        "27" => "AL",
        "28" => "SE",
        "29" => "BA",
        "31" => "MG",
        "32" => "ES",
        "33" => "RJ",
        "35" => "SP",
        "41" => "PR",
        "42" => "SC",
        "43" => "RS",
        "50" => "MS",
        "51" => "MT",
        "52" => "GO",
        "53" => "DF",
        _ => return None,
    })
}

/// Removes the formatting of a DF-e access key, capped to 44 characters. Keeps
/// the digits and, in the first 12 positions of the CNPJ, the letters, in upper
/// case. The XML `Id` prefixes are stripped first.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfe_key::parse;
///
/// assert_eq!(
///     parse("NFe35170458716523000119550010000000121000123458"),
///     "35170458716523000119550010000000121000123458"
/// );
/// ```
pub fn parse(value: &str) -> String {
    let mut key = String::new();
    for c in strip_prefix(value).chars() {
        let is_tax_id = (6..18).contains(&key.len()) && c.is_ascii_alphabetic();
        if key.len() < 44 && (c.is_ascii_digit() || is_tax_id) {
            key.push(c.to_ascii_uppercase());
        }
    }
    key
}

/// Formats a DF-e access key into groups of 4 digits separated by spaces,
/// as the DANFE and the other auxiliary documents print it. Does not
/// validate (use [`is_valid`]).
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfe_key::format;
///
/// assert_eq!(
///     format("35170458716523000119550010000000121000123458"),
///     "3517 0458 7165 2300 0119 5500 1000 0000 1210 0012 3458"
/// );
/// assert_eq!(format("12345"), "1234 5");
/// ```
pub fn format(value: &str) -> String {
    format_with_options(value, None)
}

/// Options of [`format_with_options`].
#[derive(Debug, Clone, Default)]
pub struct FormatNfeKeyOptions {
    /// Completes the value with zeros on the left. Default: `false`.
    pub pad: Option<bool>,
}

/// Formats a DF-e access key like [`format()`], with options.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfe_key::{format_with_options, FormatNfeKeyOptions};
///
/// let options = FormatNfeKeyOptions { pad: Some(true) };
/// assert_eq!(
///     format_with_options("123458", Some(options)),
///     "0000 0000 0000 0000 0000 0000 0000 0000 0000 0012 3458"
/// );
/// assert_eq!(format_with_options("", None), "");
/// ```
pub fn format_with_options(value: &str, options: Option<FormatNfeKeyOptions>) -> String {
    let pad = options.and_then(|o| o.pad).unwrap_or(false);
    let pattern = ["0000"; 11].join(" ");
    mask::apply(&parse(value), &pattern, pad)
}

/// Computes the modulus-11 check digit over the first 43 digits of a DF-e
/// access key (weights cycling 2 to 9, from the rightmost digit).
fn check_digit(base43: &str) -> u32 {
    let mut weight = 2u32;
    let mut sum = 0u32;
    for c in base43.chars().rev() {
        sum += (c as u32 - '0' as u32) * weight;
        weight = if weight == 9 { 2 } else { weight + 1 };
    }
    let rem = sum % 11;
    if rem < 2 {
        0
    } else {
        11 - rem
    }
}

/// Validates a 44-digit DF-e access key.
///
/// The `cUF` must be a state, the model one of the DF-e models this module
/// covers, the month and the emission type (`tpEmis`) ones that the model accepts
/// and the document number (`nNF`) not all zeros. The first 12 characters of the
/// CNPJ may be letters. The check digit is a modulus 11 over the first 43
/// characters.
///
/// White space, `.`, `-` and `/` are accepted between the printed groups of 4,
/// and the XML `Id` prefix may be in any case.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfe_key::is_valid;
///
/// assert!(is_valid("35170458716523000119550010000000121000123458"));
/// assert!(is_valid("NFe35170458716523000119550010000000121000123458"));
/// assert!(!is_valid("35170458716523000119550010000000001000123457"));
/// ```
pub fn is_valid(value: &str) -> bool {
    let key = match mask::groups(strip_prefix(value), &[4; 11]) {
        Some(key) => key,
        None => return false,
    };

    // Only the first 12 characters of the CNPJ may be letters.
    let is_numeric = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if !is_numeric(&key[..6]) || !is_numeric(&key[18..]) {
        return false;
    }

    if state_code_for_cuf(&key[..2]).is_none() || !matches!(key[4..6].parse(), Ok(1..=12)) {
        return false;
    }

    let model = &key[20..22];
    if !emission_types(model).contains(&key[34..35]) {
        return false;
    }

    let nnf = &key[25..34];
    if nnf == "000000000" {
        return false;
    }

    // Rule B03-10: only applies to NF-e (55) and NFC-e (65). The `cNF` field
    // must not be one digit repeated, 8 digits in sequence or equal to `nNF`.
    if model == "55" || model == "65" {
        let cnf = &key[35..43];
        let is_sequence = "1234567890123456789".contains(cnf);
        if mask::is_repeated(cnf) || is_sequence || nnf == format!("0{}", cnf) {
            return false;
        }
    }

    key[43..].parse() == Ok(check_digit(&key[..43]))
}

/// Parsed fields of a DF-e access key, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct NfeKeyInfo {
    pub state_code: String,
    pub year: i32,
    pub month: u32,
    pub tax_id: String,
    pub model: String,
    pub series: u32,
    pub number: u64,
    pub emission_type: u32,
    /// Authorization site (`nSiteAutoriz`), only in the NFCom (62) and the NF3e
    /// (66).
    pub authorization_site: Option<u32>,
    pub code: String,
    pub check_digit: u32,
}

/// Parses a DF-e access key into its fields; returns `None` when the key is
/// not valid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfe_key::get_info;
///
/// let info = get_info("35170458716523000119550010000000121000123458").unwrap();
/// assert_eq!(info.state_code, "SP");
/// assert_eq!(info.year, 2017);
/// assert_eq!(info.month, 4);
/// ```
pub fn get_info(value: &str) -> Option<NfeKeyInfo> {
    if !is_valid(value) {
        return None;
    }

    let digits = parse(value);
    let cuf = &digits[0..2];
    let state_code = state_code_for_cuf(cuf)?.to_string();
    let year = 2000 + digits[2..4].parse::<i32>().ok()?;
    let month = digits[4..6].parse().ok()?;
    let tax_id = digits[6..20].to_string();
    let model = digits[20..22].to_string();
    let series = digits[22..25].parse().ok()?;
    let number = digits[25..34].parse().ok()?;
    let emission_type = digits[34..35].parse().ok()?;
    // The models 62 and 66 spend the first digit of the code on the site.
    let has_site = matches!(model.as_str(), "62" | "66");
    let authorization_site = if has_site {
        digits[35..36].parse().ok()
    } else {
        None
    };
    let code = digits[if has_site { 36 } else { 35 }..43].to_string();
    let check_digit = digits[43..44].parse().ok()?;

    Some(NfeKeyInfo {
        state_code,
        year,
        month,
        tax_id,
        model,
        series,
        number,
        emission_type,
        authorization_site,
        code,
        check_digit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_KEY: &str = "35170458716523000119550010000000121000123458";

    #[test]
    fn test_format() {
        assert_eq!(
            format(VALID_KEY),
            "3517 0458 7165 2300 0119 5500 1000 0000 1210 0012 3458"
        );
        assert_eq!(
            format("NFe35170458716523000119550010000000121000123458"),
            "3517 0458 7165 2300 0119 5500 1000 0000 1210 0012 3458"
        );
        assert_eq!(format("12345"), "1234 5");
        assert_eq!(format(""), "");
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid(VALID_KEY));
        assert!(is_valid(
            "3517 0458 7165 2300 0119 5500 1000 0000 1210 0012 3458"
        ));
        assert!(is_valid(&format!("NFe{}", VALID_KEY)));
        assert!(!is_valid("35170458716523000119550010000000001000123457"));
        assert!(!is_valid("3517045871652300011955001000000012100012345"));
        assert!(!is_valid(""));
    }

    /// Builds a 44-digit key from `VALID_KEY` with the model (digits 20..22)
    /// and/or the `cNF` field (digits 35..43) overridden, recomputing the
    /// check digit so the result is structurally valid.
    fn key_with(model: Option<&str>, cnf: Option<&str>) -> String {
        let mut digits: Vec<char> = VALID_KEY.chars().collect();
        if let Some(model) = model {
            for (i, c) in model.chars().enumerate() {
                digits[20 + i] = c;
            }
        }
        if let Some(cnf) = cnf {
            for (i, c) in cnf.chars().enumerate() {
                digits[35 + i] = c;
            }
        }
        let base43: String = digits[0..43].iter().collect();
        let dv = check_digit(&base43);
        format!("{}{}", base43, dv)
    }

    #[test]
    fn test_b03_10_rejects_sequential_cnf_for_model_55() {
        // Ascending sequential cNF.
        assert!(!is_valid(&key_with(None, Some("01234567"))));
        assert!(!is_valid(&key_with(None, Some("12345678"))));

        assert!(!is_valid(&key_with(None, Some("90123456"))));

        // The number of the document.
        assert!(!is_valid(&key_with(None, Some("00000012"))));

        // The rule does not mention the descending order.
        assert!(is_valid(&key_with(None, Some("87654321"))));
    }

    #[test]
    fn test_b03_10_only_applies_to_models_55_and_65() {
        // Regression test: a structurally-valid model-57 (CT-e) key with an
        // all-repeated cNF must validate true, since B03-10 does not apply
        // outside models 55/65.
        assert!(is_valid(&key_with(Some("57"), Some("00000000"))));

        // Same all-repeated cNF, but model 55: must still be rejected.
        assert!(!is_valid(&key_with(Some("55"), Some("00000000"))));

        // And model 65 (NFC-e): must also be rejected.
        assert!(!is_valid(&key_with(Some("65"), Some("00000000"))));
    }

    #[test]
    fn test_get_info() {
        let info = get_info(VALID_KEY).unwrap();
        assert_eq!(info.state_code, "SP");
        assert_eq!(info.year, 2017);
        assert_eq!(info.month, 4);
        assert_eq!(info.tax_id, "58716523000119");
        assert_eq!(info.model, "55");
        assert_eq!(info.series, 1);
        assert_eq!(info.number, 12);
        assert_eq!(info.emission_type, 1);
        assert_eq!(info.code, "00012345");
        assert_eq!(info.check_digit, 8);

        assert_eq!(
            get_info("35170458716523000119550010000000121000123459"),
            None
        );
        assert_eq!(get_info(""), None);
    }

    #[test]
    fn test_parse() {
        assert_eq!(
            parse("3517 0458 7165 2300 0119 5500 1000 0000 1210 0012 3458"),
            VALID_KEY
        );
        assert_eq!(parse(&format!("NFe{}", VALID_KEY)), VALID_KEY);
        assert_eq!(parse("3517 0458"), "35170458");
        assert_eq!(parse(""), "");
    }

    #[test]
    fn test_format_with_options() {
        let pad = |pad| Some(FormatNfeKeyOptions { pad: Some(pad) });
        assert_eq!(
            format_with_options("123458", pad(true)),
            "0000 0000 0000 0000 0000 0000 0000 0000 0000 0012 3458"
        );
        assert_eq!(format_with_options("123458", pad(false)), format("123458"));
        assert_eq!(format_with_options("123458", None), format("123458"));
        assert_eq!(format_with_options("", pad(true)), "");
        assert_eq!(format_with_options("abc", pad(true)), "");
    }

    /// Puts `characters` at `position` of `VALID_KEY` and fixes the check digit.
    fn key_at(position: usize, characters: &str) -> String {
        let mut base = VALID_KEY[..43].to_string();
        base.replace_range(position..position + characters.len(), characters);
        format!("{}{}", base, check_digit(&base))
    }

    #[test]
    fn test_is_valid_checks_month_and_emission_type() {
        assert!(is_valid(&key_at(4, "12")));
        assert!(!is_valid(&key_at(4, "00")));
        assert!(!is_valid(&key_at(4, "13")));
        assert!(is_valid(&key_at(34, "9")));
        assert!(!is_valid(&key_at(34, "8")));
        assert!(!is_valid(&key_at(34, "0")));
        assert!(!is_valid(&key_at(20, "59")));
    }

    #[test]
    fn test_alphanumeric_cnpj() {
        let key = key_at(6, "12ABC34501DE35");
        assert!(is_valid(&key));
        assert!(is_valid(&key.to_lowercase()));
        assert_eq!(get_info(&key).unwrap().tax_id, "12ABC34501DE35");
        assert_eq!(parse(&format!("nfe{}", key.to_lowercase())), key);
        assert_eq!(parse("3517a04"), "351704");
        assert!(!is_valid(&key_at(18, "A9")));
    }

    #[test]
    fn test_is_valid_checks_the_groups() {
        assert!(is_valid(&format!(" nfe {} ", format(VALID_KEY))));
        assert!(!is_valid(&format!("{}-", VALID_KEY)));
        assert!(!is_valid(&format!("35-{}", &VALID_KEY[2..])));
        assert!(!is_valid(&format!("{}a", VALID_KEY)));
    }

    #[test]
    fn test_authorization_site() {
        let info = get_info(&key_at(20, "62")).unwrap();
        assert_eq!(info.authorization_site, Some(0));
        assert_eq!(info.code, "0012345");
        assert_eq!(get_info(VALID_KEY).unwrap().authorization_site, None);
    }
}
