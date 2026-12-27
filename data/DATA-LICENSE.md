# Data license and sources

The files in this directory are **not** covered by the project's MIT license. They are
public-domain text from James Strong's *Exhaustive Concordance of the Bible* (1890),
"Dictionary of the Hebrew Bible" and "Dictionary of the Greek Testament", converted to
tab-separated text by `tools/convert.py`. No later lexicon (Thayer, Brown-Driver-Briggs,
Abbott-Smith, or modern expansions of Strong's) is included, and no Bible verse text is
included.

## hebrew.tsv

- Source: CrossWire SWORD module `StrongsHebrew`, version 1.2,
  <https://www.crosswire.org/ftpmirror/pub/sword/packages/rawzip/StrongsHebrew.zip>
  (downloaded 2026-12-27, SHA-256
  `51bd1f67e8730ce60ce3ad601faa53e79110f24f695d88f85d914c153204d0e0`).
- License: public domain. Verified in the module's `mods.d/strongshebrew.conf`, which says
  `DistributionLicense=Public Domain` and "Dictionaries of Hebrew and Greek Words taken from
  Strong's Exhaustive Concordance by James Strong, S.T.D., LL.D. 1890 ... Public Domain --
  Copy Freely", and in the bundled `strongs.doc` and the prologue of `strongshebrew.dat`,
  which carry the same "Public Domain -- Copy Freely" statement. The e-text was produced by
  Michael Grier (1996) and distributed by the Bible Foundation (bf.org).
- Entries: H1 to H8674.

## greek.tsv

- Source: `strongsgreek.xml` from <https://github.com/morphgnt/strongs-dictionary-xml>,
  version 1.9, commit `dd6758b82f46b620804a8ea677d715844679eea1` (downloaded 2026-12-27,
  SHA-256 `91474213b208a4e487d35f85c10e5c90737acc69082dad15dec5431406003545`).
- License: public domain / CC0. Verified in the repository's `README.md` ("Released under
  the Creative Commons CC0 waiver ... Ulrik Sandborg-Petersen has waived all copyright and
  related or neighboring rights to Strong's Dictionary in XML with real Greek") and in the
  XML prologue ("Public Domain -- Copy Freely"). CC0 text:
  <https://creativecommons.org/publicdomain/zero/1.0/>.
- Entries: G1 to G5624, including the numbers Strong left unused (G2717 and G3203 to
  G3302), which have the definition "Not Used".

The openscriptures/strongs files were deliberately not used: their headers release the
corrected edition under GPL 3.0, which is not public domain.

## Format

UTF-8, LF line endings, one header row, then one entry per line in number order. Columns:

| Column | Meaning |
|---|---|
| `number` | `H430` or `G26`, without leading zeros |
| `lemma` | the word in Greek script; empty for Hebrew, because the public-domain Hebrew source has no Hebrew script |
| `transliteration` | Strong's transliteration (Hebrew, in the e-text's ASCII scheme) or the SBL-style transliteration (Greek) |
| `pronunciation` | Strong's pronunciation guide |
| `variants` | other forms Strong lists in the entry's heading, such as "or ἀπώθομαι ap-o'-thom-ahee" |
| `derivation` | Strong's derivation |
| `definition` | Strong's definition |
| `usage` | Strong's list after ":--" of how the King James Version renders the word, plus any note that follows it |
| `refs` | other Strong's numbers the entry points to, comma-separated |

## Changes made in conversion

- Hard line wraps and runs of spaces became single spaces. Wording is unchanged.
- All text is Unicode NFC. This turns the Greek source's oxia accents (such as U+1F79) into
  the canonically equivalent tonos forms (U+03CC) that keyboards type.
- Hebrew: the `see HEBREW for 0410` lines became the `refs` column. The derivation is the
  text up to Strong's first semicolon, the definition is the rest up to ":--", and the
  usage is what follows ":--". Entries without a semicolon have an empty derivation.
- Hebrew: one stray byte 0x8A in H2040 ("break, & destroy") was dropped; it is not a
  character in Strong's text. The heading of H8483 misprints its number as 8383; the entry
  is filed under 8483, its key in the module.
- Greek: the XML's `strongs_derivation`, `strongs_def` and `kjv_def` elements became the
  derivation, definition and usage columns. Inline Greek words became their Unicode form,
  and cross references became `G25` or `H1`. Some entries in the source put their whole
  text in the derivation element; those keep an empty definition.

## Regenerating

```sh
curl -fsSLO https://www.crosswire.org/ftpmirror/pub/sword/packages/rawzip/StrongsHebrew.zip
unzip -d hebrew StrongsHebrew.zip
curl -fsSLO https://raw.githubusercontent.com/morphgnt/strongs-dictionary-xml/master/strongsgreek.xml
python3 tools/convert.py \
  --hebrew-dir hebrew/modules/lexdict/rawld/strongshebrew \
  --greek-xml strongsgreek.xml
```
