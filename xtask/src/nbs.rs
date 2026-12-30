//! `nbs.json`: the Nomenclatura Brasileira de Serviços 2.0, from the MDIC.

use crate::dataset::{descriptions, Dataset};
use crate::markup::{collapse, regex};
use crate::source::Source;
use crate::Result;
use encoding_rs::WINDOWS_1252;
use serde_json::Map;
use std::collections::BTreeMap;

const FILE: &str = "NBSa_2-0.csv";
const URL: &str = "https://www.gov.br/mdic/pt-br/images/REPOSITORIO/scs/decos/NBS/NBSa_2-0.csv";
const HEADER: &str = "NBS 2.0;DESCRIÇÃO";

/// Splits the records of the CSV: a line break inside a quoted field does not end one.
fn split_records(csv: &str) -> Vec<String> {
    let mut quoted = false;

    csv.split(|character| {
        quoted ^= character == '"';
        character == '\n' && !quoted
    })
    .map(|record| record.trim_end_matches('\r').to_string())
    .collect()
}

fn read_field(field: &str) -> Result<String> {
    let field = field.trim();

    match field.strip_prefix('"') {
        None => Ok(collapse(field)),
        Some(text) => {
            let text = text
                .strip_suffix('"')
                .ok_or_else(|| format!("{field} opens a quote it never closes"))?;

            Ok(collapse(&text.replace("\"\"", "\"")))
        }
    }
}

/// Reads the complete codes. The chapter, position and subposition headings are left out.
fn parse(csv: &str) -> Result<BTreeMap<String, String>> {
    let records = split_records(csv);
    let complete_code = regex(r"^\d\.\d{4}\.\d{2}\.\d{2}$");
    let mut table = BTreeMap::new();

    if records[0].trim() != HEADER {
        return Err(format!("{FILE} does not have the header {HEADER}").into());
    }

    for record in &records[1..] {
        let Some((code, description)) = record.split_once(';') else {
            continue;
        };

        if !complete_code.is_match(code.trim()) {
            continue;
        }

        let description = read_field(description)?;

        if description.is_empty() {
            return Err(format!("{FILE} has no description for {code}").into());
        }

        if table
            .insert(code.trim().replace('.', ""), description)
            .is_some()
        {
            return Err(format!("{FILE} has {code} twice").into());
        }
    }

    Ok(table)
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let csv = source.read(FILE, URL)?;
    let table = parse(&WINDOWS_1252.decode_without_bom_handling(&csv).0)?;

    Ok(vec![Dataset {
        file: "nbs.json",
        source: vec![format!(
            "{URL} (MDIC, NBS 2.0, Portarias Conjuntas RFB/SCS 1.429/2018 and 2.000/2018)"
        )],
        note: "Every complete 9-digit NBS 2.0 code. Chapter, position and subposition headings \
               are left out.",
        count: table.len(),
        minimum: 900,
        body: Map::from_iter([("data".to_string(), descriptions(&table))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed_descriptions;

    #[test]
    fn test_parse() {
        let table = parse(
            "NBS 2.0;DESCRIÇÃO\r\n1.01;Serviços de construção\r\n1.0101.1;Edificações\r\n\
             1.0101.12.00;\"Com \"\"mais\"\"\r\n de dois; pavimentos\"\r\n\
             1.0101.11.00; De um  pavimento \r\n;\r\n",
        )
        .unwrap();

        assert_eq!(
            table.into_iter().collect::<Vec<_>>(),
            [
                ("101011100".to_string(), "De um pavimento".to_string()),
                (
                    "101011200".to_string(),
                    "Com \"mais\" de dois; pavimentos".to_string()
                ),
            ]
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_file() {
        assert!(parse("").is_err());
        assert!(parse("<html></html>").is_err());
        assert!(parse("NBS 2.0;DESCRIÇÃO\n1.0101.11.00;").is_err());
        assert!(parse("NBS 2.0;DESCRIÇÃO\n1.0101.11.00;\"a").is_err());
        assert!(parse("NBS 2.0;DESCRIÇÃO\n1.0101.11.00;a\n1.0101.11.00;b").is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let committed = committed_descriptions("nbs.json");
        let mut csv = HEADER.to_string();

        for (code, description) in &committed {
            let (chapter, rest) = code.split_at(1);
            let description = description.replace('"', "\"\"");
            csv += &format!(
                "\r\n{chapter}.{}.{}.{};\"{description}\"",
                &rest[..4],
                &rest[4..6],
                &rest[6..]
            );
        }

        let table: Vec<_> = parse(&csv).unwrap().into_iter().collect();
        assert_eq!(table, committed);
    }
}
