//! `cid10.json`: the CID-10 categories and subcategories, from DATASUS.

use crate::dataset::{descriptions, Dataset};
use crate::markup::regex;
use crate::source::{read_zip_file, Source};
use crate::Result;
use encoding_rs::WINDOWS_1252;
use serde_json::Map;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const FILE: &str = "CID10CSV.zip";

/// DATASUS only serves this file over plain HTTP, which is why its content is pinned below.
const URL: &str = "http://www2.datasus.gov.br/cid10/V2008/downloads/CID10CSV.zip";

/// The digest brazilian-utils/javascript reviewed (`scripts/cid10.ts`). When DATASUS publishes a
/// revision, review the new archive before changing it.
const SHA256: &str = "84f23809275575f751255048064bbb244b0de33fd5987ab98df0f98e5f5d2c95";

/// Each file of the archive and the column its codes are in.
const TABLES: [(&str, &str); 2] = [
    ("CID-10-CATEGORIAS.CSV", "CAT"),
    ("CID-10-SUBCATEGORIAS.CSV", "SUBCAT"),
];

const ADDITIONS_URL: &str =
    "ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/CID10/TABELAS/CID10.DBF";

/// The codes the WHO opened for emergency use, which the V2008 files predate. Copied by hand from
/// the table at `ADDITIONS_URL`.
const ADDITIONS: [(&str, &str); 4] = [
    ("U07", "Uso emergencial do U07"),
    ("U070", "Doença por cigarro eletrônico"),
    ("U071", "Infecção pelo novo Coronavírus (COVID-19)"),
    ("U072", "COVID-19, vírus não identificado"),
];

/// Reads a `;` separated table, which has no quoting: a `"` in a description is literal. A
/// category with no subcategory is in both files, with the same description.
fn parse(
    file: &str,
    code_column: &str,
    csv: &str,
    table: &mut BTreeMap<String, String>,
) -> Result<()> {
    let mut rows = csv.lines();
    let header: Vec<&str> = rows.next().unwrap_or_default().trim().split(';').collect();
    let find = |name: &str| {
        header
            .iter()
            .position(|column| *column == name)
            .ok_or_else(|| format!("{file} has no column {name}"))
    };
    let (code_index, description_index) = (find(code_column)?, find("DESCRICAO")?);
    let is_code = regex(r"^[A-Z]\d{2}\d?$");
    let mut count = 0;

    for row in rows {
        let fields: Vec<&str> = row.split(';').map(str::trim).collect();
        let code = fields.get(code_index).copied().unwrap_or_default();
        let description = fields.get(description_index).copied().unwrap_or_default();

        if is_code.is_match(code) && !description.is_empty() {
            table.insert(code.to_string(), description.to_string());
            count += 1;
        }
    }

    if count == 0 {
        return Err(format!("{file} has no code").into());
    }

    Ok(())
}

fn build(read: impl Fn(&str) -> Result<Vec<u8>>) -> Result<BTreeMap<String, String>> {
    let mut table = BTreeMap::new();

    for (file, code_column) in TABLES {
        let csv = read(file)?;
        let csv = WINDOWS_1252.decode_without_bom_handling(&csv).0;
        parse(file, code_column, &csv, &mut table)?;
    }

    for (code, description) in ADDITIONS {
        if table
            .insert(code.to_string(), description.to_string())
            .is_some()
        {
            return Err(format!("{FILE} already has {code}").into());
        }
    }

    Ok(table)
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let archive = source.read(FILE, URL)?;
    let digest: String = Sha256::digest(&archive)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();

    if digest != SHA256 {
        return Err(format!("{FILE} has the SHA-256 {digest}, not the reviewed {SHA256}").into());
    }

    let table = build(|file| read_zip_file(&archive, file))?;

    Ok(vec![Dataset {
        file: "cid10.json",
        source: vec![
            format!("{URL} (DATASUS, CID-10 V2008, categories and subcategories)"),
            format!("{ADDITIONS_URL} (DATASUS, SIM table, source of U07, U07.0, U07.1 and U07.2)"),
        ],
        note: "Every CID-10 category (3 characters) and subcategory (4 characters, without the \
               dot).",
        count: table.len(),
        minimum: 14_000,
        body: Map::from_iter([("data".to_string(), descriptions(&table))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed_descriptions;

    fn build_from(categories: &str, subcategories: &str) -> Result<BTreeMap<String, String>> {
        build(|file| {
            let csv = if file == TABLES[0].0 {
                categories
            } else {
                subcategories
            };
            Ok(WINDOWS_1252.encode(csv).0.into_owned())
        })
    }

    #[test]
    fn test_build() {
        let table = build_from(
            "CAT;CLASSIF;DESCRICAO;DESCRABREV;REFER;EXCLUIDOS;\r\nA00;;Cólera ;A00 Colera;;;\r\n",
            "SUBCAT;CLASSIF;RESTRSEXO;CAUSAOBITO;DESCRICAO;\r\nA009;;;;Cólera \"não\" especificada;\r\n\
             A00-A09;;;;Capítulo;\r\nB99;;;;;\r\n",
        )
        .unwrap();
        let entry = |code: &str, text: &str| (code.to_string(), text.to_string());

        assert_eq!(
            table.into_iter().take(3).collect::<Vec<_>>(),
            [
                entry("A00", "Cólera"),
                entry("A009", "Cólera \"não\" especificada"),
                entry("U07", "Uso emergencial do U07"),
            ]
        );
    }

    #[test]
    fn test_build_rejects_an_unexpected_file() {
        let categories = "CAT;DESCRICAO\nA00;a";

        assert!(build_from(categories, "SUBCAT;DESCRICAO\nA000;b").is_ok());
        assert!(build_from(categories, "<html></html>").is_err());
        assert!(build_from(categories, "SUBCAT;DESCRICAO\n").is_err());
        assert!(build_from(categories, "SUBCAT;DESCRICAO\nU071;b").is_err());
    }

    #[test]
    fn test_generate_rejects_an_archive_that_was_not_reviewed() {
        let folder = std::env::temp_dir().join(format!("xtask-cid10-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), "other").unwrap();

        let error = generate(&Source::Folder(folder.clone())).err().unwrap();
        std::fs::remove_dir_all(folder).unwrap();

        assert!(error.to_string().contains("SHA-256"));
    }

    #[test]
    fn test_build_gives_the_committed_table_back() {
        let committed = committed_descriptions("cid10.json");
        let mut categories = "CAT;DESCRICAO".to_string();
        let mut subcategories = "SUBCAT;DESCRICAO".to_string();

        for (code, description) in &committed {
            let csv = if code.len() == 3 {
                &mut categories
            } else {
                &mut subcategories
            };

            if !code.starts_with("U07") {
                *csv += &format!("\r\n{code};{description}");
            }
        }

        let table: Vec<_> = build_from(&categories, &subcategories)
            .unwrap()
            .into_iter()
            .collect();
        assert_eq!(table, committed);
    }
}
