//! `municipalityAreaCodes.json`: the DDD of every municipality, from Anatel.

use crate::dataset::Dataset;
use crate::source::{read_zip_file, Source};
use crate::Result;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

const FILE: &str = "pgcn.zip";
const URL: &str =
    "https://www.anatel.gov.br/dadosabertos/paineis_de_dados/areastarifarias/pgcn.zip";
const CSV: &str = "pgcn/Codigos_Nacionais.csv";
const HEADER: [&str; 9] = [
    "CO_MUNICIPIO",
    "SG_UF",
    "NO_UF",
    "NO_MUNICIPIO",
    "CN",
    "DT_INICIO_VIGENCIA",
    "DT_FIM_VIGENCIA",
    "DE_ALTERACAO_REGULAMENTAR",
    "VIGENTE",
];

/// Splits a `;` separated row, whose fields may be quoted.
fn split_row(row: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut quoted = false;
    let mut characters = row.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                characters.next();
                fields.last_mut().expect("a field").push('"');
            }
            '"' => quoted = !quoted,
            ';' if !quoted => fields.push(String::new()),
            _ => fields.last_mut().expect("a field").push(character),
        }
    }

    fields
}

fn is_digits(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// Reads the municipalities of each DDD. The codes a municipality had before stay in the file with
/// `VIGENTE` set to `Não`.
fn parse(csv: &str) -> Result<BTreeMap<u8, BTreeSet<String>>> {
    let mut rows = csv.trim_start_matches('\u{feff}').lines();

    if split_row(rows.next().unwrap_or_default()) != HEADER {
        return Err(format!("{CSV} does not have the header {}", HEADER.join(";")).into());
    }

    let mut municipalities = BTreeSet::new();
    let mut area_codes: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();

    for row in rows.filter(|row| !row.trim().is_empty()) {
        let fields = split_row(row);

        if fields.len() != HEADER.len() {
            return Err(format!("{CSV} has an unexpected row: {row}").into());
        }

        if fields[8] != "Sim" {
            continue;
        }

        let (municipality, area_code) = (&fields[0], &fields[4]);

        if !is_digits(municipality, 7) || !is_digits(area_code, 2) || area_code.contains('0') {
            return Err(format!("{CSV} has an unexpected row: {row}").into());
        }

        if !municipalities.insert(municipality.clone()) {
            return Err(format!("{CSV} has two codes in force for {municipality}").into());
        }

        area_codes
            .entry(area_code.parse()?)
            .or_default()
            .insert(municipality.clone());
    }

    Ok(area_codes)
}

fn to_data(area_codes: &BTreeMap<u8, BTreeSet<String>>) -> Value {
    area_codes
        .iter()
        .map(|(area_code, municipalities)| {
            json!({ "areaCode": area_code, "municipalityCodes": municipalities })
        })
        .collect()
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let archive = source.read(FILE, URL)?;
    let area_codes = parse(&String::from_utf8(read_zip_file(&archive, CSV)?)?)?;

    Ok(vec![Dataset {
        file: "municipalityAreaCodes.json",
        source: vec![format!("{URL} (Anatel, {CSV}, rows in force only)")],
        note: "The DDD (Código Nacional) of every municipality: for each DDD, the 7-digit IBGE \
               codes that dial it.",
        count: area_codes.values().map(BTreeSet::len).sum(),
        minimum: 5_500,
        body: Map::from_iter([("data".to_string(), to_data(&area_codes))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed;

    fn csv(rows: &[&str]) -> String {
        format!("\u{feff}{}\r\n{}\r\n", HEADER.join(";"), rows.join("\r\n"))
    }

    #[test]
    fn test_parse() {
        let area_codes = parse(&csv(&[
            "3550308;SP;São Paulo;São Paulo;11;01/01/2000;;;Sim",
            "1100015;RO;Rondônia;\"Alta Floresta; \"\"D'Oeste\"\"\";69;01/01/2000;;;Sim",
            "1100015;RO;Rondônia;Alta Floresta D'Oeste;68;01/01/1990;31/12/1999;;Não",
            "3548708;SP;São Paulo;São Bernardo do Campo;11;01/01/2000;;;Sim",
        ]))
        .unwrap();

        assert_eq!(
            to_data(&area_codes),
            json!([
                { "areaCode": 11, "municipalityCodes": ["3548708", "3550308"] },
                { "areaCode": 69, "municipalityCodes": ["1100015"] },
            ])
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_file() {
        assert!(parse("").is_err());
        assert!(parse("<html></html>").is_err());
        assert!(parse(&csv(&["355030;SP;;;11;;;;Sim"])).is_err());
        assert!(parse(&csv(&["3550308;SP;;;10;;;;Sim"])).is_err());
        assert!(parse(&csv(&["3550308;SP;;;11"])).is_err());
        assert!(parse(&csv(&["3550308;SP;;;11;;;;Sim", "3550308;SP;;;12;;;;Sim"])).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let data = committed("municipalityAreaCodes.json", "data");
        let mut rows = Vec::new();

        for entry in data.as_array().unwrap() {
            for municipality in entry["municipalityCodes"].as_array().unwrap() {
                let municipality = municipality.as_str().unwrap();
                rows.push(format!("{municipality};;;;{};;;;Sim", entry["areaCode"]));
            }
        }

        rows.reverse();

        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        assert_eq!(to_data(&parse(&csv(&rows)).unwrap()), data);
    }
}
