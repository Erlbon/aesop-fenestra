#!/usr/bin/env python3
"""Generate the third-party notices shipped with the Windows release binary.

Usage: python scripts/third_party_notices.py OUTPUT [SUPPLEMENT_DIR]

Reads `cargo metadata` (locked, offline, default features, normal dependencies
only, filtered to x86_64-pc-windows-msvc), the licence files in the local cargo
registry sources, the FFmpeg recipe and tarball, and THIRD_PARTY_NOTICES.md.
SUPPLEMENT_DIR (default scripts/third_party_texts) holds licence texts that
published crates do not ship: <crate>.txt, <SPDX id with spaces as _>.txt, and
Skia-and-bundled-libraries.txt. The output is written even when something is
unresolved; the exit status is then 1 and the problems are named on stderr.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import tarfile
import textwrap
from pathlib import Path

TARGET = "x86_64-pc-windows-msvc"
REPO = Path(__file__).resolve().parent.parent
RECIPE = "scripts/build_ffmpeg_static.sh"
SKIA_TEXTS = "Skia-and-bundled-libraries"
LIBRARY_TEXTS = (
    "LICENSE-GPL-2.0-with-Classpath-exception.txt",
    "LICENSE-Apache-2.0.txt",
    "LICENSE-BSD-3-Clause-java.time.txt",
    "LICENSE-W3C-Software-2002.txt",
    "NOTICE",
    "NOTICE-ojluni",
)

PREFERENCE = [
    "MIT", "0BSD", "ISC", "Zlib", "BSD-2-Clause", "BSD-3-Clause", "Unlicense",
    "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "Unicode-3.0", "CC0-1.0",
    "CDLA-Permissive-2.0", "MPL-2.0",
]
RANK = {name: i for i, name in enumerate(PREFERENCE)}
SKIP_DIRS = {"tests", "test", "examples", "benches", "target", ".git", "testdata", "fixtures", "sqlcipher"}
LICENCE_WORDS = ("LICEN", "COPYING", "NOTICE", "UNLICENSE", "PATENTS")
CODE_SUFFIXES = (".RS", ".PY", ".JS", ".H", ".C", ".TS", ".TOML")

problems = []
groups = {}


def normalise(text):
    lines = [line.rstrip() for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
    return "\n".join(lines).strip("\n")


def add_text(text, owner, label):
    entry = groups.setdefault(normalise(text), {"owners": set(), "labels": set()})
    entry["owners"].add(owner)
    entry["labels"].add(label)


def parse_expression(expr):
    tokens = re.findall(r"\(|\)|[^\s()]+", expr.replace("/", " OR "))
    pos = 0

    def take():
        nonlocal pos
        pos += 1
        return tokens[pos - 1]

    def peek():
        return tokens[pos] if pos < len(tokens) else None

    def parse_or():
        parts = [parse_and()]
        while peek() == "OR":
            take()
            parts.append(parse_and())
        return parts[0] if len(parts) == 1 else ("or", parts)

    def parse_and():
        parts = [parse_atom()]
        while peek() == "AND":
            take()
            parts.append(parse_atom())
        return parts[0] if len(parts) == 1 else ("and", parts)

    def parse_atom():
        if peek() == "(":
            take()
            node = parse_or()
            take()
            return node
        name = take()
        if peek() == "WITH":
            take()
            name += " WITH " + take()
        return ("leaf", name)

    return parse_or()


def choose(node, available):
    kind, value = node
    if kind == "leaf":
        return [value], (0 if available(value) else 1, RANK.get(value, 99))
    results = [choose(child, available) for child in value]
    if kind == "or":
        return min(results, key=lambda r: r[1])
    leaves = [leaf for r in results for leaf in r[0]]
    return leaves, (sum(r[1][0] for r in results), max(r[1][1] for r in results))


def runtime_packages():
    out = subprocess.run(
        ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
         "--filter-platform", TARGET],
        cwd=REPO, capture_output=True, check=True, encoding="utf-8",
    ).stdout
    meta = json.loads(out)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    seen = set()
    stack = [root]
    while stack:
        pid = stack.pop()
        if pid in seen:
            continue
        seen.add(pid)
        if any("proc-macro" in t["kind"] for t in packages[pid]["targets"]):
            continue
        for dep in nodes[pid]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    found = [
        packages[pid] for pid in seen
        if pid != root and not any("proc-macro" in t["kind"] for t in packages[pid]["targets"])
    ]
    return sorted(found, key=lambda p: (p["name"], p["version"])), packages[root]


def licence_files(crate_dir):
    found = []
    for root, dirs, files in os.walk(crate_dir):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in sorted(files):
            upper = name.upper()
            if any(w in upper for w in LICENCE_WORDS) and not upper.endswith(CODE_SUFFIXES):
                found.append(Path(root) / name)
    return found


def read_text(path):
    return Path(path).read_text(encoding="utf-8", errors="replace")


def crate_section(packages, supplement):
    rows = []
    mpl = []

    def supplement_text(*names):
        for name in names:
            path = supplement / (name.replace(" ", "_") + ".txt")
            if path.is_file():
                return read_text(path), path.name
        return None

    for pkg in packages:
        ident = f"{pkg['name']} {pkg['version']}"
        expr = pkg["license"]
        if not expr:
            problems.append(f"{ident}: no licence expression in Cargo.toml")
            continue
        files = licence_files(Path(pkg["manifest_path"]).parent)
        own = supplement_text(pkg["name"])
        node = parse_expression(expr)
        leaves, _ = choose(
            node, lambda leaf: bool(files) or own is not None or supplement_text(leaf) is not None
        )
        unknown = [leaf for leaf in leaves if leaf not in RANK]
        if unknown:
            problems.append(f"{ident}: unknown licence {', '.join(unknown)} in '{expr}'")
        note = ""
        if files:
            crate_dir = Path(pkg["manifest_path"]).parent
            for path in files:
                add_text(read_text(path), ident, path.relative_to(crate_dir).as_posix())
        else:
            texts = [own] if own else [supplement_text(leaf) for leaf in leaves]
            if None in texts:
                missing = [leaf for leaf, t in zip(leaves, texts) if t is None] or leaves
                problems.append(f"{ident}: no licence file in the crate and no supplement text for {', '.join(missing)}")
            else:
                for text, label in texts:
                    add_text(text, ident, "supplement " + label)
                note = "no licence file in the published crate; " + (
                    "text from its source repository" if own else "standard text used")
        if "MPL-2.0" in leaves:
            mpl.append(pkg)
        rows.append((ident, expr, " + ".join(leaves), note))
    return rows, mpl


def ffmpeg_section():
    recipe = (REPO / RECIPE).read_text(encoding="utf-8")
    version = re.search(r'^FFMPEG_VERSION="([^"]+)"', recipe, re.M).group(1)
    sha256 = re.search(r'^FFMPEG_SHA256="([0-9a-f]{64})"', recipe, re.M).group(1)
    url = re.search(r'^FFMPEG_URL="([^"]+)"', recipe, re.M).group(1).replace("${FFMPEG_VERSION}", version)
    flags = [
        line.strip() for line in
        re.search(r"^FFMPEG_FLAGS=\(\n(.*?)^\)", recipe, re.M | re.S).group(1).splitlines()
    ]
    owner = f"FFmpeg {version}"
    if any(f in ("--enable-gpl", "--enable-version3", "--enable-nonfree") for f in flags):
        problems.append(f"{owner}: the recipe enables GPL, version3 or nonfree; this is not an LGPL build")

    cache = Path(os.environ.get("AESOP_FENESTRA_FFMPEG_CACHE_DIR") or Path.home() / ".cache" / "aesopfenestra-ffmpeg")
    tarball = cache / "tarballs" / f"ffmpeg-{version}.tar.xz"
    if not tarball.is_file() or hashlib.sha256(tarball.read_bytes()).hexdigest() != sha256:
        problems.append(f"{owner}: {tarball} missing or its SHA-256 differs from the recipe")
    else:
        with tarfile.open(tarball) as tar:
            for name in ("COPYING.LGPLv2.1", "CREDITS"):
                add_text(tar.extractfile(f"ffmpeg-{version}/{name}").read().decode("utf-8"), owner, name)

    pointer = cache / f"current-{TARGET}"
    prefix = Path(pointer.read_text().strip()) if pointer.is_file() else cache / "missing"
    for lib in ("avcodec", "avformat", "avutil", "swresample"):
        archive = prefix / "lib" / f"lib{lib}.a"
        claim = f"lib{lib} license: LGPL version 2.1 or later".encode()
        if not archive.is_file() or claim not in archive.read_bytes():
            problems.append(f"{owner}: {archive} is missing or does not report 'LGPL version 2.1 or later'")

    flag_lines = textwrap.fill(
        " ".join(flags), 76, initial_indent="    ", subsequent_indent="    ",
        break_on_hyphens=False, break_long_words=False,
    )
    return f"""FFmpeg {version}  (LGPL-2.1-or-later)
{'-' * 40}
FFmpeg is linked statically into the executable (libavcodec, libavformat,
libavutil, libswresample).

Licence: GNU Lesser General Public License, version 2.1 or later. The recipe
below configures FFmpeg without --enable-gpl, --enable-version3 and
--enable-nonfree and without any external library (--disable-autodetect), and
the four static libraries built from it report "LGPL version 2.1 or later".
The LGPL-2.1 text and the FFmpeg CREDITS file are reproduced below, taken from
the source tarball.

Source: {url}
SHA-256: {sha256}
Build recipe in the Aesop Fenestra source: {RECIPE}
(driven on Windows by scripts/build_ffmpeg_static.ps1). FFmpeg is built
unmodified from that tarball
with these configure flags (the script adds --disable-x86asm when neither nasm
nor yasm is installed, and --toolchain=msvc for this target):
{flag_lines}

Aesop Fenestra itself is GPL-3.0-only and its complete source, including the recipe
above, is available from https://github.com/Erlbon/aesop-fenestra, so the
executable can be rebuilt with a modified FFmpeg.
"""


def sqlite_section(packages):
    pkg = next(p for p in packages if p["name"] == "libsqlite3-sys")
    source = (Path(pkg["manifest_path"]).parent / "sqlite3" / "sqlite3.c").read_text(encoding="utf-8", errors="replace")
    version = re.search(r'^#define SQLITE_VERSION\s+"([^"]+)"', source, re.M).group(1)
    dedication = re.search(r"The author disclaims copyright.*?never taking more than you give\.", source, re.S)
    if not dedication:
        problems.append("SQLite: the public-domain dedication was not found in sqlite3.c")
        return ""
    quoted = "\n".join(("    " + re.sub(r"^\*\*\s?", "", line)).rstrip() for line in dedication.group(0).splitlines())
    return f"""SQLite {version}  (public domain)
{'-' * 40}
The sqlite3.c amalgamation bundled in {pkg['name']} {pkg['version']} (feature
"bundled" of rusqlite) is compiled into the executable. SQLite's own source
carries this dedication instead of a licence:

{quoted}

"""


def build_text():
    packages, root = runtime_packages()
    supplement = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).resolve().parent / "third_party_texts"
    rows, mpl = crate_section(packages, supplement)

    ffmpeg = ffmpeg_section()
    sqlite = sqlite_section(packages)

    skia_path = supplement / (SKIA_TEXTS + ".txt")
    if skia_path.is_file():
        add_text(read_text(skia_path), "Skia and bundled native libraries", skia_path.name)
    else:
        problems.append(f"Skia: supplement text {SKIA_TEXTS}.txt (Skia LICENSE and bundled third-party licences) is missing")

    own = (REPO / "THIRD_PARTY_NOTICES.md").read_text(encoding="utf-8")
    for name in ("LICENSE.txt", "LICENSE-APACHE.txt"):
        add_text((REPO / "assets" / "fonts" / name).read_text(encoding="utf-8"), "Roboto fonts (assets/fonts)", "assets/fonts/" + name)
    for name in LIBRARY_TEXTS:
        add_text((REPO / "java-library" / name).read_text(encoding="utf-8"), "Android's Java library (java-library)", "java-library/" + name)

    out = []
    if problems:
        out.append("INCOMPLETE - DO NOT SHIP. Unresolved:\n" + "\n".join("  - " + p for p in problems) + "\n")
    out.append(f"""THIRD-PARTY NOTICES for Aesop Fenestra {root['version']} (Windows x86_64, {TARGET})
{'=' * 78}

Aesop Fenestra is licensed under GPL-3.0-only (see LICENSE). The executable
statically contains the third-party software listed below. This file lists the
Rust crates linked into it with the default feature set (normal dependencies
only, no build-time or dev-only crates, no procedural macros) and the native
code built into it, followed by every licence text once, with the components
it applies to.

Where a crate offers a choice of licences ("A OR B"), the permissive option
named in the "Chosen" column is the one used; all licence files the crate
ships are reproduced anyway.

PART 1 - NOTICES MAINTAINED IN THE AESOP FENESTRA SOURCE (THIRD_PARTY_NOTICES.md)
{'=' * 78}

{own.strip()}

PART 2 - NATIVE COMPONENTS
{'=' * 78}

{ffmpeg}
{sqlite}{skia_text()}ring (BoringSSL-derived code)
{'-' * 40}
The ring crate carries C and assembly code derived from BoringSSL (Apache-2.0
and ISC), fiat-crypto code and an once_cell polyfill; their licence files are
included in the licence texts of PART 4 under "ring".

PART 3 - RUST CRATES ({len(rows)})
{'=' * 78}
""")
    for ident, expr, chosen, note in rows:
        out.append(f"{ident}\n    Licence: {expr}\n    Chosen: {chosen}" + (f"\n    Note: {note}" if note else "") + "\n")
    if mpl:
        names = ", ".join(f"{p['name']} {p['version']}" for p in mpl)
        out.append(f"""
MPL-2.0 source availability
{'-' * 40}
These crates are under the Mozilla Public License 2.0: {names}.
They are used unmodified, as published on crates.io. Their Source Code Form is
available at https://crates.io/crates/<name>/<version> and from
{mpl[0]['repository']}. Aesop Fenestra's own source (GPL-3.0-only) pins them in
Cargo.lock.
""")

    out.append(f"\nPART 4 - LICENCE TEXTS\n{'=' * 78}\n")
    ordered = sorted(groups.items(), key=lambda kv: (sorted(kv[1]["owners"])[0], kv[0]))
    for number, (text, entry) in enumerate(ordered, 1):
        owners = textwrap.fill(", ".join(sorted(entry["owners"])), 78, initial_indent="  ", subsequent_indent="  ")
        out.append(f"{'-' * 78}\nText {number} of {len(ordered)}  (file: {', '.join(sorted(entry['labels']))})\nApplies to:\n{owners}\n{'-' * 78}\n\n{text}\n")
    return "\n".join(out)


def skia_text():
    return f"""Skia (BSD-3-Clause) and the libraries built into it
{'-' * 40}
The skia-safe and skia-bindings crates link a static Skia library, built from
https://github.com/rust-skia/skia at the tag that skia-bindings names in its
Cargo.toml. Skia's licence and those of the third-party
libraries compiled into that library are reproduced in PART 4 (file
{SKIA_TEXTS}.txt).

"""


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    result = build_text()
    Path(sys.argv[1]).parent.mkdir(parents=True, exist_ok=True)
    Path(sys.argv[1]).write_text(result, encoding="utf-8", newline="\n")
    if problems:
        print("UNRESOLVED:\n" + "\n".join("  - " + p for p in problems), file=sys.stderr)
        sys.exit(1)
