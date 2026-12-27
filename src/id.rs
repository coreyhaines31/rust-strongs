//! Strong's numbers: parsing, normalizing and printing `H430`, `G26` and friends.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// Which of Strong's two dictionaries a number belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Language {
    Hebrew,
    Greek,
}

impl Language {
    /// The letter Strong's numbers carry for this language: `H` or `G`.
    pub fn prefix(self) -> &'static str {
        match self {
            Language::Hebrew => "H",
            Language::Greek => "G",
        }
    }

    /// The language's name in lower case, as used in JSON output: `hebrew` or `greek`.
    pub fn name(self) -> &'static str {
        match self {
            Language::Hebrew => "hebrew",
            Language::Greek => "greek",
        }
    }
}

/// A normalized Strong's number, such as Hebrew 430 or Greek 26.
///
/// `Display` gives the canonical form (`H430`); [`Id::padded`] gives `H0430`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id {
    pub language: Language,
    pub number: u32,
}

/// The longest number Strong's numbering uses has five digits (SWORD pads to `08674`).
const MAX_DIGITS: usize = 5;

/// Why some text is not a Strong's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Problem {
    /// The text was empty or only spaces.
    Empty,
    /// The text was a bare number and no default language was given.
    NoLanguage,
    /// The text held something other than an `H`/`G` prefix and digits.
    NotANumber,
    /// The number was zero; Strong's numbering starts at 1.
    Zero,
    /// The number had more than five significant digits.
    TooLong,
    /// The prefix named one language and the caller asked for the other.
    LanguageConflict,
}

/// A failure: `input` is not a Strong's number, for the reason in `problem`.
///
/// `Display` gives a sentence that quotes the input, for error messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidNumber {
    pub input: String,
    pub problem: Problem,
}

impl fmt::Display for InvalidNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.problem {
            Problem::Empty => "is empty",
            Problem::NoLanguage => "has no H or G prefix; pass --hebrew or --greek",
            Problem::NotANumber => "is not a Strong's number like H430 or G26",
            Problem::Zero => "is zero; Strong's numbers start at 1",
            Problem::TooLong => "has more than five digits",
            Problem::LanguageConflict => "has a prefix that disagrees with the language asked for",
        };
        write!(f, "\"{}\" {what}", self.input)
    }
}

impl Error for InvalidNumber {}

impl Id {
    /// Parses a Strong's number with its language prefix: `H430`, `h0430`, `G26`, `g0026`.
    pub fn parse(text: &str) -> Result<Id, InvalidNumber> {
        Id::parse_with(text, None)
    }

    /// Parses a Strong's number, using `language` when the text is a bare number such as `430`.
    ///
    /// Surrounding ASCII whitespace is ignored, the prefix is case-insensitive and leading
    /// zeros are ignored. When `language` is given and the text also has a prefix, both must
    /// agree.
    pub fn parse_with(text: &str, language: Option<Language>) -> Result<Id, InvalidNumber> {
        let fail = |problem| {
            Err(InvalidNumber {
                input: text.to_owned(),
                problem,
            })
        };
        let s = text.trim_ascii();
        let (prefixed, digits) = match s.as_bytes().first() {
            None => return fail(Problem::Empty),
            Some(b'H' | b'h') => (Some(Language::Hebrew), &s[1..]),
            Some(b'G' | b'g') => (Some(Language::Greek), &s[1..]),
            Some(_) => (None, s),
        };
        let chosen = match (prefixed, language) {
            (Some(l), Some(want)) if l != want => return fail(Problem::LanguageConflict),
            (Some(l), _) | (None, Some(l)) => l,
            (None, None) if all_digits(s) => return fail(Problem::NoLanguage),
            (None, None) => return fail(Problem::NotANumber),
        };
        if digits.is_empty() || !all_digits(digits) {
            return fail(Problem::NotANumber);
        }
        let significant = digits.trim_start_matches('0');
        if significant.len() > MAX_DIGITS {
            return fail(Problem::TooLong);
        }
        let number = significant
            .bytes()
            .fold(0, |n, b| n * 10 + u32::from(b - b'0'));
        if number == 0 {
            return fail(Problem::Zero);
        }
        Ok(Id {
            language: chosen,
            number,
        })
    }

    /// The zero-padded form used by many Bible tools: `H0430`, `G0026`.
    pub fn padded(self) -> String {
        format!("{}{:04}", self.language.prefix(), self.number)
    }
}

impl fmt::Display for Id {
    /// The canonical form: `H430`, `G26`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.language.prefix(), self.number)
    }
}

impl FromStr for Id {
    type Err = InvalidNumber;

    /// Same as [`Id::parse`].
    fn from_str(s: &str) -> Result<Id, InvalidNumber> {
        Id::parse(s)
    }
}

fn all_digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hebrew(number: u32) -> Id {
        Id {
            language: Language::Hebrew,
            number,
        }
    }

    fn greek(number: u32) -> Id {
        Id {
            language: Language::Greek,
            number,
        }
    }

    fn problem_of(text: &str, language: Option<Language>) -> Option<Problem> {
        Id::parse_with(text, language).err().map(|e| e.problem)
    }

    #[test]
    fn prefixed_numbers_parse_in_any_case_and_with_leading_zeros() {
        assert_eq!(Id::parse("H430"), Ok(hebrew(430)));
        assert_eq!(Id::parse("H0430"), Ok(hebrew(430)));
        assert_eq!(Id::parse("h00430"), Ok(hebrew(430)));
        assert_eq!(Id::parse("G26"), Ok(greek(26)));
        assert_eq!(Id::parse("g0026"), Ok(greek(26)));
        assert_eq!(Id::parse("  G3056 "), Ok(greek(3056)));
        assert_eq!("H430".parse::<Id>(), Ok(hebrew(430)));
    }

    #[test]
    fn a_bare_number_takes_the_language_passed_in() {
        assert_eq!(
            Id::parse_with("430", Some(Language::Hebrew)),
            Ok(hebrew(430))
        );
        assert_eq!(Id::parse_with("0026", Some(Language::Greek)), Ok(greek(26)));
        assert_eq!(Id::parse_with("G26", Some(Language::Greek)), Ok(greek(26)));
    }

    #[test]
    fn invalid_input_names_its_problem() {
        use Problem::*;
        assert_eq!(problem_of("", None), Some(Empty));
        assert_eq!(problem_of("   ", None), Some(Empty));
        assert_eq!(problem_of("430", None), Some(NoLanguage));
        assert_eq!(problem_of("H", None), Some(NotANumber));
        assert_eq!(problem_of("X430", None), Some(NotANumber));
        assert_eq!(problem_of("H43a", None), Some(NotANumber));
        assert_eq!(problem_of("H-1", None), Some(NotANumber));
        assert_eq!(problem_of("HG1", None), Some(NotANumber));
        assert_eq!(problem_of("H 430", None), Some(NotANumber));
        assert_eq!(problem_of("H٣", None), Some(NotANumber));
        assert_eq!(problem_of("\u{a0}H1", None), Some(NotANumber));
        assert_eq!(problem_of("H0", None), Some(Zero));
        assert_eq!(problem_of("G0000", None), Some(Zero));
        assert_eq!(problem_of("H123456", None), Some(TooLong));
        assert_eq!(problem_of("H99999999999999999999999", None), Some(TooLong));
        assert_eq!(
            problem_of("H430", Some(Language::Greek)),
            Some(LanguageConflict)
        );
        assert_eq!(
            problem_of("Hx", Some(Language::Greek)),
            Some(LanguageConflict)
        );
        assert_eq!(problem_of("abc", Some(Language::Greek)), Some(NotANumber));
    }

    #[test]
    fn leading_zeros_do_not_count_toward_the_five_digit_limit() {
        assert_eq!(Id::parse("H0000008674"), Ok(hebrew(8674)));
        assert_eq!(Id::parse("G99999"), Ok(greek(99999)));
    }

    #[test]
    fn numbers_print_in_canonical_and_padded_forms() {
        assert_eq!(hebrew(430).to_string(), "H430");
        assert_eq!(greek(26).to_string(), "G26");
        assert_eq!(hebrew(1).padded(), "H0001");
        assert_eq!(greek(26).padded(), "G0026");
        assert_eq!(hebrew(8674).padded(), "H8674");
        assert_eq!(hebrew(12345).padded(), "H12345");
    }

    #[test]
    fn error_messages_quote_the_input() {
        let e = InvalidNumber {
            input: "430".into(),
            problem: Problem::NoLanguage,
        };
        assert_eq!(
            e.to_string(),
            "\"430\" has no H or G prefix; pass --hebrew or --greek"
        );
        assert_eq!(
            Id::parse(" X1 ").unwrap_err().to_string(),
            "\" X1 \" is not a Strong's number like H430 or G26"
        );
    }
}
