/// Pix key (chave Pix) utilities: identifies and validates a Pix key
/// against the DICT (Diretório de Identificadores de Contas Transacionais)
/// key formats — CPF, CNPJ, email, mobile phone or a random EVP key.
use crate::{cnpj, cpf, mask, phone};
use regex::Regex;
use std::sync::OnceLock;

/// Identified Pix key, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct PixKeyInfo {
    /// One of `"cpf"`, `"cnpj"`, `"email"`, `"phone"` or `"evp"`.
    pub key_type: String,
    /// The canonical value: digits for a CPF/CNPJ, a lowercase email, an
    /// E.164 phone, or a lowercase UUID for an EVP key.
    pub value: String,
}

fn is_uuid_like(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, b) in bytes.iter().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if *b != b'-' {
                    return false;
                }
            }
            _ => {
                if !(*b as char).is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    true
}

/// Identifies a Pix key and normalizes it to the canonical form the DICT
/// expects inside a BR Code; returns `None` when the value is not a valid
/// Pix key.
///
/// An 11-digit value valid as both CPF and mobile phone is a CPF, unless
/// written as a phone (`+55` prefix or DDD in parentheses). The CNPJ may be
/// alphanumeric. Landlines are not Pix keys. An email follows the syntax of the
/// DICT, with at most 77 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pix_key::get_info;
///
/// let info = get_info("123.456.789-09").unwrap();
/// assert_eq!(info.key_type, "cpf");
/// assert_eq!(info.value, "12345678909");
///
/// let info = get_info("+5561912345678").unwrap();
/// assert_eq!(info.key_type, "phone");
/// assert_eq!(info.value, "+5561912345678");
/// ```
pub fn get_info(value: &str) -> Option<PixKeyInfo> {
    let trimmed = value.trim_matches(mask::is_space);
    let (key_type, value) = if is_uuid_like(trimmed) {
        ("evp", trimmed.to_lowercase())
    } else if trimmed.contains('@') {
        let email = trimmed.to_lowercase();
        if email.len() > 77 || !email_regex().is_match(&email) {
            return None;
        }
        ("email", email)
    } else if cnpj::is_valid(trimmed, Some(2)) {
        ("cnpj", cnpj::parse_with_version(trimmed, Some(2)))
    } else if cpf::is_valid(trimmed) {
        ("cpf", cpf::parse(trimmed))
    } else if is_phone_like(trimmed) && phone::is_valid_mobile(trimmed, None) {
        ("phone", format!("+55{}", phone::parse(trimmed)))
    } else {
        return None;
    };

    Some(PixKeyInfo {
        key_type: key_type.to_string(),
        value,
    })
}

/// The email syntax of the DICT, wider than the one of [`crate::email`]: it takes
/// any ASCII symbol in the local part and a domain without a dot.
fn email_regex() -> &'static Regex {
    static EMAIL_REGEX: OnceLock<Regex> = OnceLock::new();
    EMAIL_REGEX.get_or_init(|| {
        Regex::new(concat!(
            r"^[a-z0-9.!#$'*+/=?^_`{|}~-]+@[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?",
            r"(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)*$",
        ))
        .expect("Invalid Pix email regex")
    })
}

fn is_phone_like(value: &str) -> bool {
    value
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '(' | ')' | '+' | '.' | '-'))
}

/// Options for [`is_valid`].
#[derive(Debug, Clone, Default)]
pub struct IsValidPixKeyOptions {
    /// Restricts the accepted key types (`"cpf"`, `"cnpj"`, `"email"`,
    /// `"phone"`, `"evp"`). An empty list rejects everything; omitted,
    /// every type is accepted.
    pub types: Option<Vec<String>>,
}

/// Checks whether a value is a valid Pix key: a CPF, a CNPJ, an email, a
/// Brazilian mobile phone or a random EVP key, per the DICT key formats.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pix_key::is_valid;
///
/// assert!(is_valid("123.456.789-09", None));
/// assert!(!is_valid("fulano@", None));
/// assert!(!is_valid("1130000000", None)); // landline, not a Pix key
/// ```
pub fn is_valid(value: &str, options: Option<IsValidPixKeyOptions>) -> bool {
    let info = match get_info(value) {
        Some(info) => info,
        None => return false,
    };

    match options.and_then(|o| o.types) {
        Some(types) => types.iter().any(|t| t == &info.key_type),
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_info() {
        assert_eq!(
            get_info("123.456.789-09"),
            Some(PixKeyInfo {
                key_type: "cpf".to_string(),
                value: "12345678909".to_string()
            })
        );
        assert_eq!(
            get_info("00.038.166/0001-05"),
            Some(PixKeyInfo {
                key_type: "cnpj".to_string(),
                value: "00038166000105".to_string()
            })
        );
        assert_eq!(
            get_info("fulano_da_silva.recebedor@example.com"),
            Some(PixKeyInfo {
                key_type: "email".to_string(),
                value: "fulano_da_silva.recebedor@example.com".to_string()
            })
        );
        assert_eq!(
            get_info("+5561912345678"),
            Some(PixKeyInfo {
                key_type: "phone".to_string(),
                value: "+5561912345678".to_string()
            })
        );
        assert_eq!(
            get_info("71c7d9be-4b85-4e43-9f1c-1f3b8b4e9a2d"),
            Some(PixKeyInfo {
                key_type: "evp".to_string(),
                value: "71c7d9be-4b85-4e43-9f1c-1f3b8b4e9a2d".to_string()
            })
        );
        assert_eq!(get_info("11257245286"), None);
        assert_eq!(get_info(""), None);
    }

    #[test]
    fn test_is_valid() {
        assert!(is_valid("123.456.789-09", None));
        assert!(is_valid("00.038.166/0001-05", None));
        assert!(is_valid("fulano_da_silva.recebedor@example.com", None));
        assert!(is_valid("+5561912345678", None));
        assert!(is_valid("71c7d9be-4b85-4e43-9f1c-1f3b8b4e9a2d", None));
        assert!(!is_valid("11257245286", None));
        assert!(is_valid("fulano@example", None)); // the DICT takes it
        assert!(!is_valid("1130000000", None));
        assert!(!is_valid("", None));
    }

    #[test]
    fn test_is_valid_with_type_restriction() {
        let opts = IsValidPixKeyOptions {
            types: Some(vec!["cpf".to_string()]),
        };
        assert!(is_valid("123.456.789-09", Some(opts.clone())));
        assert!(!is_valid("+5561912345678", Some(opts)));

        let none_allowed = IsValidPixKeyOptions {
            types: Some(vec![]),
        };
        assert!(!is_valid("123.456.789-09", Some(none_allowed)));
    }

    #[test]
    fn test_get_info_order_and_forms() {
        let get = |value: &str| get_info(value).map(|info| (info.key_type, info.value));
        let key = |key_type: &str, value: &str| Some((key_type.to_string(), value.to_string()));
        assert_eq!(get(" A!b@C "), key("email", "a!b@c"));
        assert_eq!(get("a b@c.com"), None);
        assert_eq!(get("12.ABC.345/01de-35"), key("cnpj", "12ABC34501DE35"));
        assert_eq!(get("(11) 98888-7777"), key("phone", "+5511988887777"));
        assert_eq!(get("11/98888/7777"), None);
        assert_eq!(get("tel 11988887777"), None);
        assert_eq!(get("1130000000"), None);
    }
}
