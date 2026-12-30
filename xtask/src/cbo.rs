//! `cbo.json`: the occupations of the CBO 2002, from the Ministério do Trabalho e Emprego.

use crate::dataset::{descriptions, Dataset};
use crate::markup::regex;
use crate::source::Source;
use crate::Result;
use encoding_rs::WINDOWS_1252;
use serde_json::Map;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const FILE: &str = "CBO2002 - Ocupacao.csv";
const URL: &str = "https://cbo.mte.gov.br/cbosite/pages/downloads.jsf";
const HEADER: &str = "CODIGO;TITULO";

/// The digest brazilian-utils/javascript reviewed (`scripts/cbo.ts`). When the ministry publishes
/// a new release, review the new file before changing it.
const SHA256: &str = "ad775f2f0b662cf1b702a9c610ed168a8dbf3a407fc67c81cc3b012e447f9893";

fn parse(csv: &str) -> Result<BTreeMap<String, String>> {
    let mut rows = csv.lines();
    let is_code = regex(r"^\d{6}$");
    let mut table = BTreeMap::new();

    if rows.next().map(str::trim) != Some(HEADER) {
        return Err(format!("{FILE} does not have the header {HEADER}").into());
    }

    for row in rows {
        let Some((code, title)) = row.split_once(';') else {
            continue;
        };
        let (code, title) = (code.trim(), title.trim());

        if is_code.is_match(code) && !title.is_empty() {
            table.insert(code.to_string(), title.to_string());
        }
    }

    Ok(table)
}

/// The site only serves the file after a reCAPTCHA, so there is nothing to download.
fn read(source: &Source) -> Result<Vec<u8>> {
    match source {
        Source::Official => Err(format!(
            "{URL} asks for a reCAPTCHA: download \"Estrutura CBO (CSV)\" and pass its folder to --from"
        )
        .into()),
        Source::Folder(_) => source.read(FILE, URL),
    }
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let csv = read(source)?;
    let digest: String = Sha256::digest(&csv)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    if digest != SHA256 {
        return Err(format!("{FILE} has the SHA-256 {digest}, not the reviewed {SHA256}").into());
    }

    let table = parse(&WINDOWS_1252.decode_without_bom_handling(&csv).0)?;

    Ok(vec![Dataset {
        file: "cbo.json",
        source: vec![format!(
            "{URL} (Ministério do Trabalho e Emprego, \"Estrutura CBO (CSV)\", {FILE}, files dated 10/07/2026)"
        )],
        note: "Every 6-digit occupation (ocupação) of the CBO 2002 with its official title. The \
               family (família) and the coarser levels are left out.",
        count: table.len(),
        minimum: 2700,
        body: Map::from_iter([("data".to_string(), descriptions(&table))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed_descriptions;

    #[test]
    fn test_parse() {
        let table =
            parse("CODIGO;TITULO\r\n212405; Analista; sênior \r\n2124;Família\r\n\r\n010105;")
                .unwrap();

        assert_eq!(
            table.into_iter().collect::<Vec<_>>(),
            [("212405".to_string(), "Analista; sênior".to_string())]
        );
    }

    #[test]
    fn test_unexpected_files_are_rejected() {
        assert!(parse("").is_err());
        assert!(parse("<html></html>").is_err());
        assert!(generate(&Source::Official).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let committed = committed_descriptions("cbo.json");
        let mut csv = HEADER.to_string();

        for (code, title) in &committed {
            csv += &format!("\r\n{code};{title}");
        }

        let table: Vec<_> = parse(&csv).unwrap().into_iter().collect();
        assert_eq!(table, committed);
    }
}
