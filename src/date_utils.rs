use crate::currency::number_to_words;
use crate::mask;
use crate::{holidays, state};
/// Date utilities for Brazilian dates.
use chrono::{Datelike, NaiveDate, Weekday};

/// Get the month name in Brazilian Portuguese.
///
/// # Arguments
///
/// * `month` - The month number (1-12)
///
/// # Returns
///
/// The month name in Portuguese.
fn get_month_name(month: u32) -> &'static str {
    match month {
        1 => "janeiro",
        2 => "fevereiro",
        3 => "março",
        4 => "abril",
        5 => "maio",
        6 => "junho",
        7 => "julho",
        8 => "agosto",
        9 => "setembro",
        10 => "outubro",
        11 => "novembro",
        12 => "dezembro",
        _ => "",
    }
}

/// Converts a date string in Brazilian format (dd/mm/yyyy) to its textual representation.
///
/// This function takes a date as a string in the format dd/mm/yyyy and converts it
/// to a string with the date written out in Brazilian Portuguese, including the full
/// month name and the year.
///
/// # Arguments
///
/// * `date` - The date to be converted into text. Expected format: dd/mm/yyyy.
///
/// # Returns
///
/// A string with the date written out in Brazilian Portuguese, or None if the date is invalid.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::convert_date_to_text;
///
/// assert_eq!(
///     convert_date_to_text("01/01/2024"),
///     Some("Primeiro de janeiro de dois mil e vinte e quatro".to_string())
/// );
/// assert_eq!(
///     convert_date_to_text("15/08/1990"),
///     Some("Quinze de agosto de mil novecentos e noventa".to_string())
/// );
/// assert_eq!(convert_date_to_text("invalid"), None);
/// ```
#[deprecated(note = "use `convert_to_words`")]
pub fn convert_date_to_text(date: &str) -> Option<String> {
    // Check format with regex
    let parts: Vec<&str> = date.split('/').collect();
    if parts.len() != 3 {
        return None;
    }

    let day: u32 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let year: i32 = parts[2].parse().ok()?;

    // Validate the date
    NaiveDate::from_ymd_opt(year, month, day)?;

    // Convert day to text
    let day_str = if day == 1 {
        "Primeiro".to_string()
    } else {
        let mut text = number_to_words(day as i64);
        // Capitalize first letter
        if let Some(first_char) = text.chars().next() {
            text = first_char.to_uppercase().to_string() + &text[first_char.len_utf8()..];
        }
        text
    };

    let month_name = get_month_name(month);
    let year_str = number_to_words(year as i64);

    Some(format!("{} de {} de {}", day_str, month_name, year_str))
}

/// Parameters for [`is_holiday`].
#[derive(Debug, Clone, Default)]
pub struct IsHolidayParams {
    /// The date to check. Without it, `is_holiday` returns `false`.
    pub date: Option<NaiveDate>,
    /// The state abbreviation (UF) whose holidays also count, ignoring case and
    /// surrounding whitespace. An unknown code makes `is_holiday` return `false`;
    /// omitted, only the national holidays count.
    pub uf: Option<String>,
}

/// Checks if the given date is a holiday in Brazil: one of the dates that
/// [`get_holidays`] or, given a state, [`get_holidays_by_state`] lists.
///
/// The optional days (Carnaval and Corpus Christi), Easter Sunday and the election days
/// count. The method does not handle municipal holidays.
///
/// # Returns
///
/// `true` if the date is a holiday; `false` if it is not, without a date, for a
/// state that does not exist and for a year outside 1900 to 2099.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::{is_holiday, IsHolidayParams};
/// use chrono::NaiveDate;
///
/// let check = |year, month, day, uf: Option<&str>| {
///     is_holiday(Some(IsHolidayParams {
///         date: NaiveDate::from_ymd_opt(year, month, day),
///         uf: uf.map(String::from),
///     }))
/// };
///
/// assert!(check(2024, 1, 1, None)); // Ano novo
/// assert!(!check(2024, 1, 2, None));
/// assert!(check(2024, 7, 2, Some("BA"))); // Independência da Bahia
/// assert!(!check(2024, 1, 1, Some("XX"))); // no such state
/// ```
pub fn is_holiday(options: Option<IsHolidayParams>) -> bool {
    let options = options.unwrap_or_default();
    let date = match options.date {
        Some(date) => date,
        None => return false,
    };

    list_holidays(date.year(), options.uf.as_deref())
        .iter()
        .any(|holiday| holiday.date == date)
}

/// A single Brazilian holiday, as returned by [`get_holidays`].
#[derive(Debug, Clone, PartialEq)]
pub struct Holiday {
    /// The holiday's name, in Brazilian Portuguese.
    pub name: String,
    /// The calendar date of the holiday for the requested year.
    pub date: NaiveDate,
    /// One of `"national"`, `"state"`, `"optional"` or `"religious"`.
    pub holiday_type: String,
}

/// Returns the national Brazilian holidays of a year, sorted by date.
///
/// This includes the fixed national holidays that the law had in that year, Good
/// Friday and the first round of the elections (`"national"`), Easter Sunday
/// (`"religious"`) and Carnaval and Corpus Christi (`"optional"`). For the holidays of
/// a state see [`get_holidays_by_state`].
///
/// # Arguments
///
/// * `year` - The year to list holidays for.
///
/// # Returns
///
/// The year's holidays sorted by date, or an empty list when `year` is
/// outside 1900 to 2099.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::get_holidays;
///
/// let holidays = get_holidays(2024);
/// assert!(holidays.iter().any(|h| h.name == "Ano novo"));
/// assert!(get_holidays(1800).is_empty());
/// ```
pub fn get_holidays(year: i32) -> Vec<Holiday> {
    list_holidays(year, None)
}

/// Returns the holidays of a year in a state: the national ones and the ones that the
/// state declares, in date order.
///
/// The match of the state code ignores case and surrounding whitespace. Returns an
/// empty list for a code that is not of a state and for a year outside 1900-2099.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::get_holidays_by_state;
///
/// let holidays = get_holidays_by_state(2024, "SP");
/// let state = holidays.iter().find(|h| h.holiday_type == "state").unwrap();
/// assert_eq!(state.name, "Revolução Constitucionalista");
/// assert_eq!(state.date.to_string(), "2024-07-09");
///
/// assert!(get_holidays_by_state(2024, "XX").is_empty());
/// ```
pub fn get_holidays_by_state(year: i32, state_code: &str) -> Vec<Holiday> {
    list_holidays(year, Some(state_code))
}

fn list_holidays(year: i32, state_code: Option<&str>) -> Vec<Holiday> {
    let state_code = match state_code.map(read_state_code) {
        Some(None) => return Vec::new(),
        state_code => state_code.flatten(),
    };
    if !is_supported_year(year) {
        return Vec::new();
    }

    holidays::list(year, state_code.as_deref())
        .into_iter()
        .map(|(date, entry)| Holiday {
            name: entry.name.to_string(),
            date,
            holiday_type: entry.holiday_type.to_string(),
        })
        .collect()
}

fn is_supported_year(year: i32) -> bool {
    (holidays::FIRST_YEAR..=holidays::LAST_YEAR).contains(&year)
}

/// The code of a state in its canonical form, or `None` when there is no such state.
fn read_state_code(value: &str) -> Option<String> {
    let state_code = mask::trim(value).to_uppercase();
    state::get_name_by_code(&state_code).map(|_| state_code)
}

/// Options shared by the business-day functions.
#[derive(Debug, Clone, Default)]
pub struct BusinessDayOptions {
    /// Whether Carnaval and Corpus Christi also count as non-business days.
    /// Defaults to `true`.
    pub include_optional: Option<bool>,
    /// A state abbreviation (UF) whose state holidays also count, ignoring case and
    /// surrounding whitespace. An unknown code is an error: the functions return `None`,
    /// and `is_business_day` returns `false`.
    pub uf: Option<String>,
    /// Whether Saturday is a business day. Defaults to `false`.
    pub include_saturday: Option<bool>,
}

/// The options of a call, read once for every day it looks at.
struct BusinessDayRules {
    include_optional: bool,
    include_saturday: bool,
    state_code: Option<String>,
    /// The year whose holidays are in `holidays`.
    year: i32,
    holidays: Vec<NaiveDate>,
}

impl BusinessDayRules {
    /// Gives `None` when the state does not exist.
    fn new(options: Option<BusinessDayOptions>) -> Option<Self> {
        let options = options.unwrap_or_default();
        let state_code = match options.uf {
            Some(uf) => Some(read_state_code(&uf)?),
            None => None,
        };
        Some(Self {
            include_optional: options.include_optional.unwrap_or(true),
            include_saturday: options.include_saturday.unwrap_or(false),
            state_code,
            year: 0,
            holidays: Vec::new(),
        })
    }

    fn is_business_day(&mut self, date: NaiveDate) -> bool {
        if !is_supported_year(date.year()) {
            return false;
        }

        let is_day_off = match date.weekday() {
            Weekday::Sun => true,
            Weekday::Sat => !self.include_saturday,
            _ => false,
        };
        if is_day_off {
            return false;
        }

        if self.year != date.year() {
            self.year = date.year();
            self.holidays = holidays::list(self.year, self.state_code.as_deref())
                .into_iter()
                .filter(|(_, entry)| self.include_optional || entry.holiday_type != "optional")
                .map(|(date, _)| date)
                .collect();
        }
        !self.holidays.contains(&date)
    }
}

/// Checks whether a date is a Brazilian business day (dia útil): not a
/// Saturday, a Sunday or a holiday.
///
/// # Arguments
///
/// * `value` - The date to check.
/// * `options` - Optionally excludes the optional holidays from the check
///   and/or adds a state's holidays; see [`BusinessDayOptions`].
///
/// # Returns
///
/// `true` when `value` is a business day, `false` otherwise (including when
/// its year is outside 1900 to 2099 and when the state does not exist).
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::is_business_day;
/// use chrono::NaiveDate;
///
/// assert!(is_business_day(NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(), None));
/// assert!(!is_business_day(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(), None)); // holiday
/// assert!(!is_business_day(NaiveDate::from_ymd_opt(2024, 1, 6).unwrap(), None)); // Saturday
/// ```
pub fn is_business_day(value: NaiveDate, options: Option<BusinessDayOptions>) -> bool {
    BusinessDayRules::new(options).is_some_and(|mut rules| rules.is_business_day(value))
}

/// Adds a number of Brazilian business days to a date.
///
/// # Arguments
///
/// * `date` - The starting date.
/// * `amount` - The number of business days to add; negative walks backwards,
///   `0` returns `date` unchanged (even when it is not itself a business day).
/// * `options` - See [`BusinessDayOptions`].
///
/// # Returns
///
/// The resulting date, or `None` if `date` or the result falls outside the
/// years 1900 to 2099.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::add_business_days;
/// use chrono::NaiveDate;
///
/// let start = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(); // holiday (Monday)
/// let result = add_business_days(start, 1, None);
/// assert_eq!(result, NaiveDate::from_ymd_opt(2024, 1, 2));
/// ```
pub fn add_business_days(
    date: NaiveDate,
    amount: i64,
    options: Option<BusinessDayOptions>,
) -> Option<NaiveDate> {
    let mut rules = BusinessDayRules::new(options)?;
    if !is_supported_year(date.year()) {
        return None;
    }

    let step = chrono::Duration::days(amount.signum());
    let mut remaining = amount.unsigned_abs();
    let mut current = date;

    while remaining > 0 {
        current += step;
        if !is_supported_year(current.year()) {
            return None;
        }
        if rules.is_business_day(current) {
            remaining -= 1;
        }
    }

    Some(current)
}

/// Subtracts a number of Brazilian business days from a date.
///
/// Equivalent to [`add_business_days`] with the opposite `amount`.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::sub_business_days;
/// use chrono::NaiveDate;
///
/// let start = NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
/// let result = sub_business_days(start, 1, None);
/// assert_eq!(result, NaiveDate::from_ymd_opt(2023, 12, 29));
/// ```
pub fn sub_business_days(
    date: NaiveDate,
    amount: i64,
    options: Option<BusinessDayOptions>,
) -> Option<NaiveDate> {
    add_business_days(date, amount.checked_neg()?, options)
}

/// Counts the Brazilian business days between two dates.
///
/// Counts `earlier_date` when it is a business day, and every business day
/// strictly between the two; `later_date` is never counted. Negative when
/// `later_date` is before `earlier_date`; `0` on the same calendar day.
///
/// # Arguments
///
/// * `later_date` - The later of the two dates (by convention).
/// * `earlier_date` - The earlier of the two dates (by convention).
/// * `options` - See [`BusinessDayOptions`].
///
/// # Returns
///
/// The signed count of business days, or `None` when either date is outside
/// the years 1900 to 2099.
pub fn difference_in_business_days(
    later_date: NaiveDate,
    earlier_date: NaiveDate,
    options: Option<BusinessDayOptions>,
) -> Option<i64> {
    let mut rules = BusinessDayRules::new(options)?;
    if !is_supported_year(later_date.year()) || !is_supported_year(earlier_date.year()) {
        return None;
    }

    // Counts `earlier_date` and not `later_date`, in either order.
    let step = (later_date - earlier_date).num_days().signum();
    let mut count = 0;
    let mut current = earlier_date;

    while current != later_date {
        if rules.is_business_day(current) {
            count += step;
        }
        current += chrono::Duration::days(step);
    }

    Some(count)
}

/// Writes a date in Brazilian Portuguese words ("por extenso"), all lower
/// case, e.g. `"primeiro de janeiro de dois mil e vinte e quatro"`.
///
/// Unlike [`convert_date_to_text`], this accepts both the `dd/mm/yyyy` and
/// the ISO `yyyy-mm-dd` formats, with every zero in place, and returns an empty string (never `None`)
/// for invalid input, matching the contract's reference implementation.
///
/// # Arguments
///
/// * `value` - The date to convert, as `dd/mm/yyyy` or `yyyy-mm-dd`.
///
/// # Returns
///
/// The date written out in lower-case Brazilian Portuguese, or `""` if
/// `value` is not a valid date in one of the two accepted formats.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::convert_to_words;
///
/// assert_eq!(convert_to_words("01/01/2024"), "primeiro de janeiro de dois mil e vinte e quatro");
/// assert_eq!(convert_to_words("2024-12-25"), "vinte e cinco de dezembro de dois mil e vinte e quatro");
/// assert_eq!(convert_to_words("31/04/2024"), "");
/// assert_eq!(convert_to_words("not a date"), "");
/// ```
pub fn convert_to_words(value: &str) -> String {
    convert_to_words_with_options(value, None)
}

/// Options of [`convert_to_words_with_options`].
#[derive(Debug, Clone, Default)]
pub struct ConvertDateToWordsOptions {
    /// `"full"` (the default) writes the day and the year in words; `"month"`
    /// writes only the month in words.
    pub style: Option<String>,
    /// Starts with the day of the week. Default: `false`.
    pub weekday: Option<bool>,
}

/// Writes a date in Brazilian Portuguese words like [`convert_to_words`], with
/// options.
///
/// Here a date must have two digits in the day and in the month and four in the
/// year.
///
/// # Examples
///
/// ```
/// use brazilian_utils::date_utils::{
///     convert_to_words_with_options, ConvertDateToWordsOptions,
/// };
///
/// let options = ConvertDateToWordsOptions {
///     style: Some("month".to_string()),
///     weekday: Some(true),
/// };
/// assert_eq!(
///     convert_to_words_with_options("01/01/2024", Some(options)),
///     "segunda-feira, 1º de janeiro de 2024"
/// );
/// ```
pub fn convert_to_words_with_options(
    value: &str,
    options: Option<ConvertDateToWordsOptions>,
) -> String {
    let options = options.unwrap_or_default();
    let date = match parse_fixed_width_date(value) {
        Some(date) => date,
        None => return String::new(),
    };

    let is_month_style = options.style.as_deref() == Some("month");
    let day = match (date.day(), is_month_style) {
        (1, true) => "1º".to_string(),
        (1, false) => "primeiro".to_string(),
        (day, true) => day.to_string(),
        (day, false) => number_to_words(day.into()),
    };
    let year = if is_month_style {
        date.year().to_string()
    } else {
        number_to_words(date.year().into())
    };
    let words = format!("{} de {} de {}", day, get_month_name(date.month()), year);

    if options.weekday.unwrap_or(false) {
        format!("{}, {}", get_weekday_name(date.weekday()), words)
    } else {
        words
    }
}

/// Reads `dd/mm/yyyy` or `yyyy-mm-dd`, from the year 1 on.
fn parse_fixed_width_date(value: &str) -> Option<NaiveDate> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 {
        return None;
    }
    let (separator, positions, day, month, year) = if bytes[2] == b'/' {
        (b'/', [2, 5], 0..2, 3..5, 6..10)
    } else {
        (b'-', [4, 7], 8..10, 5..7, 0..4)
    };
    let has_layout = bytes.iter().enumerate().all(|(i, b)| {
        if positions.contains(&i) {
            *b == separator
        } else {
            b.is_ascii_digit()
        }
    });
    if !has_layout {
        return None;
    }

    let year: i32 = value[year].parse().ok()?;
    if year < 1 {
        return None;
    }
    NaiveDate::from_ymd_opt(year, value[month].parse().ok()?, value[day].parse().ok()?)
}

/// Returns the name of a day of the week in Brazilian Portuguese.
fn get_weekday_name(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "segunda-feira",
        Weekday::Tue => "terça-feira",
        Weekday::Wed => "quarta-feira",
        Weekday::Thu => "quinta-feira",
        Weekday::Fri => "sexta-feira",
        Weekday::Sat => "sábado",
        Weekday::Sun => "domingo",
    }
}

#[cfg(test)]
#[allow(deprecated)] // the old names still work
mod tests {
    use super::*;

    fn h(date: NaiveDate, uf: Option<&str>) -> bool {
        is_holiday(Some(IsHolidayParams {
            date: Some(date),
            uf: uf.map(|s| s.to_string()),
        }))
    }

    #[test]
    fn test_convert_date_to_text_basic() {
        assert_eq!(
            convert_date_to_text("01/01/2024"),
            Some("Primeiro de janeiro de dois mil e vinte e quatro".to_string())
        );
        assert_eq!(
            convert_date_to_text("15/08/1990"),
            Some("Quinze de agosto de mil novecentos e noventa".to_string())
        );
        assert_eq!(
            convert_date_to_text("25/12/2000"),
            Some("Vinte e cinco de dezembro de dois mil".to_string())
        );
    }

    #[test]
    fn test_convert_date_to_text_invalid() {
        assert_eq!(convert_date_to_text("invalid"), None);
        assert_eq!(convert_date_to_text("32/01/2024"), None);
        assert_eq!(convert_date_to_text("01/13/2024"), None);
        assert_eq!(convert_date_to_text("29/02/2023"), None); // Not a leap year
    }

    fn d(value: &str) -> NaiveDate {
        value.parse().unwrap()
    }

    #[test]
    fn test_is_holiday_national() {
        for date in [
            "2024-01-01", // Ano novo
            "2024-03-29", // Sexta-feira Santa
            "2023-04-07",
            "2024-09-07", // Independência
            "2024-02-13", // Carnaval, an optional day
            "2024-03-31", // Páscoa
            "2024-10-06", // Eleições
            "2024-12-25", // Natal
        ] {
            assert!(h(d(date), None), "{date}");
        }
        assert!(!h(d("2024-01-02"), None));
        assert!(!h(d("2100-01-01"), None)); // outside 1900-2099
        assert!(!h(d("1899-12-25"), None));
        assert!(!is_holiday(None)); // no date
    }

    #[test]
    fn test_is_holiday_black_awareness_day_national() {
        // Lei 14.759/2023: Black Awareness Day (Nov 20) became a national
        // holiday starting in 2024.
        assert!(h(d("2024-11-20"), None));
        assert!(h(d("2025-11-20"), None));

        // Before the law, it was not a national holiday (only in specific states).
        assert!(!h(d("2023-11-20"), None));
        assert!(h(d("2023-11-20"), Some("RJ")));
    }

    #[test]
    fn test_is_holiday_state() {
        // Bahia Independence Day
        assert!(h(d("2024-07-02"), Some("BA")));
        assert!(h(d("2024-07-02"), Some(" ba ")));

        // Not a holiday in other states
        assert!(!h(d("2024-07-02"), Some("SP")));

        // São Paulo state holiday
        assert!(h(d("2024-07-09"), Some("SP")));

        assert!(!h(d("2024-01-01"), Some("XX"))); // no such state
    }

    #[test]
    fn test_get_holidays_by_state() {
        // Rio de Janeiro makes the Carnival Tuesday a holiday of its own.
        let carnival = |holidays: Vec<Holiday>| {
            let days: Vec<_> = holidays
                .into_iter()
                .filter(|h| h.name == "Carnaval (terça-feira)")
                .map(|h| h.holiday_type)
                .collect();
            days
        };
        assert_eq!(carnival(get_holidays(2024)), ["optional"]);
        assert_eq!(carnival(get_holidays_by_state(2024, "rj")), ["state"]);

        assert_eq!(get_holidays_by_state(2024, "MG"), get_holidays(2024));
        assert!(get_holidays_by_state(2024, "XX").is_empty());
        assert!(get_holidays_by_state(1899, "SP").is_empty());
        assert!(get_holidays_by_state(2100, "SP").is_empty());
    }

    #[test]
    fn test_get_month_name() {
        assert_eq!(get_month_name(1), "janeiro");
        assert_eq!(get_month_name(2), "fevereiro");
        assert_eq!(get_month_name(3), "março");
        assert_eq!(get_month_name(12), "dezembro");
    }

    #[test]
    fn test_convert_to_words() {
        assert_eq!(
            convert_to_words("01/01/2024"),
            "primeiro de janeiro de dois mil e vinte e quatro"
        );
        assert_eq!(
            convert_to_words("02/01/2024"),
            "dois de janeiro de dois mil e vinte e quatro"
        );
        assert_eq!(
            convert_to_words("25/12/2024"),
            "vinte e cinco de dezembro de dois mil e vinte e quatro"
        );
        assert_eq!(
            convert_to_words("2024-12-25"),
            "vinte e cinco de dezembro de dois mil e vinte e quatro"
        );
        assert_eq!(
            convert_to_words("29/02/2000"),
            "vinte e nove de fevereiro de dois mil"
        );
        assert_eq!(convert_to_words("29/02/2023"), "");
        assert_eq!(convert_to_words("31/04/2024"), "");
        assert_eq!(convert_to_words("not a date"), "");
        assert_eq!(convert_to_words(""), "");
    }

    #[test]
    fn test_get_holidays() {
        let holidays_2024 = get_holidays(2024);
        assert!(holidays_2024
            .iter()
            .any(|h| h.date == NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()
                && h.holiday_type == "national"));
        assert!(holidays_2024
            .iter()
            .any(|h| h.date == NaiveDate::from_ymd_opt(2024, 3, 29).unwrap()
                && h.holiday_type == "national"));
        assert!(holidays_2024.iter().any(|h| h.holiday_type == "religious"));
        assert!(holidays_2024.iter().any(|h| h.holiday_type == "optional"));

        // Sorted by date
        let mut sorted = holidays_2024.clone();
        sorted.sort_by_key(|h| h.date);
        assert_eq!(holidays_2024, sorted);

        assert_eq!(get_holidays(1800), Vec::new());
        assert_eq!(get_holidays(2100), Vec::new());
    }

    #[test]
    fn test_is_business_day() {
        assert!(is_business_day(
            NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            None
        ));
        assert!(!is_business_day(
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            None
        )); // holiday
        assert!(!is_business_day(
            NaiveDate::from_ymd_opt(2024, 1, 6).unwrap(),
            None
        )); // Saturday
        assert!(!is_business_day(
            NaiveDate::from_ymd_opt(2024, 1, 7).unwrap(),
            None
        )); // Sunday
    }

    #[test]
    fn test_business_day_options() {
        let options = |uf: Option<&str>, include_optional, include_saturday| {
            Some(BusinessDayOptions {
                include_optional,
                uf: uf.map(String::from),
                include_saturday,
            })
        };
        // The expected values are the ones that the JavaScript library gives.
        assert!(!is_business_day(
            d("2024-07-09"),
            options(Some("sp"), None, None)
        ));
        assert!(is_business_day(
            d("2024-07-09"),
            options(Some("RJ"), None, None)
        ));
        assert!(is_business_day(
            d("2024-02-13"),
            options(None, Some(false), None)
        ));
        assert!(!is_business_day(
            d("2024-02-13"),
            options(Some("RJ"), Some(false), None)
        ));
        assert!(is_business_day(
            d("2024-01-06"),
            options(None, None, Some(true))
        ));
        assert!(!is_business_day(
            d("2024-01-07"),
            options(None, None, Some(true))
        ));

        assert!(!is_business_day(
            d("2024-01-02"),
            options(Some("XX"), None, None)
        ));
        assert_eq!(
            add_business_days(d("2024-01-02"), 0, options(Some("XX"), None, None)),
            None
        );
        assert_eq!(
            sub_business_days(d("2024-01-02"), 1, options(Some(""), None, None)),
            None
        );
        assert_eq!(
            difference_in_business_days(
                d("2024-01-02"),
                d("2024-01-02"),
                options(Some("XX"), None, None)
            ),
            None
        );
        assert_eq!(add_business_days(d("2099-12-31"), 1, None), None);
        assert_eq!(sub_business_days(d("1900-01-02"), 1, None), None);
    }

    #[test]
    fn test_add_business_days() {
        let start = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(); // Monday, holiday
        assert_eq!(
            add_business_days(start, 1, None),
            NaiveDate::from_ymd_opt(2024, 1, 2)
        );
        assert_eq!(add_business_days(start, 0, None), Some(start));

        let friday = NaiveDate::from_ymd_opt(2024, 1, 5).unwrap();
        assert_eq!(
            add_business_days(friday, 1, None),
            NaiveDate::from_ymd_opt(2024, 1, 8)
        );
    }

    #[test]
    fn test_sub_business_days() {
        let start = NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
        assert_eq!(
            sub_business_days(start, 1, None),
            NaiveDate::from_ymd_opt(2023, 12, 29)
        );
    }

    #[test]
    fn test_difference_in_business_days() {
        let a = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        let b = NaiveDate::from_ymd_opt(2024, 1, 8).unwrap();
        // Business days in [Jan 1, Jan 8): Jan 2,3,4,5 (Jan 1 holiday, Jan 6-7 weekend)
        assert_eq!(difference_in_business_days(b, a, None), Some(4));
        // The other way around counts Jan 8 and leaves Jan 1 out.
        assert_eq!(difference_in_business_days(a, b, None), Some(-5));
        assert_eq!(difference_in_business_days(a, a, None), Some(0));
    }

    #[test]
    fn test_convert_to_words_with_options() {
        let options = |style: &str, weekday| {
            Some(ConvertDateToWordsOptions {
                style: Some(style.to_string()),
                weekday: Some(weekday),
            })
        };
        let convert = convert_to_words_with_options;
        assert_eq!(
            convert("2024-12-25", None),
            "vinte e cinco de dezembro de dois mil e vinte e quatro"
        );
        assert_eq!(
            convert("25/12/2024", options("month", false)),
            "25 de dezembro de 2024"
        );
        assert_eq!(
            convert("01/12/2024", options("full", true)),
            "domingo, primeiro de dezembro de dois mil e vinte e quatro"
        );
        assert_eq!(
            convert("0001-01-01", options("month", false)),
            "1º de janeiro de 1"
        );
        for value in [
            "",
            "1/1/2024",
            "2024-1-01",
            "31/04/2024",
            "29/02/2023",
            "01/01/0000",
            "01/01-2024",
            "2024/01/01",
            "01/01/202é",
        ] {
            assert_eq!(convert(value, None), "", "{}", value);
        }
    }
}
