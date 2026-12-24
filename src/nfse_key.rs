//! NFS-e key (chave de acesso of the Sistema Nacional NFS-e) utilities.
//!
//! Covers the 50-character access key of the national NFS-e. The 44-digit key
//! of the NF-e and the other DF-e is in the `nfe_key` module.

use crate::mask;
use crate::{cnpj, cpf, state};

const NFSE_KEY_LENGTH: usize = 50;

/// Zeros that left-pad the CPF of the issuer to the 14 characters of a CNPJ.
const CPF_PADDING: &str = "000";

/// Parsed fields of an NFS-e access key, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct NfseKeyInfo {
    /// 7-digit IBGE code of the municipality that issued the NFS-e.
    pub municipality_code: String,
    pub state_code: String,
    /// `1` for the system of the municipality and `2` for the Sistema Nacional
    /// NFS-e.
    pub generator_environment: u8,
    /// `"cpf"` or `"cnpj"`.
    pub tax_id_type: String,
    pub tax_id: String,
    pub number: u64,
    pub year: u16,
    pub month: u8,
    pub code: String,
    pub check_digit: u8,
}

/// Reads a key into its bare 50 characters, in upper case. Accepts the `NFS`
/// prefix of the XML `Id` and any run of separators between the fields.
fn normalize(value: &str) -> Option<String> {
    let value = mask::trim(value);
    let key = match value.get(..3) {
        Some(prefix) if prefix.eq_ignore_ascii_case("NFS") => &value[3..],
        _ => value,
    };
    if !key.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }

    // Only the tax ID, after the first 9 digits, may have letters.
    mask::groups(key, &[7, 1, 1, 14, 13, 4, 9, 1]).filter(|key| {
        let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        is_number(&key[..9]) && is_number(&key[23..])
    })
}

/// Computes the modulus 11 check digit of the first 49 characters (weights
/// cycling 2 to 9, from the rightmost one). A letter of an alphanumeric CNPJ
/// is worth its ASCII code minus 48.
fn compute_check_digit(base: &str) -> u32 {
    let sum: u32 = base
        .bytes()
        .rev()
        .zip((2..=9).cycle())
        .map(|(b, weight)| u32::from(b - b'0') * weight)
        .sum();
    match sum % 11 {
        0 | 1 => 0,
        remainder => 11 - remainder,
    }
}

/// Reads the CPF or the CNPJ of the issuer out of its 14 characters.
fn read_tax_id(tax_id_type: &str, value: &str) -> Option<(&'static str, String)> {
    match tax_id_type {
        "1" => value
            .strip_prefix(CPF_PADDING)
            .filter(|digits| cpf::is_valid(digits))
            .map(|digits| ("cpf", digits.to_string())),
        "2" => cnpj::get_info(value, Some(2)).map(|_| ("cnpj", value.to_string())),
        _ => None,
    }
}

/// Removes the formatting of an NFS-e access key: keeps only digits and the
/// letters of an alphanumeric CNPJ, in upper case, up to 50 characters. The
/// letters before the first digit, such as the `NFS` prefix of the XML `Id`,
/// are removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfse_key::parse;
///
/// assert_eq!(
///     parse("NFS3550308 2 2 58716523000119 0000000000012 2601 135792468 3"),
///     "35503082258716523000119000000000001226011357924683"
/// );
/// ```
pub fn parse(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .skip_while(|c| c.is_ascii_alphabetic())
        .take(NFSE_KEY_LENGTH)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Checks whether an NFS-e access key is valid: its fields, the CPF or the CNPJ
/// of the issuer and the check digit. It does not tell whether the NFS-e
/// exists.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfse_key::is_valid;
///
/// assert!(is_valid("35503082258716523000119000000000001226011357924683"));
/// assert!(!is_valid("35503082258716523000119000000000001226011357924684"));
/// ```
pub fn is_valid(value: &str) -> bool {
    get_info(value).is_some()
}

/// Reads the fields of an NFS-e access key.
///
/// # Returns
///
/// The fields, or `None` when the key is not valid. The key has only the last
/// 2 digits of the year, read as a year from 2000 to 2099.
///
/// # Examples
///
/// ```
/// use brazilian_utils::nfse_key::get_info;
///
/// let info = get_info("35503082258716523000119000000000001226011357924683").unwrap();
/// assert_eq!(info.municipality_code, "3550308");
/// assert_eq!(info.state_code, "SP");
/// assert_eq!(info.tax_id_type, "cnpj");
/// assert_eq!(info.tax_id, "58716523000119");
/// assert_eq!(info.number, 12);
/// assert_eq!((info.year, info.month), (2026, 1));
///
/// assert_eq!(get_info("not-a-key"), None);
/// ```
pub fn get_info(value: &str) -> Option<NfseKeyInfo> {
    let key = normalize(value)?;
    let (base, check_digit) = key.split_at(NFSE_KEY_LENGTH - 1);
    if compute_check_digit(base).to_string() != check_digit {
        return None;
    }

    let state_code = state::get_by_ibge_code(key[0..2].parse().ok()?)?.code;
    let generator_environment: u8 = key[7..8].parse().ok()?;
    let (tax_id_type, tax_id) = read_tax_id(&key[8..9], &key[9..23])?;
    let number: u64 = key[23..36].parse().ok()?;
    let year: u16 = key[36..38].parse().ok()?;
    let month: u8 = key[38..40].parse().ok()?;
    if !matches!(generator_environment, 1 | 2) || number == 0 || !(1..=12).contains(&month) {
        return None;
    }

    Some(NfseKeyInfo {
        municipality_code: key[0..7].to_string(),
        state_code,
        generator_environment,
        tax_id_type: tax_id_type.to_string(),
        tax_id,
        number,
        year: 2000 + year,
        month,
        code: key[40..49].to_string(),
        check_digit: check_digit.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_letters() {
        let key = format!("{}{}{}", "1".repeat(9), "A".repeat(14), "2".repeat(27));
        assert_eq!(normalize(&key).as_deref(), Some(key.as_str()));
        assert_eq!(normalize(&format!("nfs{key}")), Some(key.clone()));
        assert_eq!(normalize(&format!("NFS {key}")), None);
        assert_eq!(normalize(&format!("A{}", &key[1..])), None);
        assert_eq!(normalize(&format!("{}A", &key[..49])), None);
    }

    #[test]
    fn test_is_valid_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            ("35503082258716523000119000000000001226011357924683", true),
            (
                "NFS35503082258716523000119000000000001226011357924683",
                true,
            ),
            ("43149021100040364478829000000000105725120484407255", true),
            (
                "nfs43149021100040364478829000000000105725120484407255",
                true,
            ),
            (
                " 35503082258716523000119000000000001226011357924683\n",
                true,
            ),
            ("35503082212ABC34501DE35000000000001226091357924682", true),
            ("35503082212abc34501de35000000000001226091357924682", true),
            ("35503081212ABC34501DE35000000000001226091357924685", true),
            ("", false),
            ("35503082258716523000119000000000001226011357924684", false),
            ("3550308225871652300011900000000000122601135792468", false),
            ("355030822587165230001190000000000012260113579246833", false),
            (
                "3550308 2 2 58716523000119 0000000000012 2601 135792468 3",
                true,
            ),
            (
                "3550308.2.2.58716523000119.0000000000012.2601.135792468-3",
                true,
            ),
            ("35170458716523000119550010000000121000123458", false),
            ("31062001251235800000112230000000173023019580208160", false),
            ("35503082258716523000119000000000001226131357924684", false),
            ("35503082258716523000110000000000001226011357924686", false),
            ("35503082212ABC34501DE35000000000001226091357924680", false),
            ("35503082112ABC34501DE35000000000001226091357924684", false),
            ("35503082212ABC34501DE3500000000000A226091357924686", false),
            ("355030A2258716523000119000000000001226011357924680", false),
            ("35503082258716523000119000000000000026011357924683", false),
            ("355030 82258716523000119000000000001226011357924683", false),
            ("35503082258716523000119000000000001226011357924 683", false),
            (
                "3550308--2//2 . 58716523000119 0000000000012 2601 135792468 3",
                true,
            ),
            (
                "NFS 35503082258716523000119000000000001226011357924683",
                false,
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(is_valid(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_get_info_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "43149021100040364478829000000000105725120484407255",
                Some(NfseKeyInfo {
                    municipality_code: "4314902".to_string(),
                    state_code: "RS".to_string(),
                    generator_environment: 1,
                    tax_id_type: "cpf".to_string(),
                    tax_id: "40364478829".to_string(),
                    number: 1057,
                    year: 2025,
                    month: 12,
                    code: "048440725".to_string(),
                    check_digit: 5,
                }),
            ),
            (
                "35503082258716523000119000000000001226011357924683",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2026,
                    month: 1,
                    code: "135792468".to_string(),
                    check_digit: 3,
                }),
            ),
            (
                "35503082212ABC34501DE35000000000001226091357924682",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "12ABC34501DE35".to_string(),
                    number: 12,
                    year: 2026,
                    month: 9,
                    code: "135792468".to_string(),
                    check_digit: 2,
                }),
            ),
            (
                "nfs35503082212abc34501de35000000000001226091357924682",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "12ABC34501DE35".to_string(),
                    number: 12,
                    year: 2026,
                    month: 9,
                    code: "135792468".to_string(),
                    check_digit: 2,
                }),
            ),
            (
                "NFS35503082258716523000119000000000001226011357924683",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2026,
                    month: 1,
                    code: "135792468".to_string(),
                    check_digit: 3,
                }),
            ),
            (
                "  NFS35503082258716523000119000000000001226011357924683\n",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2026,
                    month: 1,
                    code: "135792468".to_string(),
                    check_digit: 3,
                }),
            ),
            (
                "35503082258716523000119999999999999926011357924686",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 9999999999999,
                    year: 2026,
                    month: 1,
                    code: "135792468".to_string(),
                    check_digit: 6,
                }),
            ),
            (
                "35503082258716523000119000000000001200011357924681",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2000,
                    month: 1,
                    code: "135792468".to_string(),
                    check_digit: 1,
                }),
            ),
            (
                "35503082258716523000119000000000001226010000000004",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2026,
                    month: 1,
                    code: "000000000".to_string(),
                    check_digit: 4,
                }),
            ),
            (
                "35503082258716523000119000000000001226011234567831",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2026,
                    month: 1,
                    code: "123456783".to_string(),
                    check_digit: 1,
                }),
            ),
            ("", None),
            ("not-a-key", None),
            (
                "NFSe35503082258716523000119000000000001226011357924683",
                None,
            ),
            (
                "3550308 2 2 58716523000119 0000000000012 2601 135792468 3",
                Some(NfseKeyInfo {
                    municipality_code: "3550308".to_string(),
                    state_code: "SP".to_string(),
                    generator_environment: 2,
                    tax_id_type: "cnpj".to_string(),
                    tax_id: "58716523000119".to_string(),
                    number: 12,
                    year: 2026,
                    month: 1,
                    code: "135792468".to_string(),
                    check_digit: 3,
                }),
            ),
            ("35503082258716523000119000000000001226011357924684", None),
            ("99503082258716523000119000000000001226011357924680", None),
            ("35503083258716523000119000000000001226011357924680", None),
            ("35503082358716523000119000000000001226011357924681", None),
            ("35503082158716523000119000000000001226011357924685", None),
            ("35503082110040364478829000000000001226011357924689", None),
            ("43149021100040364478820000000000105725120484407258", None),
            ("35503082258716523000119000000000000026011357924683", None),
            ("35503082258716523000119000000000001226001357924686", None),
            ("35503082212ABC34501DE36000000000001226091357924689", None),
            ("355030 82258716523000119000000000001226011357924683", None),
            (
                "NFS 35503082258716523000119000000000001226011357924683",
                None,
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(get_info(value), expected, "{value:?}");
        }
    }

    #[test]
    fn test_parse_contract_cases() {
        let cases: Vec<(&str, _)> = vec![
            (
                "35503082258716523000119000000000001226011357924683",
                "35503082258716523000119000000000001226011357924683",
            ),
            (
                "NFS35503082258716523000119000000000001226011357924683",
                "35503082258716523000119000000000001226011357924683",
            ),
            (
                "  nfs35503082258716523000119000000000001226011357924683",
                "35503082258716523000119000000000001226011357924683",
            ),
            (
                "nfs3550308 2 2 12.abc.345/01de-35 0000000000012 2609 135792468 2",
                "35503082212ABC34501DE35000000000001226091357924682",
            ),
            (
                "chave 35503082258716523000119000000000001226011357924683",
                "35503082258716523000119000000000001226011357924683",
            ),
            ("NF", ""),
            (
                "3550308 2 2 58716523000119 0000000000012 2601 135792468 3",
                "35503082258716523000119000000000001226011357924683",
            ),
            (
                "3550308.2.2.58716523000119/0000000000012-2601-135792468-3",
                "35503082258716523000119000000000001226011357924683",
            ),
            (
                "35503082258716523000119000000000001226011357924683999",
                "35503082258716523000119000000000001226011357924683",
            ),
            ("3550308 2 2", "355030822"),
            ("355030822", "355030822"),
            ("NFS", ""),
            ("", ""),
        ];
        for (value, expected) in cases {
            assert_eq!(parse(value), expected, "{value:?}");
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
}
