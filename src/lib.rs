//! Looks up public-domain Strong's Hebrew and Greek dictionary entries by Strong's number.
//!
//! Give it a Strong's number such as `H430`, `h0430`, `G26` or `g0026` and it returns the entry
//! from James Strong's 1890 dictionaries. It also finds entries whose transliteration or Greek
//! lemma starts with a prefix. It works with Strong's numbers and dictionary entries only: it
//! contains no Bible verse text and makes no network calls.
//!
//! ```no_run
//! use strongs::{Dictionary, Id, Language, Lookup};
//!
//! let d = Dictionary::load("path/to/rust-strongs/data")?;
//! let id = Id::parse("g0026")?;
//! if let Lookup::Found(e) = d.lookup(id) {
//!     println!("{} {} {}: {}", e.id, e.lemma, e.transliteration, e.definition);
//! }
//! for e in d.search("logos", Some(Language::Greek), 5) {
//!     println!("{}", e.id.padded());
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub mod cli;
mod dictionary;
mod id;

pub use dictionary::{
    DataError, Dictionary, Entry, LoadError, Lookup, GREEK_FILE, HEADER, HEBREW_FILE,
};
pub use id::{Id, InvalidNumber, Language, Problem};
