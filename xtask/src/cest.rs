//! `cest.json`: the Código Especificador da Substituição Tributária, from the annexes of the
//! Convênio ICMS 142/18 on the CONFAZ portal.

use crate::dataset::{descriptions, Dataset};
use crate::markup::{regex, to_text};
use crate::source::Source;
use crate::Result;
use chrono::NaiveDate;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const FILE: &str = "CV142_18.html";
const URL: &str = "https://www.confaz.fazenda.gov.br/legislacao/convenios/2018/CV142_18";

/// Anexo I has the segments and each of Anexos II to XXVI has the goods of one of them.
const ANNEXES: [&str; 26] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV",
    "XVI", "XVII", "XVIII", "XIX", "XX", "XXI", "XXII", "XXIII", "XXIV", "XXV", "XXVI",
];

/// A table row, with its cells as text.
struct Row {
    cells: Vec<String>,
    is_superseded: bool,
}

/// Reads the rows of an annex. CONFAZ keeps the superseded wordings next to the one in force. It
/// marks them with the green (`...verde`) classes, though not always, so the note row above a
/// wording is read as well: "Redação anterior" and "Redação original" head a superseded one.
fn read_rows(html: &str) -> Vec<Row> {
    let row = regex(r"(?s)<tr[^>]*>(.*?)</tr>");
    let cell = regex(r"(?s)<td[^>]*>(.*?)</td>");
    let superseded_class = regex(r#"class="[^"]*verde[^"]*""#);
    let note_class = regex(r#"class="[^"]*Remiss[^"]*""#);
    let superseded_note = regex(r"^Redação (?:anterior|original)");
    let mut after_note = false;
    let mut rows = Vec::new();

    for row in row.captures_iter(html) {
        let cells: Vec<String> = cell
            .captures_iter(&row[1])
            .map(|cell| to_text(&cell[1]))
            .collect();
        // Only the rows of goods and of segments have a code.
        let has_code = cells.len() >= 3 && cells[1..].iter().any(|cell| is_code(cell));

        if !has_code {
            after_note = note_class.is_match(&row[1])
                && cells
                    .first()
                    .is_some_and(|cell| superseded_note.is_match(cell));
            continue;
        }

        rows.push(Row {
            is_superseded: after_note || superseded_class.is_match(&row[1]),
            cells,
        });
        after_note = false;
    }

    rows
}

fn is_segment(text: &str) -> bool {
    text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The 7 digits of a CEST the way the annexes print it (`01.001.00`).
fn read_cest(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split('.').collect();
    let widths: Vec<usize> = parts.iter().map(|part| part.len()).collect();
    let digits = parts.concat();

    (widths == [2, 3, 2] && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(digits)
}

fn is_code(text: &str) -> bool {
    is_segment(text) || read_cest(text).is_some()
}

/// Fails when an amendment only takes effect later: its wording would be read as the one in force.
fn check_amendments(html: &str, today: NaiveDate) -> Result<()> {
    let effective_from = regex(r"efeitos(?: a partir)?(?: de)? (1[º°o]|\d{2})\.(\d{2})\.(\d{2})\b");

    for date in effective_from.captures_iter(&to_text(html)) {
        let day = date[1].trim_end_matches(['º', '°', 'o']).parse()?;
        let date = NaiveDate::from_ymd_opt(2000 + date[3].parse::<i32>()?, date[2].parse()?, day)
            .ok_or_else(|| format!("{FILE} has an unexpected date: {}", &date[0]))?;

        if date > today {
            return Err(format!(
                "{FILE} has an amendment that only takes effect on {date}: review which wording \
                 is in force"
            )
            .into());
        }
    }

    Ok(())
}

/// Reads Anexo I: `ITEM | NOME DO SEGMENTO | CÓDIGO DO SEGMENTO`.
fn read_segments(html: &str) -> Result<BTreeMap<String, String>> {
    let mut segments = BTreeMap::new();

    for Row {
        cells,
        is_superseded,
    } in read_rows(html)
    {
        if is_superseded || cells.len() != 3 || !is_segment(&cells[2]) {
            continue;
        }

        if segments
            .insert(cells[2].clone(), cells[1].clone())
            .is_some()
        {
            return Err(format!("{FILE} has the segment {} twice", cells[2]).into());
        }
    }

    Ok(segments)
}

/// Reads the goods of one annex, `ITEM | CEST | NCM/SH | DESCRIÇÃO`, into `goods`.
fn read_goods(
    annex: &str,
    html: &str,
    segments: &BTreeMap<String, String>,
    goods: &mut BTreeMap<String, String>,
) -> Result<()> {
    let mut annex_segment = None;

    for Row {
        cells,
        is_superseded,
    } in read_rows(html)
    {
        let (Some(code), Some(description)) = (read_cest(&cells[1]), cells.get(3)) else {
            continue;
        };

        if is_superseded || description.to_uppercase().starts_with("REVOGADO") {
            continue;
        }

        let segment = code[..2].to_string();

        if !segments.contains_key(&segment)
            || *annex_segment.get_or_insert_with(|| segment.clone()) != segment
        {
            return Err(format!("the CEST {code} is not of the segment of Anexo {annex}").into());
        }

        let description = description
            .trim_end_matches(|character: char| {
                ".;".contains(character) || character.is_whitespace()
            })
            .to_string();

        if description.is_empty() || goods.insert(code.clone(), description).is_some() {
            return Err(format!("the CEST {code} of Anexo {annex} is empty or repeated").into());
        }
    }

    Ok(())
}

struct Tables {
    segments: BTreeMap<String, String>,
    goods: BTreeMap<String, String>,
    /// The last convênio of the "Alterado pelo" line.
    amended_by: String,
}

fn parse(html: &str, today: NaiveDate) -> Result<Tables> {
    let heading = regex(r#"<p class="A6-1Subtitulo"[^>]*>\s*ANEXO ([IVX]+)\s*</p>"#);
    let amendments = regex(r#"(?s)<p class="A2DataPublicacao"[^>]*>(\s*Alterado pel.*?)</p>"#);
    let headings: Vec<_> = heading.captures_iter(html).collect();
    let start = headings
        .iter()
        .position(|heading| &heading[1] == ANNEXES[0])
        .unwrap_or(headings.len());
    let numerals: Vec<&str> = headings[start..]
        .iter()
        .take(ANNEXES.len())
        .map(|heading| heading.get(1).expect("a numeral").as_str())
        .collect();

    if numerals != ANNEXES {
        return Err(format!("{FILE} does not have Anexos I to XXVI").into());
    }

    let amended_by = amendments
        .captures(html)
        .and_then(|line| {
            regex(r"\d+/\d{2}\b")
                .find_iter(&to_text(&line[1]))
                .last()
                .map(|number| number.as_str().to_string())
        })
        .ok_or_else(|| format!("{FILE} does not say which convênios amended it"))?;
    let offset = |index: usize| {
        headings.get(start + index).map_or(html.len(), |heading| {
            heading.get(0).expect("a match").start()
        })
    };
    let mut segments = BTreeMap::new();
    let mut goods = BTreeMap::new();

    for (index, annex) in ANNEXES.iter().enumerate() {
        let html = &html[offset(index)..offset(index + 1)];

        check_amendments(html, today)?;

        if index == 0 {
            segments = read_segments(html)?;
        } else {
            read_goods(annex, html, &segments, &mut goods)?;
        }
    }

    Ok(Tables {
        segments,
        goods,
        amended_by,
    })
}

fn segments_data(segments: &BTreeMap<String, String>) -> Value {
    segments
        .iter()
        .map(|(code, name)| json!({ "code": code, "name": name }))
        .collect()
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let html = String::from_utf8(source.read(FILE, URL)?)?;
    let tables = parse(&html, chrono::Utc::now().date_naive())?;

    Ok(vec![Dataset {
        file: "cest.json",
        source: vec![format!(
            "{URL} (CONFAZ, Convênio ICMS 142/18, consolidated text, Anexos I to XXVI, last \
             amended by Convênio ICMS {})",
            tables.amended_by
        )],
        note: "Every CEST in force, with the description of its annex, and the segment names of \
               Anexo I. Revoked items are left out.",
        count: tables.goods.len(),
        minimum: 1_000,
        body: Map::from_iter([
            ("segments".to_string(), segments_data(&tables.segments)),
            ("data".to_string(), descriptions(&tables.goods)),
        ]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::{committed, committed_descriptions};

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 6, 30).unwrap()
    }

    fn row(cells: &[&str]) -> String {
        class_row("A8-1TabelaTexto", cells)
    }

    fn class_row(class: &str, cells: &[&str]) -> String {
        let cells: String = cells
            .iter()
            .map(|cell| format!("<td>\n<p class=\"{class}\">{cell}</p></td>"))
            .collect();
        format!("<tr class=\"x\">{cells}</tr>\n")
    }

    fn note(text: &str) -> String {
        class_row("A9-1Remissao", &[text])
    }

    /// A page whose Anexos from III on are empty.
    fn page(segments: &str, goods: &str) -> String {
        let mut page = "<p class=\"A2DataPublicacao\">Publicado em 19.12.18</p>\
             <p class=\"A2DataPublicacao\">Alterado pelo Conv. ICMS <a>38/19</a>, 180/24.</p>"
            .to_string();

        for (index, annex) in ANNEXES.iter().enumerate() {
            let rows = [segments, goods].get(index).copied().unwrap_or_default();
            page += &format!("<p class=\"A6-1Subtitulo\">ANEXO {annex}</p><table>{rows}</table>");
        }

        page
    }

    #[test]
    fn test_parse() {
        let segments = [
            row(&["ITEM", "NOME DO SEGMENTO", "CÓDIGO DO SEGMENTO"]),
            row(&["01.", "Autopeças", "01"]),
            note("Nova redação dada ao item 2, efeitos a partir de 01.02.25."),
            row(&["02.", "Bebidas", "02"]),
            note("Redação original, efeitos até 31.01.25."),
            row(&["02.", "Bebidas antigas", "02"]),
        ]
        .concat();
        let goods = [
            row(&["ITEM", "CEST", "NCM/SH", "DESCRIÇÃO"]),
            row(&[
                "2.0",
                "01.002.00",
                "3917",
                "Tubos<!-- x --> de&nbsp;<b>milho verde</b>;",
            ]),
            class_row(
                "A9-1Tabelaverde",
                &["2.0", "01.002.00", "3917", "Tubos antigos"],
            ),
            row(&["1.0", "01.001.00", "3815.12", "Catalisadores."]),
            note("Redação anterior dada ao item 1.0, efeitos 01.06.21. a 31.08.24"),
            row(&["1.0", "01.001.00", "3815.12", "Catalisadores antigos"]),
            row(&["3.0", "01.003.00", "", "REVOGADO"]),
        ]
        .concat();
        let tables = parse(&page(&segments, &goods), today()).unwrap();

        assert_eq!(tables.amended_by, "180/24");
        assert_eq!(
            segments_data(&tables.segments),
            json!([{ "code": "01", "name": "Autopeças" }, { "code": "02", "name": "Bebidas" }])
        );
        assert_eq!(
            descriptions(&tables.goods),
            json!([
                { "code": "0100100", "description": "Catalisadores" },
                { "code": "0100200", "description": "Tubos de milho verde" },
            ])
        );
    }

    #[test]
    fn test_parse_rejects_an_unexpected_page() {
        let segments = row(&["1", "Autopeças", "01"]) + &row(&["2", "Bebidas", "02"]);
        let goods = |rows: &[String]| parse(&page(&segments, &rows.concat()), today());
        let item = row(&["1.0", "01.001.00", "3815", "a"]);

        assert!(goods(std::slice::from_ref(&item)).is_ok());
        assert!(goods(&[item.clone(), item.clone()]).is_err());
        assert!(goods(&[item.clone(), row(&["1.0", "02.001.00", "", "b"])]).is_err());
        assert!(goods(&[row(&["1.0", "03.001.00", "", "b"])]).is_err());
        assert!(goods(&[row(&["1.0", "01.001.00", "", ";"])]).is_err());
        assert!(goods(&[note("Nova redação, efeitos a partir de 1º.01.27.")]).is_err());
        assert!(goods(&[note("Nova redação, efeitos a partir de 01.07.26.")]).is_err());
        assert!(goods(&[note("Nova redação, efeitos a partir de 30.06.26.")]).is_ok());
        assert!(parse("<html></html>", today()).is_err());
        assert!(parse(&page(&segments, "").replace("ANEXO XXVI<", "<"), today()).is_err());
        assert!(parse(&page(&segments, "").replace("Alterado", ""), today()).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_tables_back() {
        let segments = committed("cest.json", "segments");
        let goods = committed_descriptions("cest.json");
        let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;");
        let segment_rows: String = segments
            .as_array()
            .unwrap()
            .iter()
            .map(|it| {
                let name = escape(it["name"].as_str().unwrap());
                row(&["1", &name, it["code"].as_str().unwrap()])
            })
            .collect();
        let mut annexes: BTreeMap<&str, String> = BTreeMap::new();

        for (code, description) in &goods {
            let cest = format!("{}.{}.{}", &code[..2], &code[2..5], &code[5..]);
            let description = format!("{};", escape(description));
            *annexes.entry(&code[..2]).or_default() += &row(&["1.0", &cest, "", &description]);
        }

        // The Anexos that would be left over after one per segment stay empty.
        let mut html = page(&segment_rows, "");
        for (annex, rows) in ANNEXES[1..].iter().zip(annexes.values()) {
            let heading = format!("ANEXO {annex}</p><table>");
            html = html.replace(&heading, &format!("{heading}{rows}"));
        }

        assert!(annexes.len() < ANNEXES.len());

        let tables = parse(&html, today()).unwrap();

        assert_eq!(segments_data(&tables.segments), segments);
        assert_eq!(tables.goods.into_iter().collect::<Vec<_>>(), goods);
    }
}
