//! `serviceItems.json`: the service list of the Lei Complementar 116/2003, from the Sistema
//! Nacional NFS-e.

use crate::dataset::{descriptions, Dataset};
use crate::markup::{collapse, regex};
use crate::sheet::{read_sheets, Rows};
use crate::source::Source;
use crate::Result;
use serde_json::Map;
use std::collections::BTreeMap;

const PAGE_FILE: &str = "documentacao-atual.html";
const PAGE_URL: &str =
    "https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual";
const WORKBOOK_FILE: &str = "anexo_b.xlsx";
const LAW_URL: &str = "https://www.planalto.gov.br/ccivil_03/leis/lcp/lcp116.htm";
const SHEET: &str = "LISTA.SERV.NAC.";
const HEADER: [&str; 5] = [
    "CÓDIGO DE TRIBUTAÇÃO NACIONAL",
    "ITEM",
    "SUBITEM",
    "DESDOBRO NACIONAL",
    "DESCRIÇÃO",
];

/// Item 99 is an addition of the national list: the law ends at item 40.
const LAST_LAW_ITEM: u32 = 40;

/// What the portal adds to the address of a file to serve it instead of a page about it.
const DOWNLOAD_SUFFIX: &str = "/@@download/file";

/// The address and the file name of the newest ANEXO B. The name has its version and date, so the
/// last one in order is the newest. The page has its content as JSON inside a script, with every
/// slash written as `\u002F`.
fn find_workbook(page: &str) -> Result<(String, String)> {
    let address = regex(
        r#"(?i)https://www\.gov\.br/nfse/[^"\\\s]*/(anexo[-_]b-nbs2-lista[-_]servico[-_]nacional[^"\\\s/]*\.xlsx)"#,
    );

    address
        .captures_iter(&page.replace(r"\u002F", "/"))
        .map(|found| (found[0].to_string(), found[1].to_string()))
        .max_by(|(_, a), (_, b)| a.cmp(b))
        .ok_or_else(|| "the NFS-e documentation page has no link to the ANEXO B".into())
}

/// Reads the subitems of the law. The sheet has three levels: the item (`SUBITEM` 0), the subitem
/// (`DESDOBRO NACIONAL` 0) and the national codes a subitem is split into.
fn parse(rows: &Rows) -> Result<BTreeMap<String, String>> {
    let mut table = BTreeMap::new();

    if rows.first().map(|header| header[..].to_vec()) != Some(HEADER.map(String::from).to_vec()) {
        return Err(format!("{SHEET} does not have the header {}", HEADER.join("|")).into());
    }

    for row in &rows[1..] {
        let number = |column: usize| row[column].trim().parse::<u32>();
        let (Ok(item), Ok(subitem), Ok(split)) = (number(1), number(2), number(3)) else {
            continue;
        };

        if item > LAST_LAW_ITEM || subitem == 0 || split != 0 {
            continue;
        }

        let description = collapse(&row[4]);

        if description.is_empty() {
            continue;
        }

        if table
            .insert(format!("{item:02}{subitem:02}"), description)
            .is_some()
        {
            return Err(format!("{SHEET} has the subitem {item}.{subitem:02} twice").into());
        }
    }

    Ok(table)
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let page = source.read(PAGE_FILE, PAGE_URL)?;
    let (url, name) = find_workbook(&String::from_utf8_lossy(&page))?;
    let workbook = source.read(WORKBOOK_FILE, &format!("{url}{DOWNLOAD_SUFFIX}"))?;
    let (_, rows) = read_sheets(&workbook)?
        .into_iter()
        .find(|(name, _)| name == SHEET)
        .ok_or_else(|| format!("the ANEXO B has no sheet named {SHEET}"))?;
    let table = parse(&rows)?;

    Ok(vec![Dataset {
        file: "serviceItems.json",
        source: vec![
            format!("{PAGE_URL} (Sistema Nacional NFS-e, {name})"),
            format!("{LAW_URL} (Lei Complementar 116/2003, Lista de serviços anexa)"),
        ],
        note: "Every subitem in force of the LC 116/2003 service list, as 4 bare digits. Vetoed \
               subitems, item headings and item 99 of the national list are left out.",
        count: table.len(),
        minimum: 190,
        body: Map::from_iter([("data".to_string(), descriptions(&table))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed_descriptions;
    use crate::sheet::tests::{rows, write_sheets};

    #[test]
    fn test_find_workbook() {
        let page = r#"<script>{"a":"https:\u002F\u002Fwww.gov.br\u002Fnfse\u002Fdoc\u002Fleia-me.pdf",
            "b":"https:\u002F\u002Fwww.gov.br\u002Fnfse\u002Fdoc\u002Fanexo-b-nbs2-lista-servico-nacional-snnfse-v1.01-20260122.xlsx",
            "c":"https:\u002F\u002Fwww.gov.br\u002Fnfse\u002Fdoc\u002Fanexo-b-nbs2-lista-servico-nacional-snnfse-v1.00-20251210.xlsx"}</script>"#;
        let name = "anexo-b-nbs2-lista-servico-nacional-snnfse-v1.01-20260122.xlsx";

        assert_eq!(
            find_workbook(page).unwrap(),
            (
                format!("https://www.gov.br/nfse/doc/{name}"),
                name.to_string()
            )
        );
        assert!(find_workbook("https://www.gov.br/nfse/doc/anexo_a.xlsx").is_err());
    }

    #[test]
    fn test_parse() {
        let workbook = write_sheets(&[(
            SHEET,
            rows(&[
                &HEADER,
                &["", "1", "0", "0", "Serviços de informática"],
                &["010101", "1", "1", "1", "Desdobro"],
                &["", "01", "02", "0", " Programação.\n"],
                &["", "=1", "=1", "=0", "Análise  de sistemas."],
                &["", "3", "1", "0", ""],
                &["", "99", "1", "0", "Sem incidência"],
            ]),
        )]);
        let table = parse(&read_sheets(&workbook).unwrap()[0].1).unwrap();

        assert_eq!(
            table.into_iter().collect::<Vec<_>>(),
            [
                ("0101".to_string(), "Análise de sistemas.".to_string()),
                ("0102".to_string(), "Programação.".to_string()),
            ]
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_sheet() {
        let item: &[&str] = &["", "1", "1", "0", "a"];

        assert!(parse(&rows(&[])).is_err());
        assert!(parse(&rows(&[&["ITEM", "SUBITEM"]])).is_err());
        assert!(parse(&rows(&[&HEADER, item, item])).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let committed = committed_descriptions("serviceItems.json");
        let mut sheet = rows(&[&HEADER]);

        for (code, description) in &committed {
            let (item, subitem) = code.split_at(2);
            sheet.extend(rows(&[&["", item, subitem, "0", description]]));
        }

        let table: Vec<_> = parse(&sheet).unwrap().into_iter().collect();
        assert_eq!(table, committed);
    }
}
