#!/usr/bin/env python3
"""Whose work is in the game, and under which licence: crates/app/src/ship/licences.txt.

  tools/licences.py          writes the file
  tools/licences.py --check  fails when it is not what Cargo.lock asks for

The file goes into the program and lies beside it in every package.
It covers what is linked on all three systems, the typefaces, the announcer's free voice as CREDITS.md
has it, and tools/licences/*.txt for what is no crate. A line "# " is a licence, "- " is who it is for.
"""

import json
import re
import subprocess
import sys
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/app/src/ship/licences.txt"
TARGETS = ["x86_64-pc-windows-gnu", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin"]
WIDTH = 96

# The licence taken where a crate offers a choice: the shortest first.
CHOICE = ["MIT", "Zlib", "ISC", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "BSL-1.0", "Unicode-3.0", "Apache-2.0"]
NAMES = {
    "MIT": "MIT License",
    "Zlib": "zlib License",
    "ISC": "ISC License",
    "BSD-2-Clause": "BSD 2-Clause License",
    "BSD-3-Clause": "BSD 3-Clause License",
    "BSL-1.0": "Boost Software License 1.0",
    "Unicode-3.0": "Unicode License 3.0",
    "Apache-2.0": "Apache License 2.0",
    "OFL-1.1": "SIL Open Font License 1.1",
}
# Where the terms begin. What stands before is whose they are.
TERMS = {
    "MIT": "Permission is hereby granted, free of charge",
    "Zlib": "This software is provided 'as-is'",
    "ISC": "Permission to use, copy, modify, and",
    "BSD-2-Clause": "Redistribution and use in source and binary forms",
    "BSD-3-Clause": "Redistribution and use in source and binary forms",
    "BSL-1.0": "Permission is hereby granted, free of charge",
    "Unicode-3.0": "NOTICE TO USER: Carefully read",
    "Apache-2.0": "Apache License Version 2.0, January 2004",
    "OFL-1.1": "SIL OPEN FONT LICENSE Version 1.1",
}
# Where they end, for those that others add something of their own to.
ENDS = {"MIT": r"DEALINGS\s+IN\s+(THE|THIS)\s+SOFTWARE\.?", "Apache-2.0": r"END OF TERMS AND CONDITIONS"}
# Notices in tools/licences that are only for what one of our own crates compiles in.
ONLY_WITH = {"SDL 3": "aim-sdl"}
LICENCE_FILE = re.compile(r"(?i)^(licen[sc]e|copying|copyright|notice)")


def cargo(*args):
    out = subprocess.run(["cargo", *args, "--locked"], cwd=ROOT, capture_output=True, text=True)
    if out.returncode:
        sys.exit(out.stderr)
    return out.stdout


def linked():
    """Every crate that ends up in a program, as cargo describes it."""
    known = {(p["name"], p["version"]): p for p in json.loads(cargo("metadata", "--format-version=1"))["packages"]}
    found = set()
    for target in TARGETS:
        tree = cargo("tree", "-p=instagib", f"--target={target}", "-e=normal,no-proc-macro", "--prefix=none", "-f={p}")
        for line in tree.splitlines():
            name, version = line.split()[:2]
            found.add((name, version.removeprefix("v")))
    return [known[k] for k in sorted(found)]


def chosen(expression):
    """The licences to give for an SPDX expression: one of a choice, all of an "AND"."""
    parts = re.split(r"\s+AND\s+", expression.replace("(", "").replace(")", ""))
    picked = []
    for part in parts:
        offers = [o.removesuffix(" WITH LLVM-exception").strip() for o in re.split(r"\s+OR\s+|/", part)]
        best = next((c for c in CHOICE if c in offers), None)
        if best is None:
            sys.exit(f"no known licence in {expression!r}: add it to tools/licences.py")
        picked.append(best)
    return picked


def split(licence, text):
    """(what stands before, the terms, what stands after), or None when it is another licence."""
    # Words may be broken over lines anywhere, and quotes come in several kinds.
    pattern = r"\s+".join(re.escape(w) for w in TERMS[licence].split()).replace("'as\\-is'", "['‘\"`]+as[- ]is['’\"]+")
    at = re.search(pattern, text, re.I)
    if not at:
        return None
    end = re.search(ENDS[licence], text[at.start() :]) if licence in ENDS else None
    cut = at.start() + end.end() if end else len(text)
    return text[: at.start()], text[at.start() : cut], text[cut:]


def owners(head):
    lines = [re.sub(r"^[\s*/#=-]+|[\s*/#=-]+$", "", line) for line in head.splitlines()]
    said = re.compile(r"(?i)(portions )?copyright (?!and permission)|\(c\)|©|SPDX-FileCopyrightText|with reserved")
    return list(dict.fromkeys(line for line in lines if said.match(line)))


def files_of(package):
    """The licence files by name."""
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.match(f.name))
    return {f.name: f.read_text(errors="replace") for f in files}


class Book:
    """All terms, each once, and whose they are."""

    def __init__(self):
        self.pages = {}
        self.more = []

    def add_alone(self, title, text):
        self.more += [f"# {title}", ""] + paragraphs(text) + [""]

    def add(self, licence, who, parts, others=""):
        head, terms, rest = parts
        # The other half of a choice between two licences says nothing about whose it is.
        rest = re.sub(r"(?s)Apache License\s+Version 2\.0.*END OF TERMS AND CONDITIONS", "", rest)
        # How to use the Apache licence for a work of one's own.
        rest = re.sub(r"(?s)APPENDIX:.*limitations under the License\.", "", rest)
        if owners(rest):
            self.add_alone(who, rest)
        # Small differences in commas and line ends make no other licence.
        key = (licence, re.sub(r"\W+", "", terms).lower())
        page = self.pages.setdefault(key, {"terms": terms, "whose": {}})
        page["whose"].setdefault(tuple(owners(head + others)), []).append(who)

    def text(self):
        order = list(NAMES)
        out = []
        for (licence, _), page in sorted(self.pages.items(), key=lambda p: (order.index(p[0][0]), -len(p[1]["whose"]))):
            out += [f"# {NAMES[licence]}", ""]
            for whose, who in sorted(page["whose"].items(), key=lambda w: w[1][0].lower()):
                # A name and its version stay on one line.
                names = ", ".join(w.replace(" ", "\u00a0") for w in who)
                lines = textwrap.wrap(names, WIDTH, initial_indent="- ", subsequent_indent="- ", break_on_hyphens=False)
                out += [line.replace("\u00a0", " ") for line in lines]
                out += [line for w in whose for line in textwrap.wrap(w, WIDTH)] + [""]
            out += paragraphs(page["terms"]) + [""]
        return "\n".join(out + self.more).rstrip() + "\n"


def paragraphs(text):
    """The text with its own line ends, long lines broken."""
    out = []
    for line in text.strip().splitlines():
        line = line.rstrip().expandtabs(4)
        indent = line[: len(line) - len(line.lstrip())]
        out += textwrap.wrap(line, WIDTH, subsequent_indent=indent, break_on_hyphens=False) or [""]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(out)).split("\n")


def add_crates(book, packages):
    """Returns the usual words of each licence."""
    texts = {p["id"]: files_of(p) for p in packages}
    # What a crate without a file of its own is under: the same words as everybody else's.
    usual = {}
    for p in packages:
        for licence in chosen(p["license"]):
            for text in texts[p["id"]].values():
                if (parts := split(licence, text)) and licence not in usual:
                    usual[licence] = parts[1]
    for p in packages:
        who = f'{p["name"]} {p["version"]}'
        for licence in chosen(p["license"]):
            files = texts[p["id"]]
            found = [parts for text in files.values() if (parts := split(licence, text))]
            if not found:
                by = ", ".join(re.sub(r"\s*<.*?>", "", a) for a in p["authors"]) or f'The {p["name"]} authors'
                found = [(f"Copyright (c) {by}", usual[licence], "")]
            book.add(licence, who, found[0], "\n" + files.get("LICENSE-THIRD-PARTY", ""))
    return usual


def add_name_fonts(book, usual):
    """The fonts a name can be written in, from the table beside them."""
    table = ROOT / "assets/fonts/names/LICENSES.md"
    rows = re.findall(r"(?m)^\| (\w+) \| (.+?) \| (.+?) \| (.+?) \|$", table.read_text()) if table.exists() else []
    fonts = {f.stem for f in table.parent.glob("*.ttf")}
    if fonts != {row[0] for row in rows if row[0] != "File"}:
        sys.exit(f"{table.relative_to(ROOT)} does not name the fonts beside it")
    names = {"SIL OFL 1.1": "OFL-1.1", "Apache 2.0": "Apache-2.0"}
    for _, name, whose, licence in rows[1:]:
        book.add(names[licence], f"{name} (font)", (f"Copyright {whose}", usual[names[licence]], ""))


def build():
    book = Book()
    packages = linked()
    usual = add_crates(book, [p for p in packages if p["source"]])
    # One file for both of them.
    fonts = split("OFL-1.1", (ROOT / "assets/fonts/OFL.txt").read_text())
    book.add("OFL-1.1", "Sofia Sans Condensed, BBH Bogle (fonts)", fonts)
    add_name_fonts(book, {**usual, "OFL-1.1": fonts[1]})
    voice = re.search(r"(?ms)^## Announcer\n(.*?)^## ", (ROOT / "CREDITS.md").read_text())
    if not voice:
        sys.exit("CREDITS.md has no announcer any more: see tools/licences.py")
    words = re.sub(r"\n(?=[^\n-])", " ", voice.group(1).strip())
    book.add_alone("Announcer", re.sub(r"\[(.*?)\]\((.*?)\)", r"\1 (\2)", re.sub(r" {2,}", " ", words)))
    for extra in sorted((ROOT / "tools/licences").glob("*.txt")):
        if extra.stem in ONLY_WITH and all(p["name"] != ONLY_WITH[extra.stem] for p in packages):
            continue
        text = extra.read_text()
        parts = split("MIT", text)
        if parts and not parts[2].strip():
            book.add("MIT", extra.stem, parts)
        else:
            book.add_alone(extra.stem, text)
    return book.text()


def main():
    text = build()
    if "--check" not in sys.argv:
        OUT.write_text(text)
    elif not OUT.exists() or OUT.read_text() != text:
        sys.exit(f"{OUT.relative_to(ROOT)} is out of date: run tools/licences.py")


main()
