//! Strong's Hebrew and Greek dictionaries: loading the bundled TSV data, lookup and prefix search.

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{Id, InvalidNumber, Language};

/// One entry of Strong's dictionary, in Strong's own wording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: Id,
    /// The word in its original script. Greek only: the public-domain Hebrew source has none.
    pub lemma: String,
    pub transliteration: String,
    pub pronunciation: String,
    /// Other forms Strong lists in the heading, such as "or ἀπώθομαι ap-o'-thom-ahee".
    pub variants: String,
    pub derivation: String,
    pub definition: String,
    /// Strong's list after ":--" of how the King James Version renders the word.
    pub usage: String,
    /// Other Strong's numbers this entry points to.
    pub refs: Vec<Id>,
}

const UNUSED: &str = "Not Used";

impl Entry {
    /// Whether Strong left this number unused (G2717, G3203 to G3302).
    pub fn is_unused(&self) -> bool {
        self.definition == UNUSED && self.transliteration.is_empty()
    }
}

/// The answer to a lookup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup<'a> {
    /// The dictionary has this entry.
    Found(&'a Entry),
    /// Strong's numbering skips this number on purpose.
    Unused(Id),
    /// The number is past the end of the dictionary, such as H9000.
    Missing(Id),
}

/// The data was not in the format `tools/convert.py` writes.
///
/// `Display` gives `file:line: reason`, for error messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError {
    pub file: &'static str,
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.reason)
    }
}

impl Error for DataError {}

/// Why [`Dictionary::load`] failed.
#[derive(Debug)]
pub enum LoadError {
    /// A data file could not be read.
    Io { path: PathBuf, source: io::Error },
    /// A data file is not valid UTF-8.
    NotUtf8 { path: PathBuf },
    /// A data file was read but its contents are malformed.
    Data(DataError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            LoadError::NotUtf8 { path } => write!(f, "{} is not valid UTF-8", path.display()),
            LoadError::Data(e) => e.fmt(f),
        }
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            LoadError::Io { source, .. } => Some(source),
            LoadError::NotUtf8 { .. } => None,
            LoadError::Data(e) => Some(e),
        }
    }
}

impl From<DataError> for LoadError {
    fn from(e: DataError) -> LoadError {
        LoadError::Data(e)
    }
}

/// Both dictionaries, each indexed by number.
#[derive(Clone, Debug, Default)]
pub struct Dictionary {
    hebrew: Vec<Entry>,
    greek: Vec<Entry>,
}

/// The header row both TSV files start with.
pub const HEADER: &str =
    "number\tlemma\ttransliteration\tpronunciation\tvariants\tderivation\tdefinition\tusage\trefs";

/// The Hebrew file name inside a data directory.
pub const HEBREW_FILE: &str = "hebrew.tsv";
/// The Greek file name inside a data directory.
pub const GREEK_FILE: &str = "greek.tsv";

impl Dictionary {
    /// Reads `hebrew.tsv` and `greek.tsv` from `dir`, such as this repository's `data` directory.
    pub fn load(dir: impl AsRef<Path>) -> Result<Dictionary, LoadError> {
        let dir = dir.as_ref();
        let hebrew = read_text(&dir.join(HEBREW_FILE))?;
        let greek = read_text(&dir.join(GREEK_FILE))?;
        Ok(Dictionary::parse(&hebrew, &greek)?)
    }

    /// Builds a dictionary from the text of the two TSV files, with no file access.
    pub fn parse(hebrew_tsv: &str, greek_tsv: &str) -> Result<Dictionary, DataError> {
        Ok(Dictionary {
            hebrew: parse_table(hebrew_tsv, Language::Hebrew, HEBREW_FILE)?,
            greek: parse_table(greek_tsv, Language::Greek, GREEK_FILE)?,
        })
    }

    /// How many entries the dictionary has for `language`, counting unused numbers.
    pub fn count(&self, language: Language) -> usize {
        self.table(language).len()
    }

    /// Looks up a parsed Strong's number.
    pub fn lookup(&self, id: Id) -> Lookup<'_> {
        let index = id.number.checked_sub(1).map(|i| i as usize);
        match index.and_then(|i| self.table(id.language).get(i)) {
            None => Lookup::Missing(id),
            Some(e) if e.is_unused() => Lookup::Unused(id),
            Some(e) => Lookup::Found(e),
        }
    }

    /// Parses `text` as a Strong's number (see [`Id::parse_with`]) and looks it up.
    pub fn lookup_str(
        &self,
        text: &str,
        language: Option<Language>,
    ) -> Result<Lookup<'_>, InvalidNumber> {
        Ok(self.lookup(Id::parse_with(text, language)?))
    }

    /// Entries whose transliteration or lemma starts with `prefix`, in number order (Hebrew
    /// first), at most `limit`.
    ///
    /// Matching ignores case, the accents on transliterated letters (`agape` finds `agápē`) and
    /// the apostrophes and backquotes Strong uses for aleph and ayin (`elohiym` finds
    /// `'elohiym`). Greek lemmas match by case only, so `ἀγάπ` finds `ἀγάπη` but `αγαπ` does
    /// not. `language` limits the search to one dictionary. An empty prefix matches nothing.
    pub fn search(&self, prefix: &str, language: Option<Language>, limit: usize) -> Vec<&Entry> {
        let key = fold(prefix);
        if key.is_empty() {
            return Vec::new();
        }
        [Language::Hebrew, Language::Greek]
            .into_iter()
            .filter(|l| language.is_none_or(|want| want == *l))
            .flat_map(|l| self.table(l))
            .filter(|e| {
                fold(&e.transliteration).starts_with(&key) || fold(&e.lemma).starts_with(&key)
            })
            .take(limit)
            .collect()
    }

    fn table(&self, language: Language) -> &[Entry] {
        match language {
            Language::Hebrew => &self.hebrew,
            Language::Greek => &self.greek,
        }
    }
}

fn read_text(path: &Path) -> Result<String, LoadError> {
    let bytes = fs::read(path).map_err(|source| LoadError::Io {
        path: path.to_owned(),
        source,
    })?;
    String::from_utf8(bytes).map_err(|_| LoadError::NotUtf8 {
        path: path.to_owned(),
    })
}

/// The lines of `s`: split at each `\n`, with one `\r` before each line's end dropped, and no
/// empty line after a final `\n`.
fn lines(s: &str) -> impl Iterator<Item = &str> {
    s.split_terminator('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
}

fn parse_table(
    text: &str,
    language: Language,
    file: &'static str,
) -> Result<Vec<Entry>, DataError> {
    let error = |line, reason: String| DataError { file, line, reason };
    let mut rows = lines(text);
    if rows.next() != Some(HEADER) {
        return Err(error(1, "missing or unexpected header row".into()));
    }
    let mut entries = Vec::new();
    for (i, row) in rows.enumerate() {
        let (number, line) = (i + 1, i + 2);
        let f: Vec<&str> = row.split('\t').collect();
        let [num, lemma, transliteration, pronunciation, variants, derivation, definition, usage, refs] =
            f[..]
        else {
            return Err(error(
                line,
                format!("expected 9 tab-separated columns, found {}", f.len()),
            ));
        };
        let id = Id::parse(num).map_err(|_| error(line, format!("bad number \"{num}\"")))?;
        if id.language != language || id.number as usize != number {
            return Err(error(
                line,
                format!("expected {}{number}, found {num}", language.prefix()),
            ));
        }
        let refs = if refs.is_empty() {
            Vec::new()
        } else {
            refs.split(',')
                .map(|r| Id::parse(r).map_err(|_| error(line, format!("bad reference \"{r}\""))))
                .collect::<Result<_, _>>()?
        };
        entries.push(Entry {
            id,
            lemma: lemma.to_owned(),
            transliteration: transliteration.to_owned(),
            pronunciation: pronunciation.to_owned(),
            variants: variants.to_owned(),
            derivation: derivation.to_owned(),
            definition: definition.to_owned(),
            usage: usage.to_owned(),
            refs,
        });
    }
    Ok(entries)
}

/// `s` under simple case folding, with accents dropped from the Latin letters Strong's
/// transliterations use, and without apostrophes or backquotes.
fn fold(s: &str) -> String {
    s.chars().filter_map(fold_latin).map(fold_char).collect()
}

/// The unaccented letter for an accented Latin letter, `None` for a character search ignores,
/// or `c` itself.
fn fold_latin(c: char) -> Option<char> {
    Some(match c {
        '\'' | '`' | '\u{2019}' => return None,
        'À'..='Å' | 'à'..='å' | 'Ā' | 'ā' => 'a',
        'È'..='Ë' | 'è'..='ë' | 'Ē' | 'ē' | 'Ḕ'..='ḗ' => 'e',
        'Ì'..='Ï' | 'ì'..='ï' | 'Ī' | 'ī' | 'Ḯ' | 'ḯ' => 'i',
        'Ò'..='Ö' | 'ò'..='ö' | 'Ō' | 'ō' | 'Ṑ'..='ṓ' => 'o',
        'Ù'..='Ü' | 'ù'..='ü' | 'Ū' | 'ū' => 'u',
        'Ý' | 'ý' | 'ÿ' | 'Ŷ' | 'ŷ' => 'y',
        _ => c,
    })
}

/// `c` under Unicode simple case folding (CaseFolding.txt statuses C and S), so `Σ` and `ς`
/// both fold to `σ`.
///
/// Rust's standard library has lowercase mappings but no case folding. The two agree except
/// for the characters listed here: Greek and Latin letter variants whose lowercase is
/// themselves, and Cherokee, which folds to its capital letters.
fn fold_char(c: char) -> char {
    match c {
        '\u{B5}' => '\u{3BC}',               // micro sign → μ
        '\u{17F}' => 's',                    // long s
        '\u{345}' | '\u{1FBE}' => '\u{3B9}', // ypogegrammeni, prosgegrammeni → ι
        '\u{3C2}' => '\u{3C3}',              // final sigma ς → σ
        '\u{3D0}' => '\u{3B2}',              // ϐ → β
        '\u{3D1}' => '\u{3B8}',              // ϑ → θ
        '\u{3D5}' => '\u{3C6}',              // ϕ → φ
        '\u{3D6}' => '\u{3C0}',              // ϖ → π
        '\u{3F0}' => '\u{3BA}',              // ϰ → κ
        '\u{3F1}' => '\u{3C1}',              // ϱ → ρ
        '\u{3F5}' => '\u{3B5}',              // ϵ → ε
        '\u{1FD3}' => '\u{390}',             // ΐ (two code points for one letter)
        '\u{1FE3}' => '\u{3B0}',             // ΰ
        '\u{1E9B}' => '\u{1E61}',            // ẛ → ṡ
        '\u{FB05}' => '\u{FB06}',            // ligature ſt → st
        '\u{1C80}' => '\u{432}',             // Cyrillic letter variants
        '\u{1C81}' => '\u{434}',
        '\u{1C82}' => '\u{43E}',
        '\u{1C83}' => '\u{441}',
        '\u{1C84}' | '\u{1C85}' => '\u{442}',
        '\u{1C86}' => '\u{44A}',
        '\u{1C87}' => '\u{463}',
        '\u{1C88}' => '\u{A64B}',
        // Cherokee capitals fold to themselves and small letters to the capitals.
        '\u{13A0}'..='\u{13F5}' => c,
        '\u{13F8}'..='\u{13FD}' => char::from_u32(c as u32 - 8).unwrap_or(c),
        '\u{AB70}'..='\u{ABBF}' => char::from_u32(c as u32 - 0xAB70 + 0x13A0).unwrap_or(c),
        _ => {
            let mut lower = c.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(l), None) => l,
                _ => c,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW_H1: &str = "H1\t\t'ab\tawb\t\ta primitive word;\tfather\tchief.\t";

    fn bundled() -> Dictionary {
        Dictionary::load(concat!(env!("CARGO_MANIFEST_DIR"), "/data")).expect("bundled data loads")
    }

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

    fn found(l: Lookup<'_>) -> &Entry {
        match l {
            Lookup::Found(e) => e,
            other => panic!("expected an entry, got {other:?}"),
        }
    }

    fn ids(entries: Vec<&Entry>) -> Vec<String> {
        entries.iter().map(|e| e.id.to_string()).collect()
    }

    fn data_error_line(hebrew_tsv: &str, greek_tsv: &str) -> usize {
        Dictionary::parse(hebrew_tsv, greek_tsv)
            .err()
            .map_or(0, |e| e.line)
    }

    #[test]
    fn bundled_data_has_every_hebrew_and_greek_number() {
        let d = bundled();
        assert_eq!(d.count(Language::Hebrew), 8674);
        assert_eq!(d.count(Language::Greek), 5624);
    }

    #[test]
    fn h1_is_father() {
        let d = bundled();
        let e = found(d.lookup(hebrew(1)));
        assert_eq!(e.id, hebrew(1));
        assert_eq!(e.lemma, "");
        assert_eq!(e.transliteration, "'ab");
        assert_eq!(e.pronunciation, "awb");
        assert_eq!(e.derivation, "a primitive word;");
        assert!(e
            .definition
            .starts_with("father, in a literal and immediate"));
        assert!(e.usage.starts_with("chief, (fore-)father(-less)"));
        assert!(e.refs.is_empty());
    }

    #[test]
    fn h430_is_elohiym_plural_of_433() {
        let d = bundled();
        let e = found(d.lookup(hebrew(430)));
        assert_eq!(e.transliteration, "'elohiym");
        assert_eq!(e.pronunciation, "el-o-heem'");
        assert_eq!(e.derivation, "plural of 433;");
        assert!(e
            .definition
            .starts_with("gods in the ordinary sense; but specifically used"));
        assert_eq!(
            e.usage,
            "angels, X exceeding, God (gods)(-dess, -ly), X (very) great, judges, X mighty."
        );
        assert_eq!(e.refs, [hebrew(433)]);
    }

    #[test]
    fn g26_is_agape_from_g25() {
        let d = bundled();
        let e = found(d.lookup(greek(26)));
        assert_eq!(e.lemma, "ἀγάπη");
        assert_eq!(e.transliteration, "agápē");
        assert_eq!(e.pronunciation, "ag-ah'-pay");
        assert_eq!(e.derivation, "from G25;");
        assert_eq!(
            e.definition,
            "love, i.e. affection or benevolence; specially (plural) a love-feast"
        );
        assert_eq!(e.usage, "(feast of) charity(-ably), dear, love.");
        assert_eq!(e.refs, [greek(25)]);
    }

    #[test]
    fn g3056_is_logos_from_g3004() {
        let d = bundled();
        let e = found(d.lookup(greek(3056)));
        assert_eq!(e.lemma, "λόγος");
        assert_eq!(e.transliteration, "lógos");
        assert_eq!(e.pronunciation, "log'-os");
        assert_eq!(e.derivation, "from G3004;");
        assert!(e.definition.contains("the Divine Expression (i.e. Christ)"));
        assert!(e.usage.ends_with("utterance, word, work."));
    }

    #[test]
    fn the_last_entries_are_h8674_and_g5624() {
        let d = bundled();
        let h = found(d.lookup(hebrew(8674)));
        assert_eq!(h.transliteration, "Tattnay");
        assert_eq!(h.definition, "Tattenai, a Persian");
        let g = found(d.lookup(greek(5624)));
        assert_eq!(g.lemma, "ὠφέλιμος");
        assert_eq!(g.usage, "profit(-able).");
        assert_eq!(d.lookup(hebrew(8675)), Lookup::Missing(hebrew(8675)));
        assert_eq!(d.lookup(greek(5625)), Lookup::Missing(greek(5625)));
        assert_eq!(d.lookup(hebrew(99999)), Lookup::Missing(hebrew(99999)));
    }

    #[test]
    fn numbers_strong_left_unused_are_reported_as_unused() {
        let d = bundled();
        assert_eq!(d.lookup(greek(2717)), Lookup::Unused(greek(2717)));
        assert_eq!(d.lookup(greek(3203)), Lookup::Unused(greek(3203)));
        assert_eq!(d.lookup(greek(3302)), Lookup::Unused(greek(3302)));
        assert!(matches!(d.lookup(greek(2716)), Lookup::Found(_)));
        assert!(matches!(d.lookup(greek(3303)), Lookup::Found(_)));
    }

    #[test]
    fn lookup_str_normalizes_its_input() {
        let d = bundled();
        for text in ["H430", "h0430", " H00430 "] {
            assert_eq!(found(d.lookup_str(text, None).unwrap()).id, hebrew(430));
        }
        let g = found(d.lookup_str("0026", Some(Language::Greek)).unwrap());
        assert_eq!(g.id, greek(26));
        let h = found(d.lookup_str("430", Some(Language::Hebrew)).unwrap());
        assert_eq!(h.id, hebrew(430));
        let rejected = d.lookup_str("430", None).unwrap_err();
        assert_eq!(rejected.problem, crate::Problem::NoLanguage);
    }

    #[test]
    fn variant_forms_are_kept_apart_from_the_pronunciation() {
        let d = bundled();
        let g = found(d.lookup(greek(683)));
        assert_eq!(g.pronunciation, "ap-o-theh'-om-ahee");
        assert_eq!(g.variants, "or ἀπώθομαι ap-o'-thom-ahee");
        let h = found(d.lookup(hebrew(433)));
        assert_eq!(h.pronunciation, "el-o'-ah");
        assert_eq!(h.variants, "rarely (shortened) >eloahh {el-o'-ah");
    }

    #[test]
    fn prefix_search_ignores_case_accents_and_aleph_marks() {
        let d = bundled();
        assert_eq!(ids(d.search("agap", None, 10)), ["G25", "G26", "G27"]);
        assert_eq!(
            ids(d.search("AGAPĒ", Some(Language::Greek), 10)),
            ["G26", "G27"]
        );
        assert_eq!(
            ids(d.search("elohiym", Some(Language::Hebrew), 10)),
            ["H430"]
        );
        assert_eq!(ids(d.search("'elohiym", None, 10)), ["H430"]);
        assert_eq!(
            ids(d.search("λόγ", None, 10)),
            ["G3051", "G3052", "G3056", "G3057"]
        );
        assert_eq!(ids(d.search("ΛΌΓΟΣ", None, 10)), ["G3056"]);
        assert!(d.search("agap", Some(Language::Hebrew), 10).is_empty());
        assert_eq!(ids(d.search("a", None, 2)), ["H1", "H2"]);
        assert!(d.search("a", None, 0).is_empty());
        assert!(d.search("", None, 10).is_empty());
        assert!(d.search("'", None, 10).is_empty());
        assert!(d.search("zzzz", None, 10).is_empty());
    }

    #[test]
    fn folding_maps_greek_final_sigma_and_letter_variants() {
        // char::to_lowercase leaves these alone; case folding does not.
        assert_eq!(fold("ΛΌΓΟΣ"), fold("λόγος"));
        assert_eq!(fold("ϑεός"), "θεόσ");
        assert_eq!(fold("Ἀγάπη"), "ἀγάπη");
        assert_eq!(fold("Ab`ÉḖ’"), "abee");
        assert_eq!(fold("\u{13F8}\u{AB70}"), "\u{13F0}\u{13A0}");
        assert_eq!(fold("İ"), "İ");
    }

    #[test]
    fn parse_accepts_a_minimal_table() {
        let d =
            Dictionary::parse(&format!("{HEADER}\n{ROW_H1}\n"), &format!("{HEADER}\n")).unwrap();
        assert_eq!(d.count(Language::Hebrew), 1);
        assert_eq!(d.count(Language::Greek), 0);
        assert!(matches!(d.lookup(hebrew(1)), Lookup::Found(_)));
        assert_eq!(d.lookup(greek(1)), Lookup::Missing(greek(1)));
        let crlf = Dictionary::parse(&format!("{HEADER}\r\n{ROW_H1}H2\r"), HEADER).unwrap();
        assert_eq!(found(crlf.lookup(hebrew(1))).refs, [hebrew(2)]);
    }

    #[test]
    fn parse_rejects_malformed_tables_with_the_line_at_fault() {
        let h2 = ROW_H1.replacen("H1\t", "H2\t", 1);
        let g1 = ROW_H1.replacen("H1\t", "G1\t", 1);
        let empty = format!("{HEADER}\n");
        assert_eq!(data_error_line("", &empty), 1);
        assert_eq!(
            data_error_line(&format!("wrong header\n{ROW_H1}\n"), &empty),
            1
        );
        assert_eq!(
            data_error_line(&format!("{HEADER}\nH1\tonly three\tcolumns\n"), &empty),
            2
        );
        assert_eq!(data_error_line(&format!("{HEADER}\n{h2}\n"), &empty), 2);
        assert_eq!(data_error_line(&format!("{HEADER}\n{g1}\n"), &empty), 2);
        assert_eq!(
            data_error_line(&format!("{HEADER}\n{ROW_H1}\n{h2}x,y\n"), &empty),
            3
        );
        assert_eq!(
            data_error_line(&format!("{HEADER}\n{ROW_H1}\n\n"), &empty),
            3
        );
        assert_eq!(
            data_error_line(
                &format!("{HEADER}\n{ROW_H1}\n"),
                &format!("{HEADER}\n{ROW_H1}\n")
            ),
            2
        );
        let e = Dictionary::parse(&format!("{HEADER}\n{h2}\n"), &empty).unwrap_err();
        assert_eq!(e.to_string(), "hebrew.tsv:2: expected H1, found H2");
    }
}
