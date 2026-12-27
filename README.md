# rust-strongs

Rust library and command that look up public-domain Strong's Hebrew and Greek dictionary entries
by Strong's number.

This is the Rust version of [blood-strongs](https://github.com/coreyhaines31/blood-strongs), with
the same data, command line, output and exit codes. There is also a Go version,
[go-strongs](https://github.com/coreyhaines31/go-strongs).

Give it a Strong's number such as `H430`, `h0430`, `G26` or `g0026` and it returns the entry from
James Strong's 1890 dictionaries: the lemma (Greek only, see [Limits](#limits-of-v1)), the
transliteration, the pronunciation, and Strong's derivation, definition and King James
renderings. It also finds entries whose transliteration or Greek lemma starts with a prefix.

It works with Strong's numbers and dictionary entries only. It contains no Bible text: it does not
fetch, store, search or display Bible verse text, and it makes no network calls.

## Build

You need Rust 1.85 or later.

```sh
cargo test
cargo build --release
sh tools/smoke.sh target/release/strongs
```

The binary is `target/release/strongs`. `cargo install --path .` puts it on your `PATH`.

### Dependencies

None. The library and the command use only the Rust standard library, so `Cargo.lock` lists
just this crate.

## Command line

```console
$ strongs H430
H430  'elohiym
  pronunciation: el-o-heem'
  derivation:    plural of 433;
  definition:    gods in the ordinary sense; but specifically used (in the plural thus, especially with the article) of the supreme God; occasionally applied by way of deference to magistrates; and sometimes as a superlative
  KJV usage:     angels, X exceeding, God (gods)(-dess, -ly), X (very) great, judges, X mighty.
  see also:      H433

$ strongs G26 --json
{"query":"G26","found":true,"number":"G26","padded":"G0026","language":"greek","lemma":"ἀγάπη","transliteration":"agápē","pronunciation":"ag-ah'-pay","variants":null,"derivation":"from G25;","definition":"love, i.e. affection or benevolence; specially (plural) a love-feast","usage":"(feast of) charity(-ably), dear, love.","refs":["G25"]}

$ strongs 430 --hebrew      # a bare number needs --hebrew or --greek
$ strongs H1 G3056 --json   # several numbers: one JSON object per line
$ strongs search agape      # prefix search on transliteration or Greek lemma
G26	ἀγάπη agápē	love, i.e. affection or benevolence; specially (plural) a love-feast
G27	ἀγαπητός agapētós	beloved
```

Numbers are case-insensitive and may have leading zeros. Run `strongs --help` for every option.

| Exit status | Meaning |
|---|---|
| 0 | every number was found (or the search found something) |
| 1 | a number is past the end of the dictionary or one Strong left unused, or the search found nothing |
| 2 | bad usage or an invalid number such as `X1`, `H0` or a bare `430` |
| 3 | the data files could not be read |

With `--json`, numbers that were not found print an object with `"found":false`, an `error` of
`not_found`, `unused` or `invalid_number`, and a `message`. Empty text fields are `null`.

### Where the data comes from

The binary does not embed the dictionary. It reads `hebrew.tsv` and `greek.tsv` from, in order:
the directory given with `--data DIR`, the directory in `$STRONGS_DATA`, or `./data`. Running it
from the repository root therefore just works; elsewhere, pass `--data` or set `STRONGS_DATA`.

## Library

The crate is named `strongs`. Add it from Git:

```toml
[dependencies]
strongs = { git = "https://github.com/coreyhaines31/rust-strongs", rev = "<commit sha>" }
```

```rust
use strongs::{Dictionary, Id, Language, Lookup};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let d = Dictionary::load("path/to/rust-strongs/data")?;
    let id = Id::parse("g0026")?;
    match d.lookup(id) {
        Lookup::Found(e) => println!("{} {} {}: {}", e.id, e.lemma, e.transliteration, e.definition),
        Lookup::Unused(_) | Lookup::Missing(_) => std::process::exit(1),
    }
    for e in d.search("logos", Some(Language::Greek), 5) {
        println!("{}", e.id.padded());
    }
    Ok(())
}
```

The main pieces:

- `Id::parse(text)` and `Id::parse_with(text, Some(Language::Hebrew))` normalize a number, or fail
  with `InvalidNumber { input, problem }`. `Id` displays as `H430`; `id.padded()` gives `H0430`.
  `Id` also implements `FromStr`.
- `Dictionary::load(dir)` reads the TSV files, failing with a `LoadError`;
  `Dictionary::parse(hebrew_tsv, greek_tsv)` builds one from text you already hold, with no file
  access.
- `d.lookup(id)` returns `Lookup::Found(&Entry)`, `Lookup::Unused(id)` (G2717 and G3203 to G3302)
  or `Lookup::Missing(id)`. `d.lookup_str(text, language)` parses and looks up in one call.
- `d.search(prefix, language, limit)` returns entries whose transliteration or Greek lemma starts
  with `prefix`, ignoring case, transliteration accents, and the `'` and `` ` `` marks for aleph
  and ayin.
- `Entry` has `id`, `lemma`, `transliteration`, `pronunciation`, `variants`, `derivation`,
  `definition`, `usage` (the King James renderings after Strong's ":--") and `refs`.
- `strongs::cli::run` is the whole command, with its arguments, `$STRONGS_DATA` and output
  streams passed in.

## Limits of v1

- **No Hebrew script.** The public-domain Hebrew source has transliterations only, in the
  e-text's ASCII scheme (`'elohiym`), so Hebrew entries have an empty `lemma`.
- **Strong's text only.** No Thayer, Brown-Driver-Briggs, Abbott-Smith or later expansions, and
  no word counts or verse lists.
- **Field splits follow the sources.** For Hebrew, the derivation is the text up to Strong's first
  semicolon. A few Greek entries keep their whole text in `derivation` because the source marks
  them up that way.
- **Search is prefix-only.** Greek lemmas match exactly apart from case, so `αγαπ` without accents
  does not find `ἀγάπη`; search the transliteration (`agap`) instead. There is no full-text
  search of definitions.
- **The data is read from disk.** The dictionary is not compiled into the binary, so the command
  finds it the same way blood-strongs does and needs `data/` at run time.

## Data source and license

The code is MIT licensed (see [LICENSE](LICENSE)). The data in [`data/`](data) is not: it is
Strong's public-domain text, and [`data/DATA-LICENSE.md`](data/DATA-LICENSE.md) records exactly
where it came from, how each license statement was verified, and what the conversion changed. The
files are byte-identical to the ones in blood-strongs.

- Hebrew: the CrossWire SWORD module
  [StrongsHebrew](https://www.crosswire.org/ftpmirror/pub/sword/packages/rawzip/StrongsHebrew.zip)
  1.2, marked `DistributionLicense=Public Domain` ("Strong's Exhaustive Concordance by James
  Strong ... 1890 ... Public Domain -- Copy Freely").
- Greek: [`strongsgreek.xml`](https://github.com/morphgnt/strongs-dictionary-xml) 1.9 by Ulrik
  Sandborg-Petersen, released under the Creative Commons CC0 waiver; its prologue says "Public
  Domain -- Copy Freely".

`tools/convert.py` regenerates the TSV files from those downloads.

## Related

[Scholion Bible](https://scholionbible.com) is a free study Bible.

## Other Rust church libraries

- [rust-versification](https://github.com/coreyhaines31/rust-versification): a versification mapper that converts Bible references between numbering systems
- [rust-cross-references](https://github.com/coreyhaines31/rust-cross-references): looks up public-domain Treasury of Scripture Knowledge cross references for a verse
- [rust-lectionary](https://github.com/coreyhaines31/rust-lectionary): returns the appointed readings for a date from the 1871 revision of the 1662 Book of Common Prayer Table of Lessons, as references
- [rust-liturgical-calendar](https://github.com/coreyhaines31/rust-liturgical-calendar): computes Western church-year dates and seasons for a given year
