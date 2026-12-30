//! `ncm.json`: the NCM codes in force, from the Portal Único Siscomex.

use crate::dataset::Dataset;
use crate::markup::regex;
use crate::source::Source;
use crate::Result;
use chrono::NaiveDate;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

const FILE: &str = "ncm.json";
const URL: &str = "https://portalunico.siscomex.gov.br/classif/api/publico/nomenclatura/download/json?perfil=PUBLICO";

/// Reads the complete codes that are in force on `today`. A date that does not exist is an error.
fn parse(content: &[u8], today: NaiveDate) -> Result<BTreeSet<String>> {
    let content: Value = serde_json::from_slice(content)?;
    let entries = content["Nomenclaturas"]
        .as_array()
        .ok_or("the Siscomex file has no Nomenclaturas")?;
    let is_complete = regex(r"^\d{4}\.\d{2}\.\d{2}$");
    let mut codes = BTreeSet::new();

    for entry in entries {
        let field = |name: &str| {
            entry[name]
                .as_str()
                .ok_or_else(|| format!("{entry} has no {name}"))
        };
        let date = |name: &str| -> Result<NaiveDate> {
            Ok(NaiveDate::parse_from_str(field(name)?, "%d/%m/%Y")?)
        };
        let code = field("Codigo")?;

        if !is_complete.is_match(code) {
            continue;
        }

        if (date("Data_Inicio")?..=date("Data_Fim")?).contains(&today) {
            codes.insert(code.replace('.', ""));
        }
    }

    Ok(codes)
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let codes = parse(&source.read(FILE, URL)?, chrono::Utc::now().date_naive())?;

    Ok(vec![Dataset {
        file: "ncm.json",
        source: vec![format!("{URL} (Portal Único Siscomex)")],
        note: "Every complete 8-digit NCM code in force when the file was generated.",
        count: codes.len(),
        minimum: 10000,
        body: Map::from_iter([("data".to_string(), json!(codes))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 1, 2).unwrap()
    }

    fn entry(code: &str, start: &str, end: &str) -> Value {
        json!({ "Codigo": code, "Data_Inicio": start, "Data_Fim": end })
    }

    fn file(entries: Vec<Value>) -> Vec<u8> {
        json!({ "Nomenclaturas": entries }).to_string().into_bytes()
    }

    #[test]
    fn test_parse() {
        let file = file(vec![
            entry("01", "01/04/2022", "31/12/9999"),
            entry("0101.21.00", "01/04/2022", "31/12/9999"),
            entry("0101.29.00", "02/01/2026", "02/01/2026"),
            entry("0101.30.00", "03/01/2026", "31/12/9999"),
            entry("0101.90.00", "01/04/2022", "01/01/2026"),
        ]);

        assert_eq!(
            parse(&file, today())
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>(),
            ["01012100", "01012900"]
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_file() {
        assert!(parse(b"<html></html>", today()).is_err());
        assert!(parse(b"{}", today()).is_err());
        assert!(parse(&file(vec![json!({})]), today()).is_err());
        assert!(parse(
            &file(vec![entry("0101.21.00", "31/02/2022", "31/12/9999")]),
            today()
        )
        .is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let data = committed("ncm.json", "data");
        let entries = data
            .as_array()
            .unwrap()
            .iter()
            .map(|code| {
                let code = code.as_str().unwrap();
                let code = format!("{}.{}.{}", &code[..4], &code[4..6], &code[6..]);
                entry(&code, "01/04/2022", "31/12/9999")
            })
            .collect();

        assert_eq!(json!(parse(&file(entries), today()).unwrap()), data);
    }
}
