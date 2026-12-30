/// Pix payload (BR Code) utilities: the string behind a Pix QR Code and
/// behind "Pix copia e cola", per the Banco Central do Brasil / EMV QRCPS
/// merchant-presented QR code manual.
use crate::{mask, pix_key};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

const PIX_GUI: &str = "br.gov.bcb.pix";

/// The txid of a payload that has none.
const ABSENT_TXID: &str = "***";

/// Reads a TLV (tag-length-value) string into its fields, by id. The lengths
/// count UTF-16 units, as in JavaScript.
///
/// Returns `None` on any structural inconsistency: an id or a length that is not
/// a number, an empty or repeated field, or a length that runs past the end.
fn parse_tlv(value: &str) -> Option<HashMap<u32, String>> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let mut rest = units.as_slice();
    let mut fields = HashMap::new();

    while !rest.is_empty() {
        let id = read_two_digits(rest)?;
        let length = read_two_digits(rest.get(2..)?)? as usize;
        let content = rest.get(4..4 + length)?;
        if length == 0 || fields.contains_key(&id) {
            return None;
        }
        fields.insert(id, String::from_utf16_lossy(content));
        rest = &rest[4 + length..];
    }

    Some(fields)
}

fn read_two_digits(units: &[u16]) -> Option<u32> {
    let digit = |index: usize| char::from_u32(u32::from(*units.get(index)?))?.to_digit(10);
    Some(digit(0)? * 10 + digit(1)?)
}

/// Builds a single TLV field `id + 2-digit length + value`.
fn build_tlv(id: &str, value: &str) -> String {
    format!("{}{:02}{}", id, value.encode_utf16().count(), value)
}

/// CRC-16/CCITT-FALSE (initial value `0xFFFF`, polynomial `0x1021`), as the
/// BR Code manual requires for object `63`.
fn crc16_ccitt(data: &str) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for b in data.bytes() {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// The Merchant Account Information template of the Pix.
struct MerchantAccount {
    key: Option<String>,
    description: Option<String>,
    withdrawal_facilitator: Option<String>,
    url: Option<String>,
}

fn find_merchant_account(fields: &HashMap<u32, String>) -> Option<MerchantAccount> {
    let mut account = (26..=51)
        .filter_map(|id| parse_tlv(fields.get(&id)?))
        .find(|account| {
            account
                .get(&0)
                .is_some_and(|gui| gui.to_lowercase() == PIX_GUI)
        })?;
    Some(MerchantAccount {
        key: account.remove(&1),
        description: account.remove(&2),
        withdrawal_facilitator: account.remove(&3),
        url: account.remove(&25),
    })
}

fn is_valid_merchant_account(account: &MerchantAccount) -> bool {
    match (&account.key, &account.url) {
        (None, Some(url)) => account.withdrawal_facilitator.is_none() && is_valid_url(url),
        (Some(key), None) => {
            let is_canonical = pix_key::get_info(key).is_some_and(|info| info.value == *key);
            is_canonical
                && account
                    .withdrawal_facilitator
                    .as_deref()
                    .map_or(true, |ispb| ispb.len() == 8 && is_numeric(ispb))
        }
        _ => false,
    }
}

/// Checks the host and path of a PSP, without scheme.
fn is_valid_url(url: &str) -> bool {
    static URL_REGEX: OnceLock<Regex> = OnceLock::new();
    URL_REGEX
        .get_or_init(|| {
            Regex::new(concat!(
                r"(?i-u)^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+",
                r"(?:/(?:%[0-9a-f]{2}|[a-z0-9._~!$&'()*+,;=:@-])*)*$",
            ))
            .expect("Invalid Pix URL regex")
        })
        .is_match(url)
}

fn is_numeric(value: &str) -> bool {
    value.bytes().all(|b| b.is_ascii_digit())
}

/// Checks an amount: digits, with up to 2 decimal places after a dot.
fn is_valid_amount(amount: &str, account: &MerchantAccount) -> bool {
    let (integer, fraction) = amount.split_once('.').unwrap_or((amount, ""));
    let is_well_formed = !integer.is_empty()
        && is_numeric(integer)
        && fraction.len() <= 2
        && is_numeric(fraction)
        && amount.len() <= 13;
    // The payer types the amount of a withdrawal, and the PSP sets the one of a
    // dynamic code, so it may be zero in both.
    let may_be_zero = account.url.is_some() || account.withdrawal_facilitator.is_some();
    is_well_formed && (may_be_zero || amount.bytes().any(|b| matches!(b, b'1'..=b'9')))
}

fn is_valid_txid(txid: &str) -> bool {
    (1..=25).contains(&txid.len()) && txid.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn read_txid(fields: &HashMap<u32, String>) -> Option<String> {
    parse_tlv(fields.get(&62)?)?.remove(&5)
}

/// Validates a Pix BR Code payload.
///
/// Checks the TLV structure, the CRC-16 and the mandatory objects (format
/// indicator, category code, currency, country, merchant name of up to 25
/// characters, city of up to 15 and txid); one Merchant Account Information
/// template (IDs 26 to 51) must carry the `br.gov.bcb.pix` GUI with a valid key
/// in its canonical form (static) or the URL of a PSP (dynamic), never both.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pix_payload::is_valid;
///
/// let payload = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-4266554400005204000053039865802BR5913Fulano de Tal6008BRASILIA62070503***63041D3D";
/// assert!(is_valid(payload));
/// assert!(!is_valid(""));
/// ```
pub fn is_valid(value: &str) -> bool {
    read(value).is_some()
}

/// The fields of a valid payload.
fn read(value: &str) -> Option<(HashMap<u32, String>, MerchantAccount)> {
    let payload = value.trim_matches(mask::is_space);
    let body = payload.get(..payload.len().checked_sub(8)?)?;
    let crc = payload.get(body.len()..)?.strip_prefix("6304")?;
    let expected_crc = format!("{:04X}", crc16_ccitt(&payload[..body.len() + 4]));
    if !crc.eq_ignore_ascii_case(&expected_crc) || !body.starts_with("000201") {
        return None;
    }

    let mut fields = parse_tlv(body)?;
    if fields.insert(63, crc.to_string()).is_some() {
        return None;
    }
    let field = |id: u32| fields.get(&id).map(String::as_str);
    let has_up_to = |id: u32, length: usize| {
        field(id).is_some_and(|value| value.encode_utf16().count() <= length)
    };

    let are_fields_valid = matches!(field(1), None | Some("11" | "12"))
        && field(52).is_some_and(|category| category.len() == 4 && is_numeric(category))
        && field(53) == Some("986")
        && field(58) == Some("BR")
        && has_up_to(59, 25)
        && has_up_to(60, 15);
    let account = find_merchant_account(&fields)?;
    let txid = read_txid(&fields)?;

    let is_valid = are_fields_valid
        && is_valid_merchant_account(&account)
        && field(54).map_or(true, |amount| is_valid_amount(amount, &account))
        && (account.url.is_some() || txid == ABSENT_TXID || is_valid_txid(&txid));
    is_valid.then_some((fields, account))
}

/// Parsed fields of a Pix BR Code payload, as returned by [`get_info`].
#[derive(Debug, Clone, PartialEq)]
pub struct PixPayloadInfo {
    pub key: Option<String>,
    pub url: Option<String>,
    /// Free text of the receiver (object `02` of the template).
    pub description: Option<String>,
    /// ISPB of the withdrawal facilitator (object `03` of the template), in a
    /// Pix Saque or Pix Troco.
    pub withdrawal_facilitator: Option<String>,
    pub merchant_name: String,
    pub merchant_city: String,
    /// `"static"` or `"dynamic"`.
    pub point_of_initiation: String,
    pub amount: Option<f64>,
    pub txid: Option<String>,
}

/// Parses a Pix BR Code payload into its fields; returns `None` for
/// anything [`is_valid`] rejects, never a partial result.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pix_payload::get_info;
///
/// let payload = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-4266554400005204000053039865802BR5913Fulano de Tal6008BRASILIA62070503***63041D3D";
/// let info = get_info(payload).unwrap();
/// assert_eq!(info.key.as_deref(), Some("123e4567-e12b-12d1-a456-426655440000"));
/// assert_eq!(info.merchant_name, "Fulano de Tal");
/// assert_eq!(info.point_of_initiation, "static");
/// ```
pub fn get_info(value: &str) -> Option<PixPayloadInfo> {
    let (fields, account) = read(value)?;
    let is_dynamic = account.url.is_some() || fields.get(&1).is_some_and(|poi| poi == "12");
    // In a payload with a URL, the PSP answers both.
    let (amount, txid) = if account.url.is_some() {
        (None, None)
    } else {
        (
            fields.get(&54).and_then(|amount| amount.parse().ok()),
            read_txid(&fields).filter(|txid| txid != ABSENT_TXID),
        )
    };

    Some(PixPayloadInfo {
        key: account.key,
        url: account.url,
        description: account.description,
        withdrawal_facilitator: account.withdrawal_facilitator,
        merchant_name: fields.get(&59)?.clone(),
        merchant_city: fields.get(&60)?.clone(),
        point_of_initiation: if is_dynamic { "dynamic" } else { "static" }.to_string(),
        amount,
        txid,
    })
}

/// Writes a text in ASCII: drops the accents and the characters with no ASCII
/// form, joins the spaces and cuts at `max_length`.
fn to_ascii_field(value: &str, max_length: usize) -> String {
    let ascii: String = value
        .nfd()
        .map(|c| if mask::is_space(c) { ' ' } else { c })
        .filter(|c| (' '..='~').contains(c))
        .collect();
    let joined = ascii.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = joined.len().min(max_length);
    joined[..end].trim_end().to_string()
}

/// Writes an amount with 2 decimal places. An amount with more is rejected, and
/// so are zero, negative ones and the ones over 13 characters.
fn format_amount(amount: f64) -> Option<String> {
    let formatted = format!("{:.2}", amount);
    let number: f64 = formatted.parse().ok()?;
    let is_exact = format!("{:.10}", amount).parse() == Ok(number);
    (amount.is_finite() && number > 0.0 && is_exact && formatted.len() <= 13).then_some(formatted)
}

/// Parameters for [`generate`]. Exactly one of `key` or `url` must be set.
#[derive(Debug, Clone, Default)]
pub struct GeneratePixPayloadParams {
    pub key: Option<String>,
    pub url: Option<String>,
    pub merchant_name: String,
    pub merchant_city: String,
    pub amount: Option<f64>,
    pub txid: Option<String>,
    /// Free text shown to the payer. Loses its accents and is cut at what fits in
    /// the template, 72 characters at most.
    pub description: Option<String>,
}

/// Generates a Pix BR Code payload; exactly one of a key (static) or a PSP
/// URL (dynamic) must be given, otherwise returns `None`.
///
/// A key is normalized as [`crate::pix_key::get_info`] does. A URL makes
/// the payload dynamic (Point of Initiation `12`) and cannot carry an
/// amount or txid; it is host and path without scheme, at most 77
/// characters. The description is cut at what fits in the template. The amount has two decimal places; a value with more, or
/// that rounds to `0.00`, is rejected. The txid is 1 to 25 alphanumerics
/// (default `***`). Merchant name and city lose their accents and are
/// truncated to 25 and 15 characters.
///
/// # Examples
///
/// ```
/// use brazilian_utils::pix_payload::{generate, GeneratePixPayloadParams};
/// use brazilian_utils::pix_payload::is_valid;
///
/// let payload = generate(GeneratePixPayloadParams {
///     key: Some("123e4567-e12b-12d1-a456-426655440000".to_string()),
///     merchant_name: "Fulano de Tal".to_string(),
///     merchant_city: "Brasilia".to_string(),
///     ..Default::default()
/// }).unwrap();
/// assert!(is_valid(&payload));
/// ```
pub fn generate(params: GeneratePixPayloadParams) -> Option<String> {
    let (identifier, is_dynamic) = match (&params.key, &params.url) {
        (Some(key), None) => (build_tlv("01", &pix_key::get_info(key)?.value), false),
        (None, Some(url)) if url.len() <= 77 && is_valid_url(url) => (build_tlv("25", url), true),
        _ => return None,
    };
    if is_dynamic && (params.amount.is_some() || params.txid.is_some()) {
        return None;
    }

    let merchant_name = to_ascii_field(&params.merchant_name, 25);
    let merchant_city = to_ascii_field(&params.merchant_city, 15);
    if merchant_name.is_empty() || merchant_city.is_empty() {
        return None;
    }

    let amount = match params.amount {
        Some(amount) => build_tlv("54", &format_amount(amount)?),
        None => String::new(),
    };
    let txid = match params.txid {
        Some(txid) if !is_valid_txid(&txid) => return None,
        Some(txid) => txid,
        None => ABSENT_TXID.to_string(),
    };

    let mut account = build_tlv("00", PIX_GUI) + &identifier;
    // The template has up to 99 characters, 4 of them the id and length of the
    // description.
    let room = 95_usize.saturating_sub(account.len()).min(72);
    let description = to_ascii_field(params.description.as_deref().unwrap_or(""), room);
    if !description.is_empty() {
        account += &build_tlv("02", &description);
    }

    let mut payload = [
        build_tlv("00", "01"),
        if is_dynamic {
            build_tlv("01", "12")
        } else {
            String::new()
        },
        build_tlv("26", &account),
        build_tlv("52", "0000"),
        build_tlv("53", "986"),
        amount,
        build_tlv("58", "BR"),
        build_tlv("59", &merchant_name),
        build_tlv("60", &merchant_city),
        build_tlv("62", &build_tlv("05", &txid)),
        "6304".to_string(),
    ]
    .concat();
    let crc = crc16_ccitt(&payload);
    payload.push_str(&format!("{:04X}", crc));

    Some(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATIC_PAYLOAD: &str = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-4266554400005204000053039865802BR5913Fulano de Tal6008BRASILIA62070503***63041D3D";

    /// The payload of `body`, which goes up to the additional data.
    fn with_crc(body: &str) -> String {
        let payload = format!("{}6304", body);
        format!("{}{:04X}", payload, crc16_ccitt(&payload))
    }
    #[test]
    fn test_is_valid() {
        assert!(is_valid(STATIC_PAYLOAD));
        let wrong_crc = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-4266554400005204000053039865802BR5913Fulano de Tal6008BRASILIA62070503***63041D3E";
        assert!(!is_valid(wrong_crc));
        assert!(!is_valid(""));
    }

    #[test]
    fn test_get_info() {
        let info = get_info(STATIC_PAYLOAD).unwrap();
        assert_eq!(
            info.key.as_deref(),
            Some("123e4567-e12b-12d1-a456-426655440000")
        );
        assert_eq!(info.merchant_name, "Fulano de Tal");
        assert_eq!(info.merchant_city, "BRASILIA");
        assert_eq!(info.point_of_initiation, "static");
        assert_eq!(info.amount, None);
        assert_eq!(info.txid, None);

        assert_eq!(get_info(""), None);
    }

    #[test]
    fn test_generate_roundtrip() {
        let payload = generate(GeneratePixPayloadParams {
            key: Some("123e4567-e12b-12d1-a456-426655440000".to_string()),
            merchant_name: "Fulano de Tal".to_string(),
            merchant_city: "Brasilia".to_string(),
            ..Default::default()
        })
        .unwrap();
        assert!(is_valid(&payload));
        let info = get_info(&payload).unwrap();
        assert_eq!(
            info.key.as_deref(),
            Some("123e4567-e12b-12d1-a456-426655440000")
        );

        // Neither key nor url given
        assert_eq!(
            generate(GeneratePixPayloadParams {
                merchant_name: "Fulano".to_string(),
                merchant_city: "Brasilia".to_string(),
                ..Default::default()
            }),
            None
        );
    }

    #[test]
    fn test_malformed_ending_does_not_panic() {
        for value in ["6304", "é123", "ééé", "0006304", "00020163041D3é"] {
            assert!(!is_valid(value), "{}", value);
            assert_eq!(get_info(value), None);
        }
    }

    #[test]
    fn test_is_valid_checks_each_field() {
        let body = STATIC_PAYLOAD.split("6304").next().unwrap();
        assert!(is_valid(&with_crc(body)));
        for (from, to) in [
            ("52040000", "5203000"),
            ("5303986", "5303840"),
            ("5802BR", "5802US"),
            ("5802BR", "5802BR5802BR"),
            ("5802BR", "58005802BR"),
            ("6008BRASILIA", "6019Presidente Prudente"),
            ("5913Fulano de Tal", "5926Fulano de Tal da Silva Sau"),
            ("0503***", "0514Um-Id-Qualquer"),
            ("62070503***", ""),
            ("0014br.gov.bcb.pix", "0014br.gov.bcb.pax"),
            ("123e4567", "123E4567"),
            ("5802BR", "540410.x5802BR"),
            ("5802BR", "54040.005802BR"),
            ("5802BR", "540510.0005802BR"),
        ] {
            assert!(body.contains(from));
            let changed = with_crc(&body.replacen(from, to, 1));
            assert!(!is_valid(&changed), "{}", changed);
        }
        assert!(is_valid(&format!(" {} ", STATIC_PAYLOAD)));
        assert!(is_valid(&STATIC_PAYLOAD.replace("1D3D", "1d3d")));
    }

    #[test]
    fn test_get_info_optional_fields() {
        let payload = with_crc(
            "00020126520014br.gov.bcb.pix0111123456789090203Oi!03081234567852040000\
             53039865406100.505802BR5904Loja6008Curitiba62080504abc1",
        );
        let info = get_info(&payload).unwrap();
        assert_eq!(info.key.as_deref(), Some("12345678909"));
        assert_eq!(info.description.as_deref(), Some("Oi!"));
        assert_eq!(info.withdrawal_facilitator.as_deref(), Some("12345678"));
        assert_eq!(info.amount, Some(100.5));
        assert_eq!(info.txid.as_deref(), Some("abc1"));
    }

    fn params(key: Option<&str>, url: Option<&str>) -> GeneratePixPayloadParams {
        GeneratePixPayloadParams {
            key: key.map(String::from),
            url: url.map(String::from),
            merchant_name: "  João\t  Ação   ".to_string(),
            merchant_city: "São José dos Campos".to_string(),
            ..Default::default()
        }
    }

    const KEY: Option<&str> = Some("123e4567-e12b-12d1-a456-426655440000");

    #[test]
    fn test_generate_cuts_the_description() {
        let payload = generate(GeneratePixPayloadParams {
            amount: Some(10.5),
            txid: Some("abc1".to_string()),
            description: Some("é".repeat(100)),
            ..params(KEY, None)
        });
        assert_eq!(
            payload.as_deref(),
            Some(
                "00020126990014br.gov.bcb.pix0136123e4567-e12b-12d1-a456-426655440000\
                 0237eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee520400005303986540510.505802BR\
                 5909Joao Acao6015Sao Jose dos Ca62080504abc163040893"
            )
        );
        assert!(is_valid(&payload.unwrap()));
    }

    #[test]
    fn test_generate_dynamic() {
        let url = Some("pix.example.com/qr/v2/abc");
        let payload = generate(params(None, url)).unwrap();
        let info = get_info(&payload).unwrap();
        assert_eq!(info.url.as_deref(), url);
        assert_eq!(info.point_of_initiation, "dynamic");
        assert!(payload.contains("62070503***"));

        for url in ["https://pix.example.com", "example", "pix.example.com/a b"] {
            assert_eq!(generate(params(None, Some(url))), None, "{}", url);
        }
        let amount = Some(1.0);
        assert_eq!(
            generate(GeneratePixPayloadParams {
                amount,
                ..params(None, url)
            }),
            None
        );
    }

    #[test]
    fn test_generate_checks_amount_and_txid() {
        for amount in [0.0, -1.0, 0.004, 1.005, f64::NAN, f64::INFINITY, 1e11] {
            let amount = Some(amount);
            assert_eq!(
                generate(GeneratePixPayloadParams {
                    amount,
                    ..params(KEY, None)
                }),
                None
            );
        }
        for amount in [0.01, 0.29, 1234.56, 9_999_999_999.99] {
            let payload = generate(GeneratePixPayloadParams {
                amount: Some(amount),
                ..params(KEY, None)
            });
            assert_eq!(get_info(&payload.unwrap()).unwrap().amount, Some(amount));
        }
        for txid in ["", "***", "a-b", &"a".repeat(26)] {
            let txid = Some(txid.to_string());
            assert_eq!(
                generate(GeneratePixPayloadParams {
                    txid,
                    ..params(KEY, None)
                }),
                None
            );
        }
    }
}
