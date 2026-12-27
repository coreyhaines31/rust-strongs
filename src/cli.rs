//! The `strongs` command: look up or search Strong's dictionary entries from the shell.

use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

use crate::{Dictionary, Entry, Id, Language, LoadError, Lookup};

/// The text `strongs --help` prints.
pub const USAGE: &str = "\
usage: strongs [options] NUMBER...
       strongs search [options] PREFIX

Look up entries in Strong's public-domain Hebrew and Greek dictionaries (1890).

  NUMBER         a Strong's number: H430, G26, h0430, g0026, or 430 with --hebrew or --greek
  search PREFIX  list entries whose transliteration or Greek lemma starts with PREFIX
                 (ignores case and transliteration accents: \"agape\" finds agápē)

options:
  --hebrew       read bare numbers as Hebrew; search only Hebrew
  --greek        read bare numbers as Greek; search only Greek
  --json         print one JSON object per line
  --data DIR     directory holding hebrew.tsv and greek.tsv
                 (default: $STRONGS_DATA, else ./data)
  --limit N      search: print at most N entries (default 20)
  -h, --help     show this help

exit status: 0 all found, 1 a number or search found nothing,
             2 bad usage or an invalid number, 3 the data could not be read";

/// Every number was found, or the search found something.
pub const EXIT_OK: u8 = 0;
/// A number or the search found nothing.
pub const EXIT_NOT_FOUND: u8 = 1;
/// Bad usage or an invalid number.
pub const EXIT_USAGE: u8 = 2;
/// The data files could not be read.
pub const EXIT_DATA: u8 = 3;

const DEFAULT_LIMIT: usize = 20;

/// What the command line asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub search: bool,
    pub queries: Vec<String>,
    pub language: Option<Language>,
    pub json: bool,
    pub data: Option<PathBuf>,
    pub limit: usize,
    pub help: bool,
}

/// The command line made no sense; the message says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError(pub String);

impl Request {
    /// Parses arguments (without the program name).
    pub fn parse(args: &[String]) -> Result<Request, UsageError> {
        let usage = |message: String| Err(UsageError(message));
        let mut r = Request {
            search: false,
            queries: Vec::new(),
            language: None,
            json: false,
            data: None,
            limit: DEFAULT_LIMIT,
            help: false,
        };
        let mut args = args.iter();
        while let Some(a) = args.next() {
            match a.as_str() {
                "-h" | "--help" => r.help = true,
                "--json" => r.json = true,
                "--hebrew" | "--greek" => {
                    let l = if a == "--hebrew" {
                        Language::Hebrew
                    } else {
                        Language::Greek
                    };
                    if r.language.is_some_and(|prev| prev != l) {
                        return usage("--hebrew and --greek cannot be used together".into());
                    }
                    r.language = Some(l);
                }
                "--data" | "--limit" => {
                    let Some(v) = args.next() else {
                        return usage(format!("{a} needs a value"));
                    };
                    if a == "--data" {
                        r.data = Some(PathBuf::from(v));
                    } else {
                        match v.parse::<u64>() {
                            Ok(n) if n > 0 => r.limit = usize::try_from(n).unwrap_or(usize::MAX),
                            _ => {
                                return usage(format!(
                                    "--limit needs a positive number, not \"{v}\""
                                ))
                            }
                        }
                    }
                }
                _ if a.len() > 1 && a.starts_with('-') => {
                    return usage(format!("unknown option {a}"));
                }
                "search" if r.queries.is_empty() && !r.search => r.search = true,
                _ => r.queries.push(a.clone()),
            }
        }
        if r.help {
            return Ok(r);
        }
        if r.search && r.queries.len() != 1 {
            return usage("search takes one PREFIX".into());
        }
        if r.queries.is_empty() {
            return usage("give a Strong's number such as H430 or G26".into());
        }
        Ok(r)
    }
}

/// Runs the command and returns its exit status.
///
/// `args` excludes the program name. `strongs_data` is the value of `$STRONGS_DATA`, if set.
/// Results go to `out` in one write at the end; errors go to `err` as they happen.
pub fn run(
    args: &[String],
    strongs_data: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let req = match Request::parse(args) {
        Ok(req) => req,
        Err(UsageError(message)) => {
            let _ = writeln!(err, "strongs: {message}\nTry 'strongs --help'.");
            return EXIT_USAGE;
        }
    };
    if req.help {
        return emit(out, USAGE, EXIT_OK);
    }
    let dir = match (&req.data, strongs_data) {
        (Some(d), _) => d.clone(),
        (None, Some(env)) if !env.is_empty() => PathBuf::from(env),
        _ => PathBuf::from("data"),
    };
    let d = match Dictionary::load(&dir) {
        Ok(d) => d,
        Err(e) => {
            let why = match e {
                LoadError::Io { path, .. } => format!("cannot read {}", path.display()),
                LoadError::NotUtf8 { .. } => "a data file is not valid UTF-8".into(),
                LoadError::Data(e) => e.to_string(),
            };
            let _ = writeln!(
                err,
                "strongs: no Strong's data in \"{}\": {why}\nPass --data DIR or set STRONGS_DATA to the directory holding hebrew.tsv and greek.tsv.",
                dir.display()
            );
            return EXIT_DATA;
        }
    };
    if req.search {
        search(&d, &req, out, err)
    } else {
        lookup(&d, &req, out, err)
    }
}

/// Writes `text` to `out`. A failed write, such as a closed pipe, turns success into
/// [`EXIT_NOT_FOUND`].
fn emit(out: &mut dyn Write, text: &str, status: u8) -> u8 {
    let ok = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    if ok.is_err() && status == EXIT_OK {
        return EXIT_NOT_FOUND;
    }
    status
}

fn lookup(d: &Dictionary, req: &Request, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut text = String::new();
    let mut status = EXIT_OK;
    for q in &req.queries {
        let (id, error, message) = match d.lookup_str(q, req.language) {
            Ok(Lookup::Found(e)) => {
                if req.json {
                    text.push_str(&entry_json(q, e));
                } else {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&entry_text(e));
                }
                continue;
            }
            Err(e) => {
                status = EXIT_USAGE;
                (None, "invalid_number", e.to_string())
            }
            Ok(Lookup::Unused(id)) => (
                Some(id),
                "unused",
                format!("{id} is a number Strong left unused"),
            ),
            Ok(Lookup::Missing(id)) => {
                let p = id.language.prefix();
                let last = d.count(id.language);
                (
                    Some(id),
                    "not_found",
                    format!("{id} is not in Strong's dictionary ({p}1 to {p}{last})"),
                )
            }
        };
        if id.is_some() && status == EXIT_OK {
            status = EXIT_NOT_FOUND;
        }
        if req.json {
            text.push_str(&error_json(q, id, error, &message));
        } else {
            let _ = writeln!(err, "strongs: {message}");
        }
    }
    emit(out, &text, status)
}

fn search(d: &Dictionary, req: &Request, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let q = &req.queries[0];
    let hits = d.search(q, req.language, req.limit);
    if hits.is_empty() {
        let message = format!("no entry starts with \"{q}\"");
        if req.json {
            return emit(
                out,
                &error_json(q, None, "not_found", &message),
                EXIT_NOT_FOUND,
            );
        }
        let _ = writeln!(err, "strongs: {message}");
        return emit(out, "", EXIT_NOT_FOUND);
    }
    let text: String = hits
        .into_iter()
        .map(|e| {
            if req.json {
                entry_json(q, e)
            } else {
                summary_text(e)
            }
        })
        .collect();
    emit(out, &text, EXIT_OK)
}

/// An entry as labeled lines, for reading in a terminal.
pub fn entry_text(e: &Entry) -> String {
    let mut out = e.id.to_string();
    if !e.lemma.is_empty() {
        let _ = write!(out, "  {}", e.lemma);
    }
    let _ = writeln!(out, "  {}", e.transliteration);
    let refs = e
        .refs
        .iter()
        .map(Id::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    for (label, value) in [
        ("pronunciation", e.pronunciation.as_str()),
        ("variants", &e.variants),
        ("derivation", &e.derivation),
        ("definition", &e.definition),
        ("KJV usage", &e.usage),
        ("see also", &refs),
    ] {
        if !value.is_empty() {
            let _ = writeln!(out, "  {:<15}{value}", format!("{label}:"));
        }
    }
    out
}

/// An entry on one line, for search results.
pub fn summary_text(e: &Entry) -> String {
    let lemma = if e.lemma.is_empty() {
        String::new()
    } else {
        format!("{} ", e.lemma)
    };
    let gloss = if e.definition.is_empty() {
        &e.derivation
    } else {
        &e.definition
    };
    format!("{}\t{lemma}{}\t{gloss}\n", e.id, e.transliteration)
}

/// An entry as one line of JSON. Empty text fields are `null`.
pub fn entry_json(query: &str, e: &Entry) -> String {
    let mut out = String::from("{\"query\":");
    push_json_str(&mut out, query);
    let _ = write!(
        out,
        ",\"found\":true,\"number\":\"{}\",\"padded\":\"{}\",\"language\":\"{}\"",
        e.id,
        e.id.padded(),
        e.id.language.name()
    );
    for (name, value) in [
        ("lemma", &e.lemma),
        ("transliteration", &e.transliteration),
        ("pronunciation", &e.pronunciation),
        ("variants", &e.variants),
        ("derivation", &e.derivation),
        ("definition", &e.definition),
        ("usage", &e.usage),
    ] {
        let _ = write!(out, ",\"{name}\":");
        if value.is_empty() {
            out.push_str("null");
        } else {
            push_json_str(&mut out, value);
        }
    }
    let refs: Vec<String> = e.refs.iter().map(|r| format!("\"{r}\"")).collect();
    let _ = writeln!(out, ",\"refs\":[{}]}}", refs.join(","));
    out
}

/// A lookup that found no entry, as one line of JSON.
pub fn error_json(query: &str, id: Option<Id>, error: &str, message: &str) -> String {
    let mut out = String::from("{\"query\":");
    push_json_str(&mut out, query);
    out.push_str(",\"found\":false");
    if let Some(id) = id {
        let _ = write!(
            out,
            ",\"number\":\"{id}\",\"language\":\"{}\"",
            id.language.name()
        );
    }
    let _ = write!(out, ",\"error\":\"{error}\",\"message\":");
    push_json_str(&mut out, message);
    out.push_str("}\n");
    out
}

/// Appends `s` as a quoted JSON string, escaping only what RFC 8259 requires.
fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
