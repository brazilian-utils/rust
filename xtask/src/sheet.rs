//! Reads the worksheets of an `.xlsx` workbook as text.

use crate::Result;
use calamine::{Data, Range, Reader, Xlsx};
use std::io::Cursor;

pub type Rows = Vec<Vec<String>>;

fn to_text(cell: &Data) -> String {
    match cell {
        // A date is given as its serial number: the days since 30/12/1899.
        Data::DateTime(date) => date.as_f64().to_string(),
        cell => cell.to_string(),
    }
}

/// Reads every worksheet, in the order of the tabs, with its name.
pub fn read_sheets(workbook: &[u8]) -> Result<Vec<(String, Rows)>> {
    let mut workbook: Xlsx<_> = Xlsx::new(Cursor::new(workbook))?;
    let mut sheets = Vec::new();

    for name in workbook.sheet_names() {
        let range: Range<Data> = workbook.worksheet_range(&name)?;
        let rows = range
            .rows()
            .map(|row| row.iter().map(to_text).collect())
            .collect();

        sheets.push((name, rows));
    }

    Ok(sheets)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

    /// Builds a workbook of text cells, except for the dates (`2026-01-31`) and for the cells that
    /// start with `=`, which hold the number that follows.
    pub fn write_sheets(sheets: &[(&str, Rows)]) -> Vec<u8> {
        let mut workbook = Workbook::new();
        let date = Format::new().set_num_format("dd/mm/yyyy");

        for (name, rows) in sheets {
            let sheet = workbook.add_worksheet().set_name(*name).unwrap();

            for (row, cells) in rows.iter().enumerate() {
                for (column, cell) in cells.iter().enumerate() {
                    let (row, column) = (row as u32, column as u16);

                    if let Some(number) = cell.strip_prefix('=') {
                        let number: f64 = number.parse().unwrap();
                        sheet.write_number(row, column, number).unwrap();
                    } else if cell.len() == 10 && cell.as_bytes()[4] == b'-' {
                        let value = ExcelDateTime::parse_from_str(cell).unwrap();
                        sheet
                            .write_datetime_with_format(row, column, &value, &date)
                            .unwrap();
                    } else if !cell.is_empty() {
                        sheet.write_string(row, column, cell).unwrap();
                    }
                }
            }
        }

        workbook.save_to_buffer().unwrap()
    }

    /// Turns literals into rows.
    pub fn rows(rows: &[&[&str]]) -> Rows {
        rows.iter()
            .map(|row| row.iter().map(|cell| cell.to_string()).collect())
            .collect()
    }

    #[test]
    fn test_read_sheets() {
        let workbook = write_sheets(&[
            (
                "A",
                rows(&[&["Código", "", "Início"], &["010", "=0", "2026-01-01"]]),
            ),
            ("B", rows(&[&["x"]])),
        ]);

        assert_eq!(
            read_sheets(&workbook).unwrap(),
            vec![
                (
                    "A".to_string(),
                    rows(&[&["Código", "", "Início"], &["010", "0", "46023"]])
                ),
                ("B".to_string(), rows(&[&["x"]])),
            ]
        );
        assert!(read_sheets(b"<html>").is_err());
    }
}
