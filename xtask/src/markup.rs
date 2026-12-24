//! Reads text out of the HTML and the XML the sources publish.

use regex::{Captures, Regex};
use std::sync::OnceLock;

/// Compiles a pattern of this crate.
pub fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// Collapses every run of whitespace into one space.
pub fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Decodes the entities of XML, `&nbsp;` and the numeric references. Anything else is left as is.
pub fn decode_entities(text: &str) -> String {
    static ENTITY: OnceLock<Regex> = OnceLock::new();

    ENTITY
        .get_or_init(|| regex(r"&(amp|lt|gt|quot|apos|nbsp|#\d+|#[xX][\da-fA-F]+);"))
        .replace_all(text, |entity: &Captures| {
            let character = match &entity[1] {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                reference => match reference[1..].strip_prefix(['x', 'X']) {
                    Some(code) => u32::from_str_radix(code, 16).ok(),
                    None => reference[1..].parse().ok(),
                }
                .and_then(char::from_u32),
            };

            character.map_or_else(|| entity[0].to_string(), String::from)
        })
        .into_owned()
}

fn remove_until_stable(text: &str, pattern: &Regex) -> String {
    let mut current = text.to_string();

    loop {
        let next = pattern.replace_all(&current, "").into_owned();

        if next == current {
            return current;
        }

        current = next;
    }
}

/// The text a fragment of HTML renders as.
pub fn to_text(html: &str) -> String {
    static COMMENT: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();

    let comment = COMMENT.get_or_init(|| regex(r"(?s)<!--.*?-->"));
    let tag = TAG.get_or_init(|| regex(r"<[^>]+>"));
    let without_comments = remove_until_stable(html, comment);
    let without_tags = remove_until_stable(&without_comments, tag);

    collapse(&decode_entities(&without_tags))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_entities() {
        assert_eq!(decode_entities("a&amp;b &#231;&#xE3;o"), "a&b ção");
        assert_eq!(
            decode_entities("&amp;lt; &other; &#x110000;"),
            "&lt; &other; &#x110000;"
        );
    }

    #[test]
    fn test_to_text() {
        assert_eq!(
            to_text("<p>a<!-- <b>x</b> -->\n <b class=\"c\">b&nbsp;</b> c</p>"),
            "a b c"
        );
    }
}
