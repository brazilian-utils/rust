//! `cfop.json`: the operable CFOP codes, from the CONFAZ.

use crate::dataset::{descriptions, Dataset};
use crate::markup::{collapse, decode_entities, regex};
use crate::source::Source;
use crate::Result;
use serde_json::Map;
use std::collections::BTreeMap;

const FILE: &str = "cfop_cvsn_1-6.24.html";
const URL: &str = "https://www.confaz.fazenda.gov.br/legislacao/ajustes/sinief/cfop_cvsn_1-6.24";

/// The sentence that opens the body of an operable code. The group and subgroup headings (1.000,
/// 1.100...) say "Classificam-se neste grupo" instead.
const OPERABLE_BODY: &str = "Classificam-se neste código";

/// Reads the text in force. The page also prints every superseded wording, under other classes.
fn parse(html: &str) -> BTreeMap<String, String> {
    let paragraphs: Vec<String> = regex(r#"<p class="A5-1TextoAcordo">([^<]*)</p>"#)
        .captures_iter(html)
        .map(|paragraph| collapse(&decode_entities(&paragraph[1])))
        .collect();
    let code_line = regex(r"^(\d)\.(\d{3})\s*[-–]\s*(.+)$");
    let mut table = BTreeMap::new();

    for (index, paragraph) in paragraphs.iter().enumerate() {
        let Some(line) = code_line.captures(paragraph) else {
            continue;
        };
        let code = format!("{}{}", &line[1], &line[2]);
        let next = paragraphs.get(index + 1).map_or("", String::as_str);

        // Some codes have the body in the same paragraph.
        let description = match line[3].split_once(OPERABLE_BODY) {
            Some((description, _)) => description,
            None if next.starts_with(OPERABLE_BODY) => &line[3],
            None => continue,
        };
        let description = description
            .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
            .to_string();

        table.insert(code, description);
    }

    table
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let html = source.read(FILE, URL)?;
    let table = parse(&String::from_utf8(html)?);

    Ok(vec![Dataset {
        file: "cfop.json",
        source: vec![format!(
            "{URL} (CONFAZ, Convênio SINIEF s/nº 1970, consolidated Anexo II, last amended by Ajuste SINIEF 39/25)"
        )],
        note: "Every operable CFOP code in force. The group and subgroup headings are left out.",
        count: table.len(),
        minimum: 600,
        body: Map::from_iter([("data".to_string(), descriptions(&table))]),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::committed_descriptions;

    fn paragraph(text: &str) -> String {
        format!("<p class=\"A5-1TextoAcordo\">{text}</p>\n")
    }

    #[test]
    fn test_parse() {
        let html = [
            paragraph("1.100 - COMPRAS"),
            paragraph("Classificam-se neste grupo as compras."),
            paragraph("1.101&nbsp;-  Compra para\n industrializa&#231;&#227;o. "),
            paragraph("Classificam-se neste código as compras."),
            "<p class=\"A8-3RedacaoAnt\">1.102 - Redação anterior</p>".to_string(),
            paragraph("1.255 – Compra de energia. Classificam-se neste código as compras."),
        ]
        .concat();

        assert_eq!(
            parse(&html).into_iter().collect::<Vec<_>>(),
            [
                (
                    "1101".to_string(),
                    "Compra para industrialização".to_string()
                ),
                ("1255".to_string(), "Compra de energia".to_string()),
            ]
        );
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let committed = committed_descriptions("cfop.json");
        let html: String = committed
            .iter()
            .map(|(code, description)| {
                let (series, code) = code.split_at(1);
                let description = description.replace('&', "&amp;");
                paragraph(&format!("{series}.{code} - {description}.")) + &paragraph(OPERABLE_BODY)
            })
            .collect();

        assert_eq!(parse(&html).into_iter().collect::<Vec<_>>(), committed);
    }
}
