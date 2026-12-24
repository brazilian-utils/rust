/// Email validation utilities.
use regex::Regex;
use std::sync::OnceLock;

/// Get the compiled email validation regex pattern.
///
/// This function returns a reference to a statically compiled regex pattern
/// that is initialized only once and reused for all subsequent calls.
fn email_regex() -> &'static Regex {
    static EMAIL_REGEX: OnceLock<Regex> = OnceLock::new();
    EMAIL_REGEX.get_or_init(|| {
        // The regex crate has no lookahead, so `is_valid` checks the dots.
        Regex::new(concat!(
            r"(?i-u)^[a-z0-9_'+\-.]*[a-z0-9_+-]@",
            r"(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+",
            r"(?:[a-z]{2,63}|xn--[a-z0-9-]{0,58}[a-z0-9])$",
        ))
        .expect("Invalid email regex")
    })
}

/// Check if a string corresponds to a valid email address.
///
/// This is a practical subset of RFC 5322: an unquoted local part of letters,
/// digits and `_ ' + - .`, with up to 64 characters and no dot at the ends or
/// repeated, and a domain of valid labels with a top-level domain. The whole
/// address has up to 254 characters.
///
/// # Arguments
///
/// * `email` - The input string to be checked.
///
/// # Returns
///
/// Returns `true` if the email is a valid email address, `false` otherwise.
///
/// # Examples
///
/// ```
/// use brazilian_utils::email::is_valid;
///
/// assert_eq!(is_valid("brutils@brutils.com"), true);
/// assert_eq!(is_valid("user.name+tag@example.co.uk"), true);
/// assert_eq!(is_valid("invalid-email@brutils"), false);
/// assert_eq!(is_valid(".invalid@example.com"), false);
/// assert_eq!(is_valid("invalid@.example.com"), false);
/// assert_eq!(is_valid(""), false);
/// ```
pub fn is_valid(email: &str) -> bool {
    if email.len() > 254 || email.find('@').is_some_and(|at| at > 64) {
        return false;
    }

    !email.starts_with('.') && !email.contains("..") && email_regex().is_match(email)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_correct_emails() {
        assert!(is_valid("brutils@brutils.com"));
        assert!(is_valid("user@example.com"));
        assert!(is_valid("user.name@example.com"));
        assert!(is_valid("user+tag@example.com"));
        assert!(is_valid("user_name@example.com"));
        assert!(is_valid("user-name@example.com"));
        assert!(is_valid("user123@example.com"));
        assert!(is_valid("123user@example.com"));
        assert!(is_valid("user@sub.example.com"));
        assert!(is_valid("user@example.co.uk"));
        assert!(is_valid("user.name+tag@example.co.uk"));
    }

    #[test]
    fn test_is_valid_incorrect_emails() {
        // Empty string
        assert!(!is_valid(""));

        // Missing @
        assert!(!is_valid("userexample.com"));

        // Missing domain
        assert!(!is_valid("user@"));

        // Missing local part
        assert!(!is_valid("@example.com"));

        // Missing TLD
        assert!(!is_valid("user@example"));
        assert!(!is_valid("invalid-email@brutils"));

        // TLD too short (less than 2 characters)
        assert!(!is_valid("user@example.c"));

        // Starts with dot
        assert!(!is_valid(".user@example.com"));

        // Domain starts with dot
        assert!(!is_valid("user@.example.com"));

        // Multiple @
        assert!(!is_valid("user@@example.com"));
        assert!(!is_valid("user@exam@ple.com"));

        // Invalid characters
        assert!(!is_valid("user name@example.com")); // space
        assert!(!is_valid("user@exam ple.com")); // space in domain

        // Ends with dot
        assert!(!is_valid("user.@example.com"));

        // Domain ends with dot before TLD
        assert!(!is_valid("user@example.com."));
    }

    #[test]
    fn test_is_valid_edge_cases() {
        // Very long but valid
        assert!(is_valid("verylongemailaddressname@verylongdomainname.com"));

        // Multiple subdomains
        assert!(is_valid("user@mail.sub.example.com"));

        // Numbers in TLD (not allowed in this regex, TLD must be letters)
        assert!(!is_valid("user@example.123"));

        // Hyphen in domain
        assert!(is_valid("user@my-domain.com"));

        // Consecutive dots (technically invalid but let's test)
        assert!(!is_valid("user..name@example.com"));
    }

    #[test]
    fn test_is_valid_special_characters() {
        // Allowed special characters in local part
        assert!(!is_valid("user%test@example.com"));
        assert!(is_valid("user+mailbox@example.com"));

        // Disallowed special characters
        assert!(!is_valid("user#test@example.com"));
        assert!(!is_valid("user@test@example.com"));
        assert!(!is_valid("user!test@example.com"));
    }

    #[test]
    fn test_is_valid_domain_and_lengths() {
        assert!(is_valid("o'brien+tag@sub.example.com.br"));
        assert!(is_valid("joao@exemplo.xn--p1ai"));
        assert!(is_valid(&format!("{}@example.com", "a".repeat(64))));
        assert!(!is_valid(&format!("{}@example.com", "a".repeat(65))));
        assert!(!is_valid(&format!("a@{}com", "abcdefgh.".repeat(29))));
        for email in [
            "a%b@example.com",
            "a@-example.com",
            "a@example-.com",
            "a@b.c0m",
            "a@\u{212a}.com",
        ] {
            assert!(!is_valid(email), "{}", email);
        }
    }
}
