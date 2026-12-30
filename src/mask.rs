//! The mask rules that the validators and the formatters share.

/// Keeps only the digits `0` to `9` of `value`.
pub(crate) fn only_digits(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Whether `c` is white space, as JavaScript's `\s` sees it.
pub(crate) fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

/// Removes the white space around `value`, as JavaScript's `trim` does.
pub(crate) fn trim(value: &str) -> &str {
    value.trim_matches(is_space)
}

/// Whether `c` is one of the separators of the printed masks: white space, `.`,
/// `-` or `/`.
pub(crate) fn is_separator(c: char) -> bool {
    is_space(c) || matches!(c, '.' | '-' | '/')
}

/// Removes the separators, wherever they are, and keeps everything else.
pub(crate) fn strip_separators(value: &str) -> String {
    value.chars().filter(|c| !is_separator(*c)).collect()
}

/// Keeps only the ASCII letters and digits of `value`, in upper case.
pub(crate) fn only_alphanumerics(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Whether `value` is one character repeated.
pub(crate) fn is_repeated(value: &str) -> bool {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) => characters.all(|c| c == first),
        None => false,
    }
}

/// The digits of a value written with separators between them, never at the ends.
/// White space may surround the value.
pub(crate) fn separated_digits(value: &str) -> Option<String> {
    let value = trim(value);
    let is_edge = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let is_written = is_edge(value.chars().next())
        && is_edge(value.chars().next_back())
        && value.chars().all(|c| c.is_ascii_digit() || is_separator(c));
    is_written.then(|| only_digits(value))
}

/// Reads characters printed in groups of the given sizes, in upper case.
///
/// Any run of separators may stand between two groups, and white space may
/// surround the value. Gives `None` when a separator splits a group, when the
/// length differs, or when a character is not an ASCII letter or digit.
pub(crate) fn groups(value: &str, sizes: &[usize]) -> Option<String> {
    let mut ends = sizes.iter().scan(0, |end, size| {
        *end += size;
        Some(*end)
    });
    let mut end = ends.next()?;
    let mut read = String::new();
    let mut after_separator = false;

    for c in trim(value).chars() {
        if is_separator(c) {
            if read.len() != end {
                return None;
            }
            after_separator = true;
            continue;
        }
        if !c.is_ascii_alphanumeric() {
            return None;
        }
        if read.len() == end {
            end = ends.next()?;
        }
        after_separator = false;
        read.push(c.to_ascii_uppercase());
    }

    let is_complete = read.len() == end && ends.next().is_none() && !after_separator;
    is_complete.then_some(read)
}

/// Like [`groups`], for a value made only of digits.
pub(crate) fn digit_groups(value: &str, sizes: &[usize]) -> Option<String> {
    groups(value, sizes).filter(|read| read.bytes().all(|b| b.is_ascii_digit()))
}

/// Reads a value written as bare digits and completes it with zeros on the left.
pub(crate) fn bare_digits(value: &str, length: usize) -> Option<String> {
    let value = trim(value);
    let is_bare = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    is_bare.then(|| format!("{value:0>length$}"))
}

/// Reads the code of a table, printed in groups of the given sizes. Bare digits
/// may miss the zeros on the left.
pub(crate) fn lookup_code(value: &str, sizes: &[usize]) -> Option<String> {
    bare_digits(value, sizes.iter().sum()).map_or_else(
        || digit_groups(value, sizes),
        |code| digit_groups(&code, sizes),
    )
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

    #[test]
    fn test_groups_accept_separators_only_between_groups() {
        let read = |value| digit_groups(value, &[3, 2]);
        assert_eq!(read("12345"), Some("12345".to_string()));
        assert_eq!(read(" 123 .-/ 45\n"), Some("12345".to_string()));
        assert_eq!(read("12-345"), None);
        assert_eq!(read("-12345"), None);
        assert_eq!(read("12345-"), None);
        assert_eq!(read("123-"), None);
        assert_eq!(read("1234"), None);
        assert_eq!(read("123456"), None);
        assert_eq!(read("123_45"), None);
        assert_eq!(read("123a5"), None);
        assert_eq!(read(""), None);
        assert_eq!(groups("ab1.2c", &[3, 2]), Some("AB12C".to_string()));
    }

    #[test]
    fn test_separators_and_repetition() {
        assert_eq!(strip_separators(" 1.2-3/4\u{a0}_a"), "1234_a");
        assert_eq!(only_alphanumerics("ab-1ç2"), "AB12");
        assert!(is_repeated("111"));
        assert!(!is_repeated("112"));
        assert!(!is_repeated(""));
    }

    #[test]
    fn test_white_space_is_the_one_of_javascript() {
        assert_eq!(trim("\u{feff} 1\u{a0}\t"), "1"); // the byte order mark is a space
        assert_eq!(trim("1\u{85}"), "1\u{85}"); // "next line" is not
    }

    #[test]
    fn test_bare_digits() {
        assert_eq!(bare_digits(" 1 ", 3).as_deref(), Some("001"));
        assert_eq!(bare_digits("1234", 3).as_deref(), Some("1234"));
        assert_eq!(bare_digits("", 3), None);
        assert_eq!(bare_digits("1.0", 3), None);
    }

    #[test]
    fn test_lookup_code() {
        assert_eq!(lookup_code(" 45 ", &[2, 2]), Some("0045".to_string()));
        assert_eq!(lookup_code("12--34", &[2, 2]), Some("1234".to_string()));
        assert_eq!(lookup_code("1-23", &[2, 2]), None);
        assert_eq!(lookup_code("12345", &[2, 2]), None);
        assert_eq!(lookup_code("", &[2, 2]), None);
    }

    #[test]
    fn test_separated_digits() {
        assert_eq!(separated_digits(" 1-2 ./3 "), Some("123".to_string()));
        for value in ["", "-", "1-", "-1", "1a2"] {
            assert_eq!(separated_digits(value), None, "{}", value);
        }
    }
}
