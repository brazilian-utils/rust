//! The holiday calendar behind [`crate::date_utils`]: the national holidays and the
//! ones of each state, with the years each one is in force.
//!
//! The entries follow the tables of brazilian-utils/javascript (commit 1968daa,
//! `src/get-holidays/constants.ts`), which cite the law behind each of them.

use chrono::{Datelike, Duration, NaiveDate};

/// The years that the calendar covers.
pub(crate) const FIRST_YEAR: i32 = 1900;
pub(crate) const LAST_YEAR: i32 = 2099;

/// How the date of a holiday is found in a year.
enum Rule {
    /// A month and a day.
    Fixed(u32, u32),
    /// A number of days from Easter.
    Easter(i64),
    /// The first Sunday of a month.
    FirstSunday(u32),
    /// The first Sunday from a month and a day on.
    SundayFrom(u32, u32),
    /// A month and a day, moved from a Tuesday to the Monday and from a Thursday to
    /// the Friday.
    Bridged(u32, u32),
}

use Rule::{Bridged, Easter, FirstSunday, Fixed, SundayFrom};

/// A holiday and the years it is in force.
pub(crate) struct Entry {
    pub(crate) name: &'static str,
    pub(crate) holiday_type: &'static str,
    rule: Rule,
    first_year: i32,
    /// Exclusive.
    end_year: i32,
}

fn holiday(name: &'static str, rule: Rule) -> Entry {
    Entry {
        name,
        holiday_type: "state",
        rule,
        first_year: FIRST_YEAR,
        end_year: LAST_YEAR + 1,
    }
}

impl Entry {
    /// The first year in force.
    fn since(self, first_year: i32) -> Self {
        Self { first_year, ..self }
    }

    /// The first year no longer in force.
    fn until(self, end_year: i32) -> Self {
        Self { end_year, ..self }
    }

    fn national(self) -> Self {
        Self {
            holiday_type: "national",
            ..self
        }
    }

    fn optional(self) -> Self {
        Self {
            holiday_type: "optional",
            ..self
        }
    }

    fn religious(self) -> Self {
        Self {
            holiday_type: "religious",
            ..self
        }
    }
}

/// The holidays of a year, in order: the national ones and, given a state, its own.
/// The year must be one that the calendar covers.
pub(crate) fn list(year: i32, state_code: Option<&str>) -> Vec<(NaiveDate, Entry)> {
    let in_force = |entry: Entry| {
        let is_in_force = (entry.first_year..entry.end_year).contains(&year);
        is_in_force.then(|| (resolve(year, &entry.rule), entry))
    };
    let mut holidays: Vec<_> = national_holidays()
        .into_iter()
        .map(Entry::national)
        .chain(election_day(year))
        .chain(movable_holidays())
        .filter_map(in_force)
        .collect();

    for (date, entry) in state_holidays(state_code.unwrap_or(""))
        .into_iter()
        .filter_map(in_force)
    {
        // A state may make a national optional day a holiday of its own.
        let same = holidays
            .iter_mut()
            .find(|(other_date, other)| *other_date == date && other.name == entry.name);
        match same {
            Some(same) => *same = (date, entry),
            None => holidays.push((date, entry)),
        }
    }

    holidays.sort_by_key(|(date, _)| *date);
    holidays
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("the calendar only has valid dates")
}

fn resolve(year: i32, rule: &Rule) -> NaiveDate {
    match *rule {
        Fixed(month, day) => date(year, month, day),
        Easter(offset) => easter(year) + Duration::days(offset),
        FirstSunday(month) => first_sunday_from(date(year, month, 1)),
        SundayFrom(month, day) => first_sunday_from(date(year, month, day)),
        Bridged(month, day) => {
            let date = date(year, month, day);
            match date.weekday() {
                chrono::Weekday::Tue => date - Duration::days(1),
                chrono::Weekday::Thu => date + Duration::days(1),
                _ => date,
            }
        }
    }
}

fn first_sunday_from(date: NaiveDate) -> NaiveDate {
    let days = (7 - date.weekday().num_days_from_sunday()) % 7;
    date + Duration::days(days.into())
}

/// Calculates the date of Easter Sunday for a given year using the Anonymous Gregorian algorithm.
///
/// # Arguments
///
/// * `year` - The year for which to calculate Easter
///
/// # Returns
///
/// The date of Easter Sunday
fn easter(year: i32) -> NaiveDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = ((h + l - 7 * m + 114) % 31) + 1;

    NaiveDate::from_ymd_opt(year, month as u32, day as u32).unwrap()
}

/// The national holidays with a fixed date.
fn national_holidays() -> Vec<Entry> {
    vec![
        holiday("Ano novo", Fixed(1, 1)),
        holiday("Promulgação da Constituição da República", Fixed(2, 24)).until(1931),
        holiday("Tiradentes", Fixed(4, 21)).until(1931),
        holiday("Tiradentes", Fixed(4, 21)).since(1933).until(1949),
        holiday("Tiradentes", Fixed(4, 21)).since(1951),
        holiday("Dia do trabalhador", Fixed(5, 1)).since(1925),
        holiday("Descobrimento do Brasil", Fixed(5, 3)).until(1931),
        holiday("Descobrimento do Brasil", Fixed(5, 3))
            .since(1936)
            .until(1939),
        holiday("Fraternidade dos Brasileiros", Fixed(5, 13)).until(1931),
        holiday(
            "República, Liberdade e Independência dos Povos Americanos",
            Fixed(7, 14),
        )
        .until(1931),
        holiday("Promulgação da Constituição Federal", Fixed(7, 16))
            .since(1936)
            .until(1938),
        holiday("Independência do Brasil", Fixed(9, 7)),
        holiday("Eleições gerais", Fixed(10, 3))
            .since(1955)
            .until(1956),
        holiday("Eleições gerais", Fixed(10, 3))
            .since(1958)
            .until(1959),
        holiday("Eleições (primeiro turno)", Fixed(10, 3))
            .since(1990)
            .until(1991),
        holiday("Eleições (primeiro turno)", Fixed(10, 3))
            .since(1994)
            .until(1995),
        holiday("Descobrimento da América", Fixed(10, 12)).until(1931),
        holiday("Descobrimento da América", Fixed(10, 12))
            .since(1936)
            .until(1938),
        holiday("Nossa Senhora Aparecida", Fixed(10, 12)).since(1980),
        holiday("Finados", Fixed(11, 2)).until(1949),
        holiday("Finados", Fixed(11, 2)).since(2003),
        holiday("Proclamação da República", Fixed(11, 15)),
        holiday("Dia da Consciência Negra", Fixed(11, 20)).since(2024),
        holiday("Natal", Fixed(12, 25)).since(1922),
    ]
}

/// The first round of the elections. Since 1998 the Constitution sets it on the
/// first Sunday of October of the even years; Emenda Constitucional 107/2020 moved
/// the one of 2020.
fn election_day(year: i32) -> Option<Entry> {
    let rule = match year {
        2020 => Fixed(11, 15),
        _ => FirstSunday(10),
    };
    (year >= 1998 && year % 2 == 0).then(|| holiday("Eleições (primeiro turno)", rule).national())
}

/// The days that depend on Easter.
fn movable_holidays() -> Vec<Entry> {
    vec![
        holiday("Carnaval (segunda-feira)", Easter(-48)).optional(),
        holiday("Carnaval (terça-feira)", Easter(-47)).optional(),
        holiday("Sexta-feira Santa", Easter(-2)).national(),
        holiday("Páscoa", Easter(0)).religious(),
        holiday("Corpus Christi", Easter(60)).optional(),
    ]
}

/// The holidays of a state.
fn state_holidays(state_code: &str) -> Vec<Entry> {
    match state_code {
        "AC" => vec![
            holiday("Dia do Católico", Fixed(1, 20)).since(2017),
            holiday("Dia do Evangélico", Fixed(1, 23)).since(2005),
            holiday("Dia Internacional da Mulher", Fixed(3, 8)).since(2002),
            holiday("Aniversário do Acre", Fixed(6, 15)).since(1965),
            holiday("Dia da Amazônia", Fixed(9, 5)).since(1969),
            holiday("Assinatura do Tratado de Petrópolis", Fixed(11, 17)).since(1966),
        ],
        "AL" => vec![
            holiday("São João", Fixed(6, 24)).since(1994),
            holiday("São Pedro", Fixed(6, 29)).since(1994),
            holiday("Dia da Consciência Negra", Fixed(11, 20))
                .since(1995)
                .until(2024),
            holiday("Emancipação Política de Alagoas", Fixed(9, 16)).since(2011),
            holiday("Dia Estadual do Evangélico", Bridged(11, 30)).since(2014),
        ],
        "AP" => vec![
            holiday("Dia de São José", Fixed(3, 19)).since(2003),
            holiday("Dia de Cabralzinho", Fixed(5, 15)).since(2018),
            holiday("Criação do Território Federal do Amapá", Fixed(9, 13)).since(1992),
            holiday("Dia Estadual da Consciência Negra", Fixed(11, 20))
                .since(2008)
                .until(2024),
        ],
        "AM" => vec![
            holiday("Elevação do Amazonas à categoria de Província", Fixed(9, 5)).since(1978),
            holiday("Dia da Consciência Negra", Fixed(11, 20))
                .since(2010)
                .until(2024),
            holiday("Nossa Senhora da Conceição", Fixed(12, 8))
                .since(1999)
                .optional(),
        ],
        "BA" => vec![holiday("Independência da Bahia", Fixed(7, 2)).since(1990)],
        "CE" => vec![holiday("Abolição da Escravidão no Ceará", Fixed(3, 25)).since(2012)],
        "DF" => vec![
            holiday("Fundação de Brasília", Fixed(4, 21)).since(1990),
            holiday("Corpus Christi", Easter(60)).since(1990),
            holiday("Dia do Evangélico", Fixed(11, 30)).since(1996),
        ],
        "ES" => vec![holiday("Nossa Senhora da Penha", Easter(8)).since(2020)],
        "GO" => vec![
            holiday("Fundação da Cidade de Goiás", Fixed(7, 26)).since(1986),
            holiday("Lançamento da Pedra Fundamental de Goiânia", Fixed(10, 24)).since(1986),
            holiday("Dia do Servidor Público", Fixed(10, 28)).since(1986),
            holiday("Finados", Fixed(11, 2)).since(1986).until(2003),
        ],
        "MA" => vec![
            holiday("Adesão do Maranhão à Independência", Fixed(7, 28)).since(1965),
            holiday("Corpus Christi", Easter(60)).since(2024),
            holiday("Dia Internacional da Mulher", Fixed(3, 8)).since(2027),
        ],
        "MT" => vec![holiday("Dia da Consciência Negra", Fixed(11, 20))
            .since(2003)
            .until(2024)],
        "MS" => vec![holiday("Criação do Estado de Mato Grosso do Sul", Fixed(10, 11)).since(1980)],
        "PA" => vec![holiday("Adesão do Pará à Independência", Fixed(8, 15)).since(1997)],
        "PB" => vec![
            holiday("Data Magna do Estado da Paraíba", Fixed(8, 5)).since(2016),
            holiday("Fundação da Paraíba", Fixed(8, 5))
                .since(1968)
                .until(2016),
            holiday("Morte de João Pessoa", Fixed(7, 26))
                .since(1968)
                .until(2016),
        ],
        "PE" => vec![
            holiday("Revolução Pernambucana", Fixed(3, 6))
                .since(2008)
                .until(2010)
                .optional(),
            holiday("Revolução Pernambucana", FirstSunday(3))
                .since(2010)
                .until(2018),
            holiday("Revolução Pernambucana", Fixed(3, 6)).since(2018),
        ],
        "PI" => vec![holiday("Dia do Piauí", Fixed(10, 19)).since(1937)],
        "PR" => vec![holiday("Emancipação Política do Paraná", Fixed(12, 19))
            .since(1963)
            .until(2014)],
        "RJ" => vec![
            holiday("Carnaval (terça-feira)", Easter(-47)).since(2009),
            holiday("São Jorge", Fixed(4, 23)).since(2008),
            holiday("Corpus Christi", Easter(60)).since(2026),
            holiday("Dia da Consciência Negra", Fixed(11, 20))
                .since(2002)
                .until(2024),
        ],
        "RN" => vec![holiday("Mártires de Cunhaú e Uruaçu", Fixed(10, 3)).since(2007)],
        "RS" => vec![holiday("Revolução Farroupilha", Fixed(9, 20)).since(1995)],
        "RO" => vec![holiday("Criação do Estado de Rondônia", Fixed(1, 4)).since(1983)],
        "RR" => vec![holiday("Criação do Estado de Roraima", Fixed(10, 5)).since(1992)],
        "SC" => vec![
            holiday("Dia do Estado de Santa Catarina", Fixed(8, 11))
                .since(2004)
                .until(2005),
            holiday("Dia do Estado de Santa Catarina", SundayFrom(8, 11)).since(2005),
            holiday("Dia de Santa Catarina de Alexandria", Fixed(11, 25))
                .since(1997)
                .until(1999),
            holiday("Dia de Santa Catarina de Alexandria", SundayFrom(11, 25)).since(1999),
        ],
        "SP" => vec![
            holiday("Revolução Constitucionalista", Fixed(7, 9)).since(1997),
            holiday("Dia da Consciência Negra", Fixed(11, 20))
                .since(2023)
                .until(2024),
        ],
        "SE" => vec![
            holiday("Independência de Sergipe", Fixed(7, 8)).since(1990),
            holiday(
                "Comemoração Popular da Independência de Sergipe",
                Fixed(10, 24),
            )
            .since(1989)
            .until(2000),
        ],
        "TO" => vec![
            holiday("Autonomia do Estado do Tocantins", Fixed(3, 18))
                .since(1998)
                .until(2009),
            holiday(
                "Padroeira do Estado (Nossa Senhora da Natividade)",
                Fixed(9, 8),
            )
            .since(1994),
            holiday("Criação do Estado do Tocantins", Fixed(10, 5)).since(1990),
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_easter() {
        // Easter 2024 - March 31
        assert_eq!(easter(2024), NaiveDate::from_ymd_opt(2024, 3, 31).unwrap());

        // Easter 2023 - April 9
        assert_eq!(easter(2023), NaiveDate::from_ymd_opt(2023, 4, 9).unwrap());

        // Easter 2025 - April 20
        assert_eq!(easter(2025), NaiveDate::from_ymd_opt(2025, 4, 20).unwrap());
    }
}
