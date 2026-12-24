//! `cstIbsCbs.json` and `classTrib.json`: the IBS and CBS classification tables, from the Portal
//! Nacional da NF-e.

use crate::dataset::{descriptions, Dataset};
use crate::markup::{collapse, decode_entities, regex, to_text};
use crate::sheet::{read_sheets, Rows};
use crate::source::{Portal, Source};
use crate::Result;
use reqwest::Url;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

const PORTAL: &str = "https://www.nfe.fazenda.gov.br/portal/";

const REQUEST: Portal = Portal {
    // Without this cookie the portal answers with a redirect that only sets it.
    cookie: "AspxAutoDetectCookieSupport=1",
    // The certificate of the portal is issued under the Let's Encrypt "ISRG Root YR", which most
    // systems do not have yet. This is its copy signed by the "ISRG Root X1", which they do have:
    // https://letsencrypt.org/certificates/
    root: Some(include_bytes!("../data/isrg-root-yr-by-x1.pem")),
};

/// "Documentos" > "Diversos", which lists every version of the table.
const TABLES_FILE: &str = "diversos.html";
const TABLES_PATH: &str = "listaConteudo.aspx?tipoConteudo=/NJarYc9nus=";
const TABLES_TITLE: &str = r"(Tabela de (?:Código de )?Classificação Tributária do IBS.*?)\s*-?\s*Publicada em (\d{2})/(\d{2})/(\d{4})";

/// "Documentos" > "Informes Técnicos", which lists every version of the one that defines the table.
const REPORTS_FILE: &str = "informes_tecnicos.html";
const REPORTS_PATH: &str = "listaConteudo.aspx?tipoConteudo=hXzemuyNHW4=";
const REPORTS_TITLE: &str =
    r"Informe Técnico 2025\.002\s*-?\s*v\.(\d+\.\d+).*Publicado em (\d{2})/(\d{2})/(\d{4})";

const WORKBOOK_FILE: &str = "classificacao_tributaria.xlsx";

const CST: &str = "CST-IBS/CBS";
const CST_DESCRIPTION: &str = "Descrição CST-IBS/CBS";
const CLASS_TRIB: &str = "cClassTrib";
const CLASS_TRIB_NAME: &str = "Nome cClassTrib";
const CLASS_TRIB_DESCRIPTION: &str = "Descrição cClassTrib";
const VALID_FROM: &str = "dIniVig";
const VALID_UNTIL: &str = "dFimVig";

/// Serial number of 1970-01-01 in a workbook.
const EPOCH: i64 = 25_569;

struct Listing {
    url: String,
    /// The first group of the title: the name of the table or the version of the report.
    label: String,
    published_at: String,
}

/// The newest entry of a listing page whose title matches.
fn find_latest(page: &str, title: &str) -> Result<Listing> {
    let anchor = regex(r#"(?s)<a[^>]*href="(exibirArquivo\.aspx\?conteudo=[^"]*)"[^>]*>(.*?)</a>"#);
    let title = regex(title);
    let portal = Url::parse(PORTAL)?;
    let mut latest: Option<Listing> = None;

    for link in anchor.captures_iter(page) {
        let text = to_text(&link[2].replace('<', " <"));
        let Some(found) = title.captures(&text) else {
            continue;
        };
        let published_at = format!("{}-{}-{}", &found[4], &found[3], &found[2]);

        if latest
            .as_ref()
            .map_or(true, |latest| published_at > latest.published_at)
        {
            let href = decode_entities(&link[1]).replace(' ', "+");

            latest = Some(Listing {
                url: portal.join(&href)?.to_string(),
                label: found[1].to_string(),
                published_at,
            });
        }
    }

    latest.ok_or_else(|| format!("no entry of the portal matches {title}").into())
}

type Row = HashMap<String, String>;

/// Turns the rows of a worksheet into records keyed by its header. Empty cells are left out.
fn to_records(rows: &Rows) -> Vec<Row> {
    let header: Vec<String> = rows
        .first()
        .map(|header| header.iter().map(|name| collapse(name)).collect())
        .unwrap_or_default();

    rows.iter()
        .skip(1)
        .map(|cells| {
            header
                .iter()
                .cloned()
                .zip(cells.iter().map(|cell| collapse(cell)))
                .filter(|(name, value)| !name.is_empty() && !value.is_empty())
                .collect()
        })
        .collect()
}

fn read_date(row: &Row, column: &str) -> Result<Option<f64>> {
    row.get(column)
        .map(|value| {
            value
                .parse()
                .map_err(|_| format!("{column} is not a date: {value}").into())
        })
        .transpose()
}

/// Whether `today` (a serial number) is inside the validity of a classification. One that was
/// excluded stays in the table with a `dFimVig`.
fn is_in_force(row: &Row, today: i64) -> Result<bool> {
    let today = today as f64;

    Ok(
        read_date(row, VALID_FROM)?.map_or(true, |start| start <= today)
            && read_date(row, VALID_UNTIL)?.map_or(true, |end| today <= end),
    )
}

struct Tables {
    csts: BTreeMap<String, String>,
    /// The name and the description of each cClassTrib.
    classifications: BTreeMap<String, (String, String)>,
}

/// Builds both tables. The worksheet of the classifications words the CST descriptions
/// differently, so they are only read from the one that has no cClassTrib.
fn parse(sheets: &[Rows], today: i64) -> Result<Tables> {
    let rows: Vec<Row> = sheets.iter().flat_map(to_records).collect();
    let is_cst = regex(r"^\d{3}$");
    let is_class_trib = regex(r"^\d{6}$");
    let mut csts = BTreeMap::new();
    let mut classifications = BTreeMap::new();

    for row in rows.iter().filter(|row| !row.contains_key(CLASS_TRIB)) {
        if let (Some(cst), Some(description)) = (row.get(CST), row.get(CST_DESCRIPTION)) {
            if !is_cst.is_match(cst) {
                return Err(format!("the CST {cst} does not have 3 digits").into());
            }

            csts.insert(cst.clone(), description.clone());
        }
    }

    for row in &rows {
        let Some(code) = row.get(CLASS_TRIB) else {
            continue;
        };

        if !is_in_force(row, today)? {
            continue;
        }

        if !is_class_trib.is_match(code) || !csts.contains_key(&code[..3]) {
            return Err(format!("the cClassTrib {code} does not start with a CST").into());
        }

        let (Some(name), Some(description)) =
            (row.get(CLASS_TRIB_NAME), row.get(CLASS_TRIB_DESCRIPTION))
        else {
            return Err(format!("the cClassTrib {code} has no name or no description").into());
        };

        if classifications
            .insert(code.clone(), (name.clone(), description.clone()))
            .is_some()
        {
            return Err(format!("the cClassTrib {code} is in force twice").into());
        }
    }

    Ok(Tables {
        csts,
        classifications,
    })
}

fn class_trib_data(classifications: &BTreeMap<String, (String, String)>) -> Value {
    classifications
        .iter()
        .map(|(code, (name, description))| {
            json!({ "code": code, "name": name, "description": description })
        })
        .collect()
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let read = |file: &str, url: &str| source.read_from(file, url, &REQUEST);
    let page = |file: &str, path: &str| -> Result<String> {
        Ok(String::from_utf8_lossy(&read(file, &format!("{PORTAL}{path}"))?).into_owned())
    };
    let table = find_latest(&page(TABLES_FILE, TABLES_PATH)?, TABLES_TITLE)?;
    let report = find_latest(&page(REPORTS_FILE, REPORTS_PATH)?, REPORTS_TITLE)?;
    let sheets: Vec<Rows> = read_sheets(&read(WORKBOOK_FILE, &table.url)?)?
        .into_iter()
        .map(|(_, rows)| rows)
        .collect();
    let today = chrono::Utc::now().timestamp().div_euclid(86_400) + EPOCH;
    let tables = parse(&sheets, today)?;
    let source = vec![
        format!(
            "{} (Portal Nacional da NF-e, {}, published on {})",
            table.url, table.label, table.published_at
        ),
        format!(
            "{} (Informe Técnico 2025.002 v.{})",
            report.url, report.label
        ),
    ];

    Ok(vec![
        Dataset {
            file: "cstIbsCbs.json",
            source: source.clone(),
            note: "Every CST-IBS/CBS code of the official table.",
            count: tables.csts.len(),
            minimum: 15,
            body: Map::from_iter([("data".to_string(), descriptions(&tables.csts))]),
        },
        Dataset {
            file: "classTrib.json",
            source,
            note: "Every cClassTrib in force. Classifications whose validity (dFimVig) was \
                   closed are left out.",
            count: tables.classifications.len(),
            minimum: 150,
            body: Map::from_iter([("data".to_string(), class_trib_data(&tables.classifications))]),
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::{committed, committed_descriptions};
    use crate::sheet::tests::{rows, write_sheets};

    const CST_HEADER: &[&str] = &[CST, CST_DESCRIPTION];
    const CLASS_TRIB_HEADER: &[&str] = &[
        CST,
        CST_DESCRIPTION,
        CLASS_TRIB,
        CLASS_TRIB_NAME,
        CLASS_TRIB_DESCRIPTION,
        VALID_FROM,
        VALID_UNTIL,
    ];

    /// 2026-06-30.
    const TODAY: i64 = 46_203;

    fn parse_rows(csts: &[&[&str]], classifications: &[&[&str]]) -> Result<Tables> {
        let sheet = |header: &[&str], body: &[&[&str]]| {
            let mut sheet = rows(&[header]);
            sheet.extend(rows(body));
            sheet
        };
        let workbook = write_sheets(&[
            ("CST", sheet(CST_HEADER, csts)),
            ("cClassTrib", sheet(CLASS_TRIB_HEADER, classifications)),
        ]);
        let sheets: Vec<Rows> = read_sheets(&workbook)?
            .into_iter()
            .map(|(_, rows)| rows)
            .collect();

        parse(&sheets, TODAY)
    }

    #[test]
    fn test_portal_root_is_a_certificate() {
        assert!(reqwest::Certificate::from_pem(REQUEST.root.unwrap()).is_ok());
    }

    #[test]
    fn test_find_latest() {
        let page = r#"<a href="exibirArquivo.aspx?conteudo=aaa="><span>Tabela de Código de Classificação Tributária do IBS/CBS</span><br/>Publicada em 31/12/2025</a>
            <a class="x" href="exibirArquivo.aspx?conteudo=b b&#43;c=">Tabela de Classificação Tributária do IBS e CBS -
            Publicada em 23/06/2026</a>
            <a href="exibirArquivo.aspx?conteudo=ddd=">Outra tabela - Publicada em 24/06/2026</a>"#;
        let latest = find_latest(page, TABLES_TITLE).unwrap();

        assert_eq!(
            latest.url,
            format!("{PORTAL}exibirArquivo.aspx?conteudo=b+b+c=")
        );
        assert_eq!(
            latest.label,
            "Tabela de Classificação Tributária do IBS e CBS"
        );
        assert_eq!(latest.published_at, "2026-06-23");
        assert!(find_latest("<html></html>", TABLES_TITLE).is_err());

        let page = r#"<a href="exibirArquivo.aspx?conteudo=eee=">Informe Técnico 2025.002 - v.1.60 - RTC - Publicado em 23/06/2026</a>"#;
        assert_eq!(find_latest(page, REPORTS_TITLE).unwrap().label, "1.60");
    }

    #[test]
    fn test_parse() {
        let tables = parse_rows(
            &[&["200", "Alíquota  reduzida"], &["000", "Integral"]],
            &[
                &[
                    "200",
                    "Outra",
                    "200002",
                    "B",
                    "b",
                    "2026-06-30",
                    "2026-06-30",
                ],
                &["200", "Outra", "200001", "A", "a", "", ""],
                &["200", "Outra", "200003", "C", "c", "2026-07-01", ""],
                &[
                    "200",
                    "Outra",
                    "200004",
                    "D",
                    "d",
                    "2026-01-01",
                    "2026-06-29",
                ],
            ],
        )
        .unwrap();

        assert_eq!(
            descriptions(&tables.csts),
            json!([
                { "code": "000", "description": "Integral" },
                { "code": "200", "description": "Alíquota reduzida" },
            ])
        );
        assert_eq!(
            class_trib_data(&tables.classifications),
            json!([
                { "code": "200001", "name": "A", "description": "a" },
                { "code": "200002", "name": "B", "description": "b" },
            ])
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_workbook() {
        let csts: &[&[&str]] = &[&["000", "Integral"]];
        let row: &[&str] = &["000", "x", "000001", "A", "a"];

        assert!(parse_rows(csts, &[row]).is_ok());
        assert!(parse_rows(&[&["00", "Integral"]], &[]).is_err());
        assert!(parse_rows(csts, &[row, row]).is_err());
        assert!(parse_rows(csts, &[&["200", "x", "200001", "A", "a"]]).is_err());
        assert!(parse_rows(csts, &[&["000", "x", "00001", "A", "a"]]).is_err());
        assert!(parse_rows(csts, &[&["000", "x", "000001", "A", ""]]).is_err());
        assert!(parse_rows(csts, &[&["000", "x", "000001", "A", "a", "", "em breve"]]).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_tables_back() {
        let csts = committed_descriptions("cstIbsCbs.json");
        let classifications = committed("classTrib.json", "data");
        let mut cst_sheet = rows(&[CST_HEADER]);
        let mut class_trib_sheet = rows(&[CLASS_TRIB_HEADER]);

        for (code, description) in &csts {
            cst_sheet.extend(rows(&[&[code, description]]));
        }

        for entry in classifications.as_array().unwrap() {
            let text = |key: &str| entry[key].as_str().unwrap();
            let code = text("code");
            let row = ["", "", code, text("name"), text("description"), "", ""];
            class_trib_sheet.extend(rows(&[&row]));
        }

        let tables = parse(&[cst_sheet, class_trib_sheet], TODAY).unwrap();

        assert_eq!(tables.csts.into_iter().collect::<Vec<_>>(), csts);
        assert_eq!(class_trib_data(&tables.classifications), classifications);
    }
}
