//! The mask rule that the formatters with options share.

/// Keeps only the digits `0` to `9` of `value`.
pub(crate) fn only_digits(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Whether `c` is white space, as JavaScript's `\s` sees it.
fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// Removes the white space around `value`, as JavaScript's `trim` does.
pub(crate) fn trim(value: &str) -> &str {
    value.trim_matches(is_space)
}

/// Writes `value` into `pattern`, as far as the characters go.
///
/// In the pattern, `0` takes the next character of the value, `*` takes it and
/// writes `*` in its place, and anything else is a separator. With `pad`, zeros
/// on the left complete the value; an empty value stays empty.
pub(crate) fn apply(value: &str, pattern: &str, pad: bool) -> String {
    if value.is_empty() {
        return String::new();
    }

    let slots = pattern.chars().filter(|c| matches!(c, '0' | '*')).count();
    let missing = if pad {
        slots.saturating_sub(value.chars().count())
    } else {
        0
    };
    let mut characters = std::iter::repeat('0')
        .take(missing)
        .chain(value.chars())
        .peekable();

    let mut masked = String::new();
    for slot in pattern.chars() {
        if characters.peek().is_none() {
            break;
        }
        match slot {
            '0' => masked.extend(characters.next()),
            '*' => {
                characters.next();
                masked.push('*');
            }
            separator => masked.push(separator),
        }
    }
    masked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_only_digits() {
        assert_eq!(only_digits("123.456-7a٣"), "1234567");
        assert_eq!(only_digits(""), "");
    }

    #[test]
    fn test_apply_goes_as_far_as_the_value() {
        assert_eq!(apply("123456", "00-00-00", false), "12-34-56");
        assert_eq!(apply("12", "00-00-00", false), "12");
        assert_eq!(apply("123", "00-00-00", false), "12-3");
        assert_eq!(apply("12345678", "00-00-00", false), "12-34-56");
        assert_eq!(apply("123456", "", false), "");
    }

    #[test]
    fn test_apply_pads_on_the_left() {
        assert_eq!(apply("1234", "00-00-00", true), "00-12-34");
        assert_eq!(apply("123", "***.000.000-**", true), "***.000.001-**");
        assert_eq!(apply("", "00-00-00", true), "");
    }

    #[test]
    fn test_apply_hides_the_marked_positions() {
        assert_eq!(
            apply("12345678901", "***.000.000-**", false),
            "***.456.789-**"
        );
        assert_eq!(apply("123", "***.000.000-**", false), "***");
    }
}
