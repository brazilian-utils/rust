//! `legalNature.json`: the Tabela de Natureza Jurídica 2021, from the CONCLA (IBGE).

use crate::dataset::Dataset;
use crate::markup::{collapse, regex};
use crate::source::Source;
use crate::Result;
use flate2::read::ZlibDecoder;
use regex::Captures;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::Read;

const FILE: &str = "CONCLA-TNJ2021-EstruturaDetalhada.pdf";
const URL: &str =
    "https://concla.ibge.gov.br/images/concla/documentacao/CONCLA-TNJ2021-EstruturaDetalhada.pdf";
const CORRESPONDENCE_URL: &str =
    "https://concla.ibge.gov.br/classificacoes/correspondencias/natureza-juridica.html";

/// The table has exactly this many codes. Another number means that the PDF was not read whole.
const EXPECTED_CODES: usize = 92;

/// The headings of the table, by the first digit of the code.
const CATEGORIES: [&str; 5] = [
    "Administração Pública",
    "Entidades Empresariais",
    "Entidades sem Fins Lucrativos",
    "Pessoas Físicas",
    "Organizações Internacionais e Outras Instituições Extraterritoriais",
];

/// The codes that a revision of the table retired and the code that took their place, copied by
/// hand from the spreadsheets at `CORRESPONDENCE_URL`.
const RETIRED: [(&str, &str, Option<&str>); 8] = [
    (
        "2076",
        "Sociedade Empresária em Nome Coletivo",
        Some("2070"),
    ),
    (
        "2100",
        "Sociedade Mercantil de Capital e Indústria (extinta pelo NCC/2002)",
        None,
    ),
    ("2208", "Entidade Binacional Itaipu", Some("2275")),
    ("3042", "Organização Social", Some("3069")),
    (
        "3050",
        "Organização da Sociedade Civil de Interesse Público (Oscip)",
        None,
    ),
    (
        "3093",
        "Unidade Executora (Programa Dinheiro Direto na Escola)",
        Some("3999"),
    ),
    ("3123", "Partido Político", None),
    (
        "5002",
        "Organização Internacional e Outras Instituições Extraterritoriais",
        Some("5010"),
    ),
];

/// An accent that the PDF misses.
const TYPO: (&str, &str) = (
    "Frente Plebiscitária ou Referendaria",
    "Frente Plebiscitária ou Referendária",
);

fn find(content: &[u8], text: &[u8], from: usize) -> Option<usize> {
    let position = content.get(from..)?;
    position
        .windows(text.len())
        .position(|window| window == text)
        .map(|index| from + index)
}

/// The compressed streams of the PDF. The ones with other encodings (fonts, images) are left out.
fn inflate_streams(pdf: &[u8]) -> Vec<String> {
    let mut streams = Vec::new();
    let mut cursor = 0;

    while let Some(start) = find(pdf, b"stream", cursor) {
        let mut start = start + b"stream".len();
        start += usize::from(pdf.get(start) == Some(&b'\r'));
        start += usize::from(pdf.get(start) == Some(&b'\n'));

        let Some(end) = find(pdf, b"endstream", start) else {
            break;
        };
        let mut content = Vec::new();

        if ZlibDecoder::new(&pdf[start..end])
            .read_to_end(&mut content)
            .is_ok()
        {
            streams.push(content.into_iter().map(char::from).collect());
        }

        cursor = end + b"endstream".len();
    }

    streams
}

fn unescape(text: &str) -> String {
    regex(r"(?s)\\([0-7]{1,3})|\\(.)")
        .replace_all(text, |escape: &Captures| match escape.get(1) {
            Some(octal) => u32::from_str_radix(octal.as_str(), 8)
                .ok()
                .and_then(char::from_u32)
                .map_or_else(String::new, String::from),
            None => match &escape[2] {
                "n" => "\n".to_string(),
                "r" => "\r".to_string(),
                "t" => "\t".to_string(),
                character => character.to_string(),
            },
        })
        .into_owned()
}

/// The text of one block, from the operators `TJ` (an array of strings) and `Tj` (one string).
fn read_block(block: &str) -> String {
    let arrays = regex(r"(?s)\[((?:[^\[\]\\]|\\.)*)\]\s*TJ");
    let string = regex(r"(?s)\(((?:[^()\\]|\\.)*)\)");
    let single = regex(r"(?s)\(((?:[^()\\]|\\.)*)\)\s*Tj");

    let in_arrays = arrays
        .captures_iter(block)
        .flat_map(|array| string.captures_iter(array.get(1).expect("a group").as_str()));

    in_arrays
        .chain(single.captures_iter(block))
        .map(|text| unescape(&text[1]))
        .collect()
}

/// The lines of the page, from top to bottom, putting together the blocks at the same height.
fn read_lines(stream: &str) -> Vec<String> {
    let block = regex(r"(?s)BT(.*?)ET");
    let matrix = regex(r"([-\d.]+)\s+([-\d.]+)\s+Tm");
    // By the height in tenths, and then by the horizontal position.
    let mut rows: BTreeMap<i64, Vec<(f64, String)>> = BTreeMap::new();

    for block in block.captures_iter(stream) {
        let Some(position) = matrix.captures_iter(&block[1]).last() else {
            continue;
        };
        let (Ok(x), Ok(y)) = (position[1].parse::<f64>(), position[2].parse::<f64>()) else {
            continue;
        };
        let text = read_block(&block[1]);

        if !text.is_empty() {
            rows.entry((y * 10.0).round() as i64)
                .or_default()
                .push((x, text));
        }
    }

    rows.into_values()
        .rev()
        .map(|mut row| {
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            row.into_iter().map(|(_, text)| text).collect()
        })
        .collect()
}

fn parse(pdf: &[u8]) -> BTreeMap<String, String> {
    let code_line = regex(r"^\s*(\d{3})-(\d)\s*-\s*(.+?)\s*$");
    let mut table = BTreeMap::new();

    for line in inflate_streams(pdf).iter().flat_map(|s| read_lines(s)) {
        if let Some(line) = code_line.captures(&line) {
            let description = collapse(&line[3]).replace(TYPO.0, TYPO.1);
            table.insert(format!("{}{}", &line[1], &line[2]), description);
        }
    }

    table
}

fn entry(code: &str, description: &str) -> Result<Value> {
    let category = code[..1]
        .parse::<usize>()?
        .checked_sub(1)
        .and_then(|index| CATEGORIES.get(index))
        .ok_or_else(|| format!("{FILE} has {code}, of an unknown category"))?;

    Ok(json!({
        "code": code,
        "description": description,
        "category": { "code": &code[..1], "description": category },
    }))
}

fn build(table: &BTreeMap<String, String>) -> Result<Map<String, Value>> {
    if table.len() != EXPECTED_CODES {
        return Err(format!("{FILE} gave {} codes, not {EXPECTED_CODES}", table.len()).into());
    }

    let mut data = Vec::new();
    for (code, description) in table {
        let mut entry = entry(code, description)?;
        entry["legacy"] = json!(false);
        data.push(entry);
    }

    let mut retired = Vec::new();
    for (code, description, current) in RETIRED {
        if current.is_some_and(|current| !table.contains_key(current)) {
            return Err(format!("{code} was replaced by {current:?}, which is not there").into());
        }
        let mut entry = entry(code, description)?;
        entry["legacy"] = json!(true);
        entry["currentCode"] = json!(current);
        retired.push(entry);
    }

    Ok(Map::from_iter([
        ("data".to_string(), json!(data)),
        ("retired".to_string(), json!(retired)),
    ]))
}

pub fn generate(source: &Source) -> Result<Vec<Dataset>> {
    let table = parse(&source.read(FILE, URL)?);

    Ok(vec![Dataset {
        file: "legalNature.json",
        source: vec![
            format!("{URL} (IBGE/CONCLA, Tabela de Natureza Jurídica 2021)"),
            format!("{CORRESPONDENCE_URL} (IBGE/CONCLA, codes retired by each revision)"),
        ],
        note: "The codes in force are in \"data\". The ones that past revisions retired, which \
               old records still have, are in \"retired\", with the code that took their place.",
        count: table.len(),
        minimum: EXPECTED_CODES,
        body: build(&table)?,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::tests::{committed, committed_descriptions};
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;

    /// Builds a PDF with one page. The text goes out in Latin-1, as in the official file.
    fn pdf(page: &str) -> Vec<u8> {
        let page: Vec<u8> = page.chars().map(|c| u8::try_from(c).unwrap()).collect();
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&page).unwrap();

        let mut pdf = b"%PDF-1.5\nstream\r\nnot compressed\r\nendstream\nstream\r\n".to_vec();
        pdf.extend(encoder.finish().unwrap());
        pdf.extend(b"\r\nendstream\n");
        pdf
    }

    #[test]
    fn test_parse() {
        let page = "BT 1 0 0 1 50 700 Tm (1. Administra\\347\\343o P\\372blica) Tj ET\n\
                    BT 1 0 0 1 90 680.04 Tm [(- \u{d3}rg\u{e3}o )-3(\\(Federal\\))] TJ ET\n\
                    BT 1 0 0 1 50 680 Tm (101-5 ) Tj ET\n\
                    BT 1 0 0 1 50 660 Tm (329-8 - Frente  Plebiscit\u{e1}ria ou Referendaria) Tj ET";

        assert_eq!(
            parse(&pdf(page)).into_iter().collect::<Vec<_>>(),
            [
                ("1015".to_string(), "Órgão (Federal)".to_string()),
                (
                    "3298".to_string(),
                    "Frente Plebiscitária ou Referendária".to_string()
                ),
            ]
        );
    }

    #[test]
    fn test_unexpected_files_are_rejected() {
        assert!(build(&parse(b"<html></html>")).is_err());
        assert!(build(&parse(&pdf("BT 1 0 0 1 5 7 Tm (101-5 - A) Tj ET"))).is_err());
    }

    #[test]
    fn test_parse_gives_the_committed_table_back() {
        let page: String = committed_descriptions("legalNature.json")
            .iter()
            .enumerate()
            .map(|(index, (code, description))| {
                let description = description.replace('(', "\\(").replace(')', "\\)");
                let (start, end) = code.split_at(3);
                let y = 9000 - index;
                format!("BT 1 0 0 1 50 {y} Tm ({start}-{end} - {description}) Tj ET\n")
            })
            .collect();
        let body = build(&parse(&pdf(&page))).unwrap();

        assert_eq!(body["data"], committed("legalNature.json", "data"));
        assert_eq!(body["retired"], committed("legalNature.json", "retired"));
    }
}
