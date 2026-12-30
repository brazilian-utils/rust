//! `municipalities.json`: every municipality, from the IBGE.

use crate::dataset::Dataset;
use crate::source::Source;
use crate::Result;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

const FILE: &str = "municipios.json";
const URL: &str = "https://servicodados.ibge.gov.br/api/v1/localidades/municipios";

/// A name without accents and in lower case, which is how the names are sorted.
fn sort_key(name: &str) -> String {
    name.nfd()
        .filter(|character| !is_combining_mark(*character))
        .collect::<String>()
        .to_lowercase()
}

/// Reads the code, the name and the state of each municipality, sorted by name.
fn parse(content: &[u8]) -> Result<Vec<(String, String, String)>> {
    let content: Value = serde_json::from_slice(content)?;
    let entries = content
        .as_array()
        .ok_or("the IBGE file is not a list of municipalities")?;
    let mut codes = BTreeSet::new();
    let mut municipalities = Vec::new();

    for entry in entries {
        let code = entry["id"].as_u64().map(|id| id.to_string());
        let state = &entry["regiao-imediata"]["regiao-intermediaria"]["UF"]["sigla"];

        let (Some(code), Some(name), Some(state)) = (code, entry["nome"].as_str(), state.as_str())
        else {
            return Err(format!("the municipality {entry} has no code, name or state").into());
        };

        if code.len() != 7 || name.trim().is_empty() || state.len() != 2 {
            return Err(format!("unexpected municipality: {entry}").into());
        }

        if !codes.insert(code.clone()) {
            return Err(format!("the IBGE file has the municipality {code} twice").into());
        }

        municipalities.push((code, name.to_string(), state.to_string()));
    }

    municipalities
        .sort_by_cached_key(|(code, name, _)| (sort_key(name), name.clone(), code.clone()));

    Ok(municipalities)
}

fn to_data(municipalities: &[(String, String, String)]) -> Value {
    municipalities
        .iter()
        .map(|(code, name, state)| json!({ "code": code, "name": name, "stateCode": state }))
        .collect()
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let municipalities = parse(&source.read(FILE, URL)?)?;

    Ok(vec![Dataset {
        file: "municipalities.json",
        source: vec![format!("{URL} (IBGE, API de localidades)")],
        note: "Every Brazilian municipality, sorted by name (pt-BR collation).",
        count: municipalities.len(),
        minimum: 5_500,
        body: Map::from_iter([("data".to_string(), to_data(&municipalities))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed;

    fn entry(code: u32, name: &str, state: &str) -> Value {
        json!({
            "id": code,
            "nome": name,
            "microrregiao": null,
            "regiao-imediata": { "regiao-intermediaria": { "UF": { "sigla": state } } },
        })
    }

    fn parse_entries(entries: &[Value]) -> Result<Vec<(String, String, String)>> {
        parse(json!(entries).to_string().as_bytes())
    }

    #[test]
    fn test_parse() {
        let municipalities = parse_entries(&[
            entry(2914000, "Ipirá", "BA"),
            entry(2700102, "Água Branca", "AL"),
            entry(4207601, "Ipira", "SC"),
            entry(2200202, "Água Branca", "PI"),
            entry(5200050, "Abadia de Goiás", "GO"),
        ])
        .unwrap();
        let codes: Vec<&str> = municipalities.iter().map(|(code, ..)| &code[..]).collect();

        assert_eq!(
            codes,
            ["5200050", "2200202", "2700102", "4207601", "2914000"]
        );
        assert_eq!(
            to_data(&municipalities[..1]),
            json!([{ "code": "5200050", "name": "Abadia de Goiás", "stateCode": "GO" }])
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_file() {
        let valid = entry(5200050, "Abadia de Goiás", "GO");

        assert!(parse(b"<html></html>").is_err());
        assert!(parse(b"{}").is_err());
        assert!(parse_entries(&[json!({ "id": 5200050, "nome": "Abadia de Goiás" })]).is_err());
        assert!(parse_entries(&[entry(520005, "Abadia de Goiás", "GO")]).is_err());
        assert!(parse_entries(&[entry(5200050, "", "GO")]).is_err());
        assert!(parse_entries(&[valid.clone(), valid]).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let data = committed("municipalities.json", "data");
        let mut entries: Vec<Value> = data
            .as_array()
            .unwrap()
            .iter()
            .map(|municipality| {
                let text = |key: &str| municipality[key].as_str().unwrap();
                entry(
                    text("code").parse().unwrap(),
                    text("name"),
                    text("stateCode"),
                )
            })
            .collect();

        entries.reverse();

        assert_eq!(to_data(&parse_entries(&entries).unwrap()), data);
    }
}
