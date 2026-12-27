#!/usr/bin/env python3
"""Convert public-domain Strong's dictionaries into the TSV files in data/.

Inputs (download them yourself; this script makes no network calls):
  --hebrew-dir  the unzipped CrossWire StrongsHebrew SWORD module (RawLD), i.e. the
                directory holding strongshebrew.dat and strongshebrew.idx
  --greek-xml   strongsgreek.xml from morphgnt/strongs-dictionary-xml

Output: data/hebrew.tsv and data/greek.tsv, one entry per line, columns:
  number  lemma  transliteration  pronunciation  variants  derivation  definition  usage  refs

Text keeps Strong's wording. Hard line wraps become single spaces, so no field holds a
tab or newline, and all text is Unicode NFC. Cross references are written as H123 or G123.
"""

import argparse
import re
import struct
import sys
import unicodedata
import xml.etree.ElementTree as ET
from pathlib import Path

HEADER = "number\tlemma\ttransliteration\tpronunciation\tvariants\tderivation\tdefinition\tusage\trefs\n"


def squash(text):
    return re.sub(r"\s+", " ", text).strip()


def trim_separators(text):
    """Variant-form text without the commas and semicolons that join it to the header."""
    return squash(text).strip(",; ")


def clean_field(text):
    # NFC turns the source's oxia accents (U+1F71) into the tonos forms (U+03AC) that
    # keyboards produce; the two are canonically equivalent, so the text is unchanged.
    text = unicodedata.normalize("NFC", squash(text))
    if "\t" in text or "\n" in text:
        raise ValueError("field holds a tab or newline")
    return text


def write_tsv(path, rows):
    with open(path, "w", encoding="utf-8", newline="\n") as out:
        out.write(HEADER)
        for row in rows:
            out.write("\t".join(clean_field(f) for f in row) + "\n")


def split_strongs_text(body):
    """Split Strong's 'derivation; definition:--KJV renderings' into three parts."""
    usage = ""
    head = body
    cut = body.find(":--")
    if cut >= 0:
        head, usage = body[:cut], body[cut + 3 :]
    derivation, definition = "", head
    semi = head.find(";")
    if semi >= 0:
        derivation, definition = head[: semi + 1], head[semi + 1 :]
    return derivation.strip(), definition.strip(), usage.strip()


def convert_hebrew(module_dir):
    idx = (module_dir / "strongshebrew.idx").read_bytes()
    dat = (module_dir / "strongshebrew.dat").read_bytes()
    rows = []
    for i in range(1, len(idx) // 6):  # record 0 is the module's prologue
        offset, size = struct.unpack("<IH", idx[i * 6 : i * 6 + 6])
        raw = dat[offset : offset + size]
        # The e-text is ASCII apart from one stray 0x8A byte in H2040 ("break, &\x8a destroy").
        # It is not a character in any Strong's edition, so drop it rather than guess a glyph.
        raw = raw.replace(b"&\x8a ", b"")
        text = raw.decode("ascii").replace("\r", "")
        lines = text.split("\n")
        key = int(lines[0].rstrip("\\"))
        m = re.match(r"^\s*(\d+)\s+(.*)$", lines[1])
        if not m:
            raise ValueError(f"H{key}: unexpected header {lines[1]!r}")
        # The entry key is authoritative: the e-text header of 08483 misprints its number as 8383.
        if int(m.group(1)) != key and key != 8483:
            raise ValueError(f"H{key}: header number {m.group(1)} does not match")
        parts = re.split(r"\s{2,}", m.group(2).strip(), maxsplit=1)
        translit = parts[0]
        pron = parts[1] if len(parts) > 1 else ""
        # A few headers add other forms after the pronunciation: "el-o'-ah; rarely (shortened) ...".
        pron, _, variants = pron.partition("; ")
        refs, body_lines = [], []
        for line in lines[2:]:
            see = re.match(r"^\s*see (HEBREW|GREEK) for (\d+)\s*$", line)
            if see:
                refs.append(("H" if see.group(1) == "HEBREW" else "G") + str(int(see.group(2))))
            else:
                body_lines.append(line)
        derivation, definition, usage = split_strongs_text(squash(" ".join(body_lines)))
        rows.append((f"H{key}", "", translit, pron, variants, derivation, definition, usage, ",".join(refs)))
    return rows


def render(elem, refs):
    """Text of an element with inline Greek, pronunciations, and references flattened."""
    out = [elem.text or ""]
    for child in elem:
        out.append(render_inline(child, refs))
        out.append(child.tail or "")
    return "".join(out)


def render_inline(child, refs):
    if child.tag == "strongsref":
        ref = ("H" if child.get("language") == "HEBREW" else "G") + str(int(child.get("strongs")))
        refs.append(ref)
        return ref
    if child.tag == "greek":
        return child.get("unicode")
    if child.tag == "pronunciation":
        return child.get("strongs")
    if child.tag == "latin":
        return render(child, refs)
    raise ValueError(f"unexpected inline element <{child.tag}>")


CONTENT_TAGS = ("strongs_derivation", "strongs_def", "kjv_def")


def convert_greek(xml_path):
    root = ET.parse(xml_path).getroot()
    rows = []
    for entry in root.iter("entry"):
        key = int(entry.get("strongs"))
        children = list(entry)
        first = next((i for i, c in enumerate(children) if c.tag in CONTENT_TAGS), len(children))
        header, content = children[:first], children[first:]
        refs = []
        lemma = translit = pron = ""
        variants = []
        definition_parts = []
        # Header: <strongs>N</strongs> <greek/> <pronunciation/>, then any variant forms
        # ("or <greek/> <pronunciation/>") up to the derivation.
        for child in header:
            if child.tag == "strongs":
                if squash(child.tail or "") == "Not Used":
                    definition_parts.append("Not Used")
                    continue
            elif child.tag == "greek" and not lemma:
                lemma, translit = child.get("unicode"), child.get("translit")
            elif child.tag == "pronunciation" and not pron and lemma:
                pron = child.get("strongs")
            else:
                variants.append(render_inline(child, refs))
            if pron or child.tag == "pronunciation":
                variants.append(child.tail or "")
            elif squash(child.tail or ""):
                raise ValueError(f"G{key}: unexpected header text {child.tail!r}")
        parts = {"derivation": [], "definition": definition_parts, "usage": []}
        bucket = "derivation"
        for child in content:
            if child.tag == "strongs_derivation":
                parts["derivation"].append(render(child, refs))
                bucket = "definition"
            elif child.tag == "strongs_def":
                parts["definition"].append(render(child, refs))
                bucket = "usage"
            elif child.tag == "kjv_def":
                parts["usage"].append(render(child, refs))
                bucket = "usage"
            else:
                parts[bucket].append(render_inline(child, refs))
            parts[bucket].append(child.tail or "")
        derivation = squash("".join(parts["derivation"]))
        definition = squash("".join(parts["definition"]))
        usage = squash("".join(parts["usage"]))
        for lead in (":--", "--"):
            if usage.startswith(lead):
                usage = usage[len(lead) :].lstrip()
                break
        if definition.endswith(":"):
            definition = definition[:-1].rstrip()
        unique_refs = list(dict.fromkeys(refs))
        rows.append(
            (f"G{key}", lemma, translit, pron, trim_separators("".join(variants)), derivation, definition, usage, ",".join(unique_refs))
        )
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--hebrew-dir", required=True, type=Path)
    ap.add_argument("--greek-xml", required=True, type=Path)
    ap.add_argument("--out", default=Path(__file__).resolve().parent.parent / "data", type=Path)
    args = ap.parse_args()
    hebrew = convert_hebrew(args.hebrew_dir)
    greek = convert_greek(args.greek_xml)
    args.out.mkdir(parents=True, exist_ok=True)
    write_tsv(args.out / "hebrew.tsv", hebrew)
    write_tsv(args.out / "greek.tsv", greek)
    print(f"hebrew: {len(hebrew)} entries, greek: {len(greek)} entries", file=sys.stderr)


if __name__ == "__main__":
    main()
