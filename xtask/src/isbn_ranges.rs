//! `isbnRanges.json`: the element lengths of an ISBN-13, from the International ISBN Agency.

use crate::dataset::Dataset;
use crate::markup::{decode_entities, regex};
use crate::source::Source;
use crate::Result;
use serde_json::{json, Map, Value};

const FILE: &str = "export_rangemessage.xml";
const URL: &str = "https://www.isbn-international.org/export_rangemessage.xml";
const LAST_RANGE_END: u32 = 9_999_999;

struct Entry {
    prefix: String,
    agency: String,
    rules: String,
}

fn read_all(xml: &str, tag: &str) -> Vec<String> {
    regex(&format!("(?s)<{tag}>(.*?)</{tag}>"))
        .captures_iter(xml)
        .map(|element| element[1].to_string())
        .collect()
}

fn read_text(xml: &str, tag: &str) -> Result<String> {
    let element = read_all(xml, tag)
        .into_iter()
        .next()
        .ok_or_else(|| format!("{FILE} has no <{tag}> where one is expected"))?;

    Ok(decode_entities(element.trim()))
}

/// Writes a rule as the end of its range, without the 9s it ends in, followed by its length.
fn write_rule(end: u32, length: u32) -> String {
    format!("{}{length}", format!("{end:07}").trim_end_matches('9'))
}

/// Reads the rules of an entry. A span the file leaves out is written with a length of 0.
fn read_rules(prefix: &str, xml: &str) -> Result<String> {
    let range = regex(r"^(\d{7})-(\d{7})$");
    let mut rules = Vec::new();
    let mut next = 0;

    for rule in read_all(xml, "Rule") {
        let text = read_text(&rule, "Range")?;
        let captures = range
            .captures(&text)
            .ok_or_else(|| format!("{FILE} has an unexpected range in {prefix}: {text}"))?;
        let (start, end): (u32, u32) = (captures[1].parse()?, captures[2].parse()?);
        let length: u32 = read_text(&rule, "Length")?.parse()?;

        if start < next || end < start || length > 7 {
            return Err(format!("{FILE} has an unexpected rule in {prefix}: {text}").into());
        }

        if start > next {
            rules.push(write_rule(start - 1, 0));
        }

        rules.push(write_rule(end, length));
        next = end + 1;
    }

    if next <= LAST_RANGE_END {
        rules.push(write_rule(LAST_RANGE_END, 0));
    }

    Ok(rules.join(","))
}

fn read_entries(xml: &str, tag: &str) -> Result<Vec<Entry>> {
    read_all(xml, tag)
        .iter()
        .map(|entry| {
            let prefix = read_text(entry, "Prefix")?;

            Ok(Entry {
                agency: read_text(entry, "Agency")?,
                rules: read_rules(&prefix, entry)?,
                prefix,
            })
        })
        .collect()
}

fn parse(xml: &str) -> Result<(Value, Value)> {
    let prefixes = read_entries(xml, r"EAN\.UCC")?;
    let mut groups = Vec::new();

    for entry in read_entries(xml, "Group")? {
        let (prefix, group) = entry
            .prefix
            .split_once('-')
            .ok_or_else(|| format!("{FILE} has an unexpected group: {}", entry.prefix))?;

        groups.push(json!({
            "prefix": prefix,
            "group": group,
            "agency": entry.agency,
            "rules": entry.rules,
        }));
    }

    if prefixes.is_empty() {
        return Err(format!("{FILE} has no prefix").into());
    }

    let prefixes = prefixes
        .iter()
        .map(|entry| json!({ "prefix": entry.prefix, "rules": entry.rules }))
        .collect();

    Ok((prefixes, groups.into()))
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let (prefixes, groups) = parse(&String::from_utf8(source.read(FILE, URL)?)?)?;

    Ok(vec![Dataset {
        file: "isbnRanges.json",
        // Without the date of the message, which may change when the ranges do not.
        source: vec![format!("{URL} (International ISBN Agency, RangeMessage)")],
        note: "Element lengths of an ISBN-13. Each rule is a range over the next 7 digits, \
               written as its last value without the 9s it ends in, followed by the length of \
               the element as one digit (0: not assigned).",
        count: groups.as_array().map_or(0, Vec::len),
        minimum: 280,
        body: Map::from_iter([
            ("prefixes".to_string(), prefixes),
            ("data".to_string(), groups),
        ]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed;

    fn message(prefixes: &str, groups: &str) -> String {
        format!(
            "<?xml version=\"1.0\"?>\n<ISBNRangeMessage>\n<EAN.UCCPrefixes>{prefixes}\
             </EAN.UCCPrefixes>\n<RegistrationGroups>{groups}</RegistrationGroups>\n\
             </ISBNRangeMessage>"
        )
    }

    fn entry(tag: &str, prefix: &str, agency: &str, rules: &[(&str, &str)]) -> String {
        let rules: String = rules
            .iter()
            .map(|(range, length)| {
                format!("<Rule>\n<Range>{range}</Range>\n<Length>{length}</Length>\n</Rule>\n")
            })
            .collect();

        format!(
            "<{tag}>\n<Prefix>{prefix}</Prefix>\n<Agency>{agency}</Agency>\n\
             <Rules>\n{rules}</Rules>\n</{tag}>\n"
        )
    }

    #[test]
    fn test_parse() {
        let rules = [
            ("0000000-1999999", "2"),
            ("2000000-2279999", "3"),
            ("3000000-8999999", "0"),
        ];
        let xml = message(
            &entry(
                "EAN.UCC",
                "978",
                "International",
                &[("0000000-9999999", "1")],
            ),
            &entry("Group", "978-65", "Brazil &amp; co", &rules),
        );

        assert_eq!(
            parse(&xml).unwrap(),
            (
                json!([{ "prefix": "978", "rules": "1" }]),
                json!([{
                    "prefix": "978", "group": "65", "agency": "Brazil & co",
                    "rules": "12,2273,20,80,0",
                }])
            )
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_file() {
        let group = |rules: &[(&str, &str)]| {
            let prefix = entry("EAN.UCC", "978", "a", &[("0000000-9999999", "1")]);
            parse(&message(&prefix, &entry("Group", "978-0", "a", rules)))
        };

        assert!(parse("<html></html>").is_err());
        assert!(group(&[("0000000-9999999", "2")]).is_ok());
        assert!(group(&[("0-9999999", "2")]).is_err());
        assert!(group(&[("0000000-9999999", "8")]).is_err());
        assert!(group(&[("5000000-9999999", "2"), ("0000000-4999999", "2")]).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_tables_back() {
        let to_xml = |tag: &str, prefix: String, agency: &Value, rules: &Value| {
            let mut start = 0;
            let ranges: Vec<_> = rules
                .as_str()
                .unwrap()
                .split(',')
                .map(|rule| {
                    let (end, length) = rule.split_at(rule.len() - 1);
                    let end: u32 = format!("{end:9<7}").parse().unwrap();
                    let range = format!("{start:07}-{end:07}");
                    start = end + 1;
                    (range, length.to_string())
                })
                .collect();
            let ranges: Vec<_> = ranges
                .iter()
                .map(|(range, length)| (range.as_str(), length.as_str()))
                .collect();
            let agency = agency.as_str().unwrap_or_default().replace('&', "&amp;");

            entry(tag, &prefix, &agency, &ranges)
        };
        let prefixes = committed("isbnRanges.json", "prefixes");
        let groups = committed("isbnRanges.json", "data");
        let text = |value: &Value| value.as_str().unwrap().to_string();
        let xml = message(
            &prefixes
                .as_array()
                .unwrap()
                .iter()
                .map(|it| to_xml("EAN.UCC", text(&it["prefix"]), &Value::Null, &it["rules"]))
                .collect::<String>(),
            &groups
                .as_array()
                .unwrap()
                .iter()
                .map(|it| {
                    let prefix = format!("{}-{}", text(&it["prefix"]), text(&it["group"]));
                    to_xml("Group", prefix, &it["agency"], &it["rules"])
                })
                .collect::<String>(),
        );

        assert_eq!(parse(&xml).unwrap(), (prefixes, groups));
    }
}
