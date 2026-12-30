/// Registro profissional (professional council registration) structural
/// utilities.
///
/// Checks the *structure* of a professional council registration number —
/// digit count, UF and category only, never a check digit (none of these
/// councils publish one). The separators are optional.
use crate::mask;
use regex::{Captures, Regex};

const VALID_UFS: &[&str] = &[
    "AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT", "MS", "MG", "PA", "PB", "PR",
    "PE", "PI", "RJ", "RN", "RS", "RO", "RR", "SC", "SP", "SE", "TO",
];

/// Parameters for [`is_valid`].
#[derive(Debug, Clone, Default)]
pub struct IsValidRegistroProfissionalParams {
    /// The registration number to validate.
    pub value: String,
    /// The council: `"OAB"`, `"CRM"`, `"CRO"`, `"CRP"` or `"CRC"`,
    /// in upper case.
    pub council: String,
    /// The expected state (UF), when known. Ignored for CRP and when empty.
    pub state: Option<String>,
}

/// The CRO categories, each with the endings that it accepts.
const CRO_CATEGORIES: &[(&str, &[&str])] = &[
    ("", &["IS", "R"]),
    ("TPD", &["IS", "R"]),
    ("TSB", &["IS"]),
    ("ASB", &["IS"]),
    ("APD", &["IS"]),
    ("CLM", &[]),
    ("CLF", &[]),
    ("LPM", &[]),
    ("LPF", &[]),
    ("PV", &[]),
    ("T", &[]),
];

/// Matches the whole `value` against `pattern`.
fn captures<'v>(pattern: &str, value: &'v str) -> Option<Captures<'v>> {
    Regex::new(pattern)
        .expect("Invalid registro profissional regex")
        .captures(value)
}

fn matches_state(uf: &str, expected: Option<&str>) -> bool {
    VALID_UFS.contains(&uf) && expected.map_or(true, |state| state == uf)
}

/// OAB and CRM: 4 to 6 digits plus the UF (`123456/SP`, `123.456-SP`).
fn validate_oab_or_crm(value: &str, state: Option<&str>) -> Option<bool> {
    let caps = captures(r"^[0-9]{4,6}([A-Z]{2})$", value)?;
    Some(matches_state(&caps[1], state))
}

/// CRO: 3 to 6 digits plus the UF (`12345/SP`), or the printed form with the
/// category (`CRO-SP-TPD 1234-IS`).
fn validate_cro(value: &str, state: Option<&str>) -> Option<bool> {
    if let Some(caps) = captures(r"^[0-9]{3,6}([A-Z]{2})$", value) {
        return Some(matches_state(&caps[1], state));
    }

    let caps = captures(r"^CRO([A-Z]{2})([A-Z]{1,3})?[0-9]{3,6}(IS|R)?$", value)?;
    let category = caps.get(2).map_or("", |category| category.as_str());
    let (_, endings) = CRO_CATEGORIES.iter().find(|(name, _)| *name == category)?;
    let is_ending_known = match caps.get(3) {
        Some(ending) => endings.contains(&ending.as_str()),
        None => true,
    };
    Some(is_ending_known && matches_state(&caps[1], state))
}

/// CRP: a 2-digit regional code (`01` to `24`) plus 4 to 6 digits
/// (`06/12345`); the expected state is ignored.
fn validate_crp(value: &str) -> Option<bool> {
    let caps = captures(r"^([0-9]{2})[0-9]{4,6}$", value)?;
    let region: u32 = caps[1].parse().ok()?;
    Some((1..=24).contains(&region))
}

/// CRC: UF, 6 digits, registration type (`O` or `P`) and a digit
/// (`SP-123456/O-3`), optionally a transfer suffix (`T-MG` or `S-MG`); the
/// expected state matches the originating UF.
fn validate_crc(value: &str, state: Option<&str>) -> Option<bool> {
    let caps = captures(r"^([A-Z]{2})[0-9]{6}[OP][0-9](?:[TS]([A-Z]{2}))?$", value)?;
    let is_transfer_known = match caps.get(2) {
        Some(uf) => VALID_UFS.contains(&uf.as_str()),
        None => true,
    };
    Some(is_transfer_known && matches_state(&caps[1], state))
}

/// Checks the structure of a professional council registration number.
///
/// # Examples
///
/// ```
/// use brazilian_utils::registro_profissional::{is_valid, IsValidRegistroProfissionalParams};
///
/// assert!(is_valid(&IsValidRegistroProfissionalParams {
///     value: "123456/SP".to_string(),
///     council: "OAB".to_string(),
///     state: None,
/// }));
/// assert!(is_valid(&IsValidRegistroProfissionalParams {
///     value: "SP-123456/O-3".to_string(),
///     council: "CRC".to_string(),
///     state: None,
/// }));
/// ```
pub fn is_valid(params: &IsValidRegistroProfissionalParams) -> bool {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || mask::is_separator(c);
    if !params.value.chars().all(is_allowed) {
        return false;
    }

    let value = mask::only_alphanumerics(&params.value);
    let state = params
        .state
        .as_ref()
        .filter(|state| !state.is_empty())
        .map(|state| mask::trim(state).to_uppercase());
    let state = state.as_deref();

    let result = match params.council.as_str() {
        "OAB" | "CRM" => validate_oab_or_crm(&value, state),
        "CRO" => validate_cro(&value, state),
        "CRP" => validate_crp(&value),
        "CRC" => validate_crc(&value, state),
        _ => None,
    };
    result.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(
        value: &str,
        council: &str,
        state: Option<&str>,
    ) -> IsValidRegistroProfissionalParams {
        IsValidRegistroProfissionalParams {
            value: value.to_string(),
            council: council.to_string(),
            state: state.map(|s| s.to_string()),
        }
    }

    #[test]
    fn test_oab_crm() {
        assert!(is_valid(&params("123456/SP", "OAB", None)));
        assert!(is_valid(&params("12345-RJ", "CRM", Some("RJ"))));
        assert!(!is_valid(&params("12345-RJ", "CRM", Some("SP"))));
        assert!(!is_valid(&params("123/SP", "OAB", None))); // too short
        assert!(!is_valid(&params("123456/XX", "OAB", None))); // not a UF
    }

    #[test]
    fn test_cro() {
        assert!(is_valid(&params("123/SP", "CRO", None)));
        assert!(is_valid(&params("123456-MG", "CRO", None)));
    }

    #[test]
    fn test_crp() {
        assert!(is_valid(&params("06/12345", "CRP", None)));
        assert!(is_valid(&params("01-1234", "CRP", None)));
        assert!(!is_valid(&params("25/12345", "CRP", None))); // out of range
        assert!(!is_valid(&params("06/123", "CRP", None))); // too short
    }

    #[test]
    fn test_crc() {
        assert!(is_valid(&params("SP-123456/O-3", "CRC", None)));
        assert!(is_valid(&params("SP-123456/O-3", "CRC", Some("SP"))));
        assert!(!is_valid(&params("SP-123456/O-3", "CRC", Some("MG"))));
        assert!(is_valid(&params("SP-123456/O-3-T-MG", "CRC", None)));
    }

    #[test]
    fn test_unknown_council() {
        assert!(!is_valid(&params("123456/SP", "CREA", None)));
    }

    #[test]
    fn test_cro_categories() {
        assert!(is_valid(&params("CRO-SP-TPD 1234-IS", "CRO", Some("SP"))));
        assert!(is_valid(&params("CRO-SP 12345-R", "CRO", None)));
        assert!(!is_valid(&params("CRO-SP-CLM 1234-IS", "CRO", None)));
        assert!(!is_valid(&params("CRO-SP-XYZ 1234", "CRO", None)));
        assert!(!is_valid(&params("CRO-XX 1234", "CRO", None)));
    }

    #[test]
    fn test_separators_and_state() {
        assert!(is_valid(&params(" 123.456 / sp ", "OAB", Some(" sp "))));
        assert!(is_valid(&params("2412345", "CRP", None)));
        assert!(is_valid(&params("SP-123456/O-3 T-MG", "CRC", None)));
        assert!(!is_valid(&params("SP-123456/O-3 T-XX", "CRC", None)));
        assert!(!is_valid(&params("123456_SP", "OAB", None)));
        assert!(!is_valid(&params("123456/SP", "oab", None)));
        assert!(is_valid(&params("123456/SP", "OAB", Some(""))));
        assert!(!is_valid(&params("123456/SP", "OAB", Some("  "))));
    }
}
