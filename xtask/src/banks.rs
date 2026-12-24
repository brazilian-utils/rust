//! `banks.json`: the banks that have a COMPE code, from the Banco Central.

use crate::dataset::Dataset;
use crate::markup::regex;
use crate::source::Source;
use crate::Result;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const FILE: &str = "ParticipantesSTR.csv";
const URL: &str = "https://www.bcb.gov.br/content/estabilidadefinanceira/str1/ParticipantesSTR.csv";

/// The column of each field, by position: the header changes its spelling between releases.
const ISPB: usize = 0;
const CODE: usize = 2;
const NAME: usize = 5;

/// The ISPB and the name of each bank, by code.
type Banks = BTreeMap<String, (String, String)>;

fn read_fields(row: &str) -> Vec<String> {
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
            ',' if !quoted => fields.push(String::new()),
            _ => fields.last_mut().expect("a field").push(character),
        }
    }

    fields
}

/// Reads the participants that have a code. The code is `n/a` in the others.
fn parse(csv: &str) -> Result<Banks> {
    let is_code = regex(r"^\d{1,3}$");
    let is_ispb = regex(r"^[0-9A-Z]{8}$");
    let mut table = Banks::new();

    for row in csv.trim_start_matches('\u{feff}').lines().skip(1) {
        let fields = read_fields(row);
        let field = |index: usize| fields.get(index).map_or("", |field| field.trim());
        let (ispb, code, name) = (field(ISPB), field(CODE), field(NAME));

        if !is_code.is_match(code) || code.bytes().all(|digit| digit == b'0') {
            continue;
        }

        if !is_ispb.is_match(ispb) || name.is_empty() {
            return Err(format!("{FILE} has no ISPB or no name for the bank {code}").into());
        }

        table.insert(format!("{code:0>3}"), (ispb.to_string(), name.to_string()));
    }

    Ok(table)
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let table = parse(&String::from_utf8(source.read(FILE, URL)?)?)?;
    let data: Value = table
        .iter()
        .map(|(code, (ispb, name))| json!({ "code": code, "ispb": ispb, "name": name }))
        .collect();

    Ok(vec![Dataset {
        file: "banks.json",
        source: vec![format!(
            "{URL} (Banco Central do Brasil, participants of the Sistema de Transferência de Reservas)"
        )],
        note: "Every participant that has a compensation code (COMPE), with its full name \
               (Nome_Extenso). The participants without one are left out.",
        count: table.len(),
        minimum: 400,
        body: Map::from_iter([("data".to_string(), data)]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed;

    const HEADER: &str = "ISPB,Nome_Reduzido,Número_Código,Participa_da_Compe,Acesso_Principal,Nome_Extenso,Início_da_Operação";

    #[test]
    fn test_parse() {
        let csv = format!(
            "\u{feff}{HEADER}\r\n\
             00000000,BB,1,Sim,RSFN,\"Banco \"\"do\"\" Brasil, S.A. \",22/04/2002\r\n\
             00038121,Selic,n/a,Não,RSFN,Selic,22/04/2002\r\n\
             00038166,Bacen,000,Não,RSFN,Bacen,22/04/2002\r\n"
        );

        assert_eq!(
            parse(&csv).unwrap().into_iter().collect::<Vec<_>>(),
            [(
                "001".to_string(),
                (
                    "00000000".to_string(),
                    "Banco \"do\" Brasil, S.A.".to_string()
                )
            )]
        );
    }

    #[test]
    fn test_parse_rejects_an_incomplete_bank() {
        assert!(parse(&format!("{HEADER}\n1,a,341,Sim,RSFN,Banco,x")).is_err());
        assert!(parse(&format!("{HEADER}\n00000000,a,341,Sim,RSFN")).is_err());
        assert!(parse("<html></html>").unwrap().is_empty());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let data = committed("banks.json", "data");
        let text = |bank: &Value, key: &str| bank[key].as_str().unwrap().to_string();
        let banks: Vec<_> = data
            .as_array()
            .unwrap()
            .iter()
            .map(|bank| (text(bank, "code"), (text(bank, "ispb"), text(bank, "name"))))
            .collect();
        let mut csv = HEADER.to_string();

        for (code, (ispb, name)) in &banks {
            let name = name.replace('"', "\"\"");
            csv += &format!("\r\n{ispb},,{code},Sim,RSFN,\"{name}\",");
        }

        assert_eq!(parse(&csv).unwrap().into_iter().collect::<Vec<_>>(), banks);
    }
}
