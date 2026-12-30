/// Text utilities: capitalization and accent removal.
use crate::mask::is_space;
use crate::state;
use unicode_normalization::UnicodeNormalization;

/// Removes diacritical marks (accents, tildes, cedillas) from a string.
///
/// Every character is decomposed (Unicode NFD) and every combining mark
/// (general category M) is dropped, so accents from any script go.
///
/// # Arguments
///
/// * `value` - The string to strip accents from.
///
/// # Returns
///
/// `value` with every combining mark removed.
///
/// # Examples
///
/// ```
/// use brazilian_utils::text::remove_accents;
///
/// assert_eq!(remove_accents("São Paulo"), "Sao Paulo");
/// assert_eq!(remove_accents("Açaí"), "Acai");
/// assert_eq!(remove_accents("Piauí, SP - 2024!"), "Piaui, SP - 2024!");
/// ```
pub fn remove_accents(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect()
}

/// The words of a proper name that stay in lower case.
const DEFAULT_PREPOSITIONS: &[&str] = &[
    "a", "ao", "aos", "à", "às", "ante", "após", "até", "com", "da", "das", "de", "do", "dos",
    "del", "della", "den", "der", "di", "du", "e", "em", "na", "nas", "no", "nos", "num", "numa",
    "o", "para", "pela", "pelas", "pelo", "pelos", "perante", "por", "sem", "sob", "sobre", "van",
    "von",
];

/// The abbreviations of the types of company.
const COMPANY_DESIGNATIONS: &[&str] = &[
    "CIA", "EIRELI", "EPP", "LTDA", "ME", "MEI", "S.A", "S.A.", "S.S.", "S/A", "S/S", "SCP",
];

const DOCUMENT_ABBREVIATIONS: &[&str] = &["CEP", "CNPJ", "CPF", "RG", "UF"];

/// The Roman numerals up to 39 that are not a word or a syllable of a name ("vi",
/// "di").
const ROMAN_NUMERALS: &[&str] = &[
    "II", "III", "IV", "VII", "VIII", "IX", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII",
    "XVIII", "XIX", "XX", "XXI", "XXII", "XXIII", "XXIV", "XXV", "XXVI", "XXVII", "XXVIII", "XXIX",
    "XXX", "XXXI", "XXXII", "XXXIII", "XXXIV", "XXXV", "XXXVI", "XXXVII", "XXXVIII", "XXXIX",
];

/// Options for [`capitalize`].
#[derive(Debug, Clone, Default)]
pub struct CapitalizeOptions {
    /// Replaces the default preposition/article list.
    pub prepositions: Option<Vec<String>>,
    /// Replaces the default company-designation/abbreviation list.
    pub uppercase_words: Option<Vec<String>>,
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | '‘')
}

/// What separates two words and may be inside a name (`Mogi-Guaçu`, `d'Oeste`).
fn is_joiner(c: char) -> bool {
    matches!(c, '-' | '/') || is_apostrophe(c)
}

fn is_punctuation(c: char) -> bool {
    is_joiner(c) || "(){}[]\"“”:;,".contains(c)
}

fn starts_with(token: Option<&str>, matches: fn(char) -> bool) -> bool {
    token.is_some_and(|token| token.starts_with(matches))
}

/// Splits a value into words, runs of whitespace and punctuation marks.
fn tokenize(value: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = value;
    while let Some(first) = rest.chars().next() {
        let end = if is_punctuation(first) {
            Some(first.len_utf8())
        } else if is_space(first) {
            rest.find(|c| !is_space(c))
        } else {
            rest.find(|c| is_space(c) || is_punctuation(c))
        };
        let (token, remaining) = rest.split_at(end.unwrap_or(rest.len()));
        tokens.push(token);
        rest = remaining;
    }
    tokens
}

fn is_word(token: &str) -> bool {
    !token.starts_with(|c| is_space(c) || is_punctuation(c))
}

/// The word after a token, with the second half of a designation such as `S/A`.
struct Next {
    /// Only spaces, hyphens, slashes and apostrophes come before the word.
    is_joined: bool,
    /// In upper case; empty when no word follows.
    designation: String,
}

fn look_ahead(following: &[&str]) -> Next {
    let position = match following.iter().position(|token| is_word(token)) {
        Some(position) => position,
        None => {
            return Next {
                is_joined: false,
                designation: String::new(),
            }
        }
    };

    let is_joined = following[..position]
        .iter()
        .all(|token| token.starts_with(|c| is_space(c) || is_joiner(c)));
    let mut designation = following[position].to_uppercase();
    let after = &following[position + 1..];
    if after.first() == Some(&"/") {
        let end = after.iter().position(|token| is_word(token));
        let end = end.map_or(after.len(), |end| end + 1);
        designation += &after[..end].concat().to_uppercase();
    }

    Next {
        is_joined,
        designation,
    }
}

/// Whether the state code is where an address has it: after a slash or, as the last
/// word, after a spaced dash or a comma.
fn is_state_code_position(output: &[String], next: &Next) -> bool {
    if output.last().is_some_and(|token| token == "/") {
        return true;
    }
    let written = output.concat();
    next.designation.is_empty()
        && [" - ", " – ", ", "]
            .iter()
            .any(|separator| written.ends_with(separator))
}

fn is_company_designation(written: &str) -> bool {
    COMPANY_DESIGNATIONS.contains(&written.to_uppercase().as_str())
}

/// Puts the first letter in upper case and the others in lower case. A letter whose
/// upper case is more than one letter ("ß") stays as it is.
fn capitalize_word(word: &str) -> String {
    let mut chars = word.chars();
    let first = match chars.next() {
        Some(first) => first,
        None => return String::new(),
    };
    let mut upper = first.to_uppercase();
    let head = match (upper.next(), upper.next()) {
        (Some(upper), None) => upper,
        _ => first,
    };
    format!("{head}{}", chars.as_str().to_lowercase())
}

/// Capitalizes the first letter of each word the way a Brazilian name,
/// company name or address is written.
///
/// Prepositions and articles (`de`, `da`, `do`, `e`, …) stay in lower case, except as
/// the first word and before punctuation or the end. Company designations (`LTDA`,
/// `S/A`, …), document abbreviations (`CNPJ`, …) and Roman numerals up to 39 go to
/// upper case, `ME` only where it can be the designation. `options` can replace
/// either list; the words of both are compared ignoring case.
///
/// A state code goes to upper case after a slash (`Santana/RS`) and, as the last word,
/// after a spaced dash or a comma. The `d` of `d'Oeste` and the `s` of `Bob's` stay in
/// lower case.
///
/// Words split at whitespace, hyphens, slashes, apostrophes and punctuation;
/// whitespace runs collapse into one space.
///
/// # Examples
///
/// ```
/// use brazilian_utils::text::capitalize;
///
/// assert_eq!(capitalize("esponja vegetal", None), "Esponja Vegetal");
/// assert_eq!(capitalize("fulano de tal", None), "Fulano de Tal");
/// assert_eq!(capitalize("empresa ltda", None), "Empresa LTDA");
/// assert_eq!(capitalize("empresa ltda-me", None), "Empresa LTDA-ME");
/// assert_eq!(capitalize("santa bárbara d'oeste/sp", None), "Santa Bárbara d'Oeste/SP");
/// ```
pub fn capitalize(value: &str, options: Option<CapitalizeOptions>) -> String {
    let options = options.unwrap_or_default();
    let prepositions: Vec<String> = match options.prepositions {
        Some(words) => words.iter().map(|word| word.to_lowercase()).collect(),
        None => DEFAULT_PREPOSITIONS.iter().map(|w| w.to_string()).collect(),
    };
    let uppercase_words: Vec<String> = match options.uppercase_words {
        Some(words) => words.iter().map(|word| word.to_uppercase()).collect(),
        None => [COMPANY_DESIGNATIONS, DOCUMENT_ABBREVIATIONS, ROMAN_NUMERALS]
            .iter()
            .flat_map(|words| words.iter().map(|word| word.to_string()))
            .collect(),
    };

    let tokens = tokenize(value.trim_matches(is_space));
    let mut output: Vec<String> = Vec::new();
    let mut is_first_word = true;

    for (i, token) in tokens.iter().copied().enumerate() {
        if token.starts_with(is_space) {
            output.push(" ".to_string());
            continue;
        }
        if token.starts_with(is_punctuation) {
            output.push(token.to_string());
            continue;
        }

        let previous = i.checked_sub(1).map(|i| tokens[i]);
        let next = look_ahead(&tokens[i + 1..]);
        let lower = token.to_lowercase();
        let upper = token.to_uppercase();

        // The second half of "S/A" also changes the first one.
        let half = output.len().saturating_sub(2);
        let designation = (output[half..].concat() + &upper).to_uppercase();
        if designation != upper && uppercase_words.contains(&designation) {
            output.truncate(half);
            output.push(designation);
            is_first_word = false;
            continue;
        }

        let is_possessive =
            lower.encode_utf16().count() == 1 && starts_with(previous, is_apostrophe);
        let is_elided_particle = lower == "d"
            && starts_with(tokens.get(i + 1).copied(), is_apostrophe)
            && tokens.get(i + 2).copied().is_some_and(is_word);
        let is_preposition = !is_first_word && next.is_joined && prepositions.contains(&lower);
        // "me" is a pronoun, unless it ends the name of a company. After a hyphen it
        // is one only when the hyphen follows another designation ("LTDA-ME").
        let is_enclitic = || {
            starts_with(previous, |c| c != '/' && is_joiner(c))
                && !output
                    .iter()
                    .rev()
                    .nth(1)
                    .is_some_and(|written| is_company_designation(written))
        };
        let is_uppercase_position = || {
            upper != "ME"
                || !is_enclitic()
                    && (next.designation.is_empty()
                        || next.is_joined
                            && COMPANY_DESIGNATIONS.contains(&next.designation.as_str())
                            && uppercase_words.contains(&next.designation))
        };

        let word = if is_possessive || is_elided_particle || is_preposition {
            lower
        } else if (uppercase_words.contains(&upper) && is_uppercase_position())
            || (state::get_name_by_code(&upper).is_some() && is_state_code_position(&output, &next))
        {
            upper
        } else {
            capitalize_word(token)
        };
        output.push(word);
        is_first_word = false;
    }

    output.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capitalize() {
        assert_eq!(capitalize("esponja vegetal", None), "Esponja Vegetal");
        assert_eq!(capitalize("JOAQUIM JOSÉ", None), "Joaquim José");
        assert_eq!(capitalize("fulano de tal", None), "Fulano de Tal");
        assert_eq!(
            capitalize("esponja de    aço 60G", None),
            "Esponja de Aço 60g"
        );
        assert_eq!(capitalize("de", None), "De");
        assert_eq!(capitalize("", None), "");
    }

    #[test]
    fn test_capitalize_company_designation() {
        assert_eq!(capitalize("empresa ltda", None), "Empresa LTDA");
        assert_eq!(capitalize("casa de carnes s/a", None), "Casa de Carnes S/A");
        assert_eq!(capitalize("fulano comércio me", None), "Fulano Comércio ME");
        assert_eq!(capitalize("fulano me ltda", None), "Fulano ME LTDA");
        assert_eq!(capitalize("diga-me a verdade", None), "Diga-Me a Verdade");
    }

    #[test]
    fn test_capitalize_me_after_another_designation() {
        for (value, expected) in [
            ("fulano comércio ltda-me", "Fulano Comércio LTDA-ME"),
            ("fulano s/a-me", "Fulano S/A-ME"),
            ("fulano ltda-me epp", "Fulano LTDA-ME EPP"),
            ("fulano ltda-me centro", "Fulano LTDA-Me Centro"),
            ("-me", "-Me"),
            ("não-me-toque", "Não-Me-Toque"),
        ] {
            assert_eq!(capitalize(value, None), expected);
        }
        let options = CapitalizeOptions {
            uppercase_words: Some(vec!["ME".to_string()]),
            prepositions: None,
        };
        assert_eq!(
            capitalize("fulano ltda-me", Some(options)),
            "Fulano Ltda-ME"
        );
    }

    #[test]
    fn test_capitalize_state_code() {
        assert_eq!(capitalize("santana/rs", None), "Santana/RS");
        assert_eq!(capitalize("brasília - df", None), "Brasília - DF");
        assert_eq!(capitalize("rs - centro", None), "Rs - Centro");
    }

    #[test]
    fn test_capitalize_particles_and_numerals() {
        assert_eq!(
            capitalize("santa bárbara D'OESTE", None),
            "Santa Bárbara d'Oeste"
        );
        assert_eq!(capitalize("BOB'S", None), "Bob's");
        assert_eq!(capitalize("rua xv de novembro", None), "Rua XV de Novembro");
        assert_eq!(capitalize("eu vi maria", None), "Eu Vi Maria");
        assert_eq!(capitalize("rua a, 100", None), "Rua A, 100");
        assert_eq!(capitalize("ßa straße", None), "ßa Straße");
    }

    #[test]
    fn test_capitalize_options() {
        let options = CapitalizeOptions {
            uppercase_words: Some(vec!["sp".to_string()]),
            prepositions: Some(Vec::new()),
        };
        assert_eq!(capitalize("ltda de sp", Some(options)), "Ltda De SP");
    }

    #[test]
    fn test_remove_accents() {
        assert_eq!(remove_accents("São Paulo"), "Sao Paulo");
        assert_eq!(remove_accents("Açaí"), "Acai");
        assert_eq!(remove_accents("Piauí"), "Piaui");
        assert_eq!(remove_accents("Brasil"), "Brasil");
        assert_eq!(
            remove_accents("São Paulo, SP - 2024!"),
            "Sao Paulo, SP - 2024!"
        );
        assert_eq!(remove_accents(""), "");
    }
}
