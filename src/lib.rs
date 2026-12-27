//! Looks up public-domain Strong's Hebrew and Greek dictionary entries by Strong's number.
//!
//! Give it a Strong's number such as `H430`, `h0430`, `G26` or `g0026` and it returns the entry
//! from James Strong's 1890 dictionaries. It also finds entries whose transliteration or Greek
//! lemma starts with a prefix. It works with Strong's numbers and dictionary entries only: it
//! contains no Bible verse text and makes no network calls.
//!
//! ```
//! let id = strongs::Id::parse("g0026")?;
//! assert_eq!(id.to_string(), "G26");
//! assert_eq!(id.padded(), "G0026");
//! # Ok::<(), strongs::InvalidNumber>(())
//! ```

mod id;

pub use id::{Id, InvalidNumber, Language, Problem};
