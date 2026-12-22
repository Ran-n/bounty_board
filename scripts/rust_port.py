#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 10:23:03.892667
Revised: 2026/12/21 21:20:43.035318

How far the Rust rewrite has come (docs/rust-rewrite.md, "Tests" and "Parity checklist"):

    uv run python scripts/rust_port.py tests        # Python tests with no Rust counterpart yet
    uv run python scripts/rust_port.py tests --path "tests/adapters/tcg_plus"   # only those under a path or glob
    uv run python scripts/rust_port.py checklist    # write the user guide's checklist in docs/parity.md

``tests`` reads every ``def test_*`` under ``tests/`` and every Rust test under ``crates/``. A Python test is
ported when a Rust test has its name, the ``test_`` prefix taken off, after one of the Rust suite's type
prefixes (``test_``, ``unit_``, ``regression_``, ``lifecycle_``, ``entry_point_``, ``property_``, ``rendered_``,
``golden_``); a name several Python files use needs as many Rust tests. ``scripts/rust_port_exempt.txt`` lists
those with no Rust counterpart, each with its reason.
``--strict`` exits 1 while any is left, which the parity sign-off requires. ``--path`` limits the report (and
``--strict``) to the Python test files under a folder or matching a glob, relative to the repository
(``tests/adapters/tcg_plus``, ``tests/adapters/test_http_*.py``): what a batch's checker asks after a port. A
path no Python test is under exits 1, so a mistyped one can't pass for "all ported".

``checklist`` lists every paragraph of the user guide under its heading, with its bold terms, as a box to tick
with evidence (a test name or a baseline), in the generated part of ``docs/parity.md``. Run again after the guide
changes: a ticked line whose paragraph is unchanged keeps its tick and evidence; the rest of the file is left as it
is.
"""

import argparse
import ast
import logging
import re
import sys
from collections import Counter
from fnmatch import fnmatchcase
from pathlib import Path, PurePosixPath

logger = logging.getLogger("bounty_board.scripts.rust_port")

ROOT = Path(__file__).resolve().parent.parent
PREFIXES = ("test", "unit", "regression", "lifecycle", "entry_point", "property", "rendered", "golden")
RUST_TEST = re.compile(rf"\bfn ((?:{'|'.join(PREFIXES)})_\w+)\s*\(")
EXEMPT = ROOT / "scripts" / "rust_port_exempt.txt"
EXEMPT_BATCHES = ROOT / "scripts" / "rust_port_exempt"
"""One file per build batch (``<batch>.txt``), so batches built side by side never edit one file."""
GUIDE = ROOT / "docs" / "user-guide.md"
CHECKLIST = ROOT / "docs" / "parity.md"
CHECKLIST_START = "<!-- generated: checklist -->"
CHECKLIST_END = "<!-- end generated: checklist -->"
BOLD = re.compile(r"\*\*([^*]+)\*\*")


def python_tests() -> list[tuple[str, str]]:
    """Every Python test function as (file, name); a name may appear in several files."""
    found: list[tuple[str, str]] = []
    for path in sorted((ROOT / "tests").rglob("test_*.py")):
        tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
        for node in ast.walk(tree):
            if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef) and node.name.startswith("test_"):
                found.append((path.relative_to(ROOT).as_posix(), node.name))
    return found


def rust_stems() -> Counter[str]:
    """How many Rust tests carry each name, with its type prefix taken off."""
    stems: Counter[str] = Counter()
    for path in (ROOT / "crates").rglob("*.rs"):
        for name in RUST_TEST.findall(path.read_text(encoding="utf-8")):
            stems[next(name.removeprefix(f"{p}_") for p in PREFIXES if name.startswith(f"{p}_"))] += 1
    return stems


def exemptions() -> dict[str, str]:
    """Python tests with no Rust counterpart, each with its reason (``name  # reason`` per line)."""
    out: dict[str, str] = {}
    files = [EXEMPT, *sorted(EXEMPT_BATCHES.glob("*.txt"))]
    for path in files:
        for line in path.read_text(encoding="utf-8").splitlines():
            name, _, reason = line.partition("#")
            if name.strip() and not reason.strip():
                raise SystemExit(f"{path.name}: {name.strip()} has no reason")
            if name.strip():
                out[name.strip()] = reason.strip()
    return out


def pending_tests(python: list[tuple[str, str]], stems: Counter[str], exempt: dict[str, str]) -> list[tuple[str, str]]:
    """The Python tests not ported yet. A name several Python files use counts as ported only when as many Rust
    tests carry it: one Rust test can't stand for two Python ones."""
    uses = Counter(name for _, name in python)
    return [
        (path, name) for path, name in python if name not in exempt and stems[name.removeprefix("test_")] < uses[name]
    ]


def under(path: str, pattern: str) -> bool:
    """Whether a Python test file (``tests/…``) is under the folder ``pattern`` names, or matches it as a glob."""
    folder = pattern.rstrip("/")
    return fnmatchcase(path, pattern) or PurePosixPath(path).is_relative_to(folder)


def report_tests(strict: bool, path: str | None = None) -> int:
    python, stems, exempt = python_tests(), rust_stems(), exemptions()
    pending = pending_tests(python, stems, exempt)
    if path is not None:  # names shared with tests elsewhere still count them all, so the filter comes after
        path = path.replace("\\", "/")  # as PowerShell completes it
        python = [test for test in python if under(test[0], path)]
        pending = [test for test in pending if under(test[0], path)]
        if not python:
            logger.error("no Python test is under %s", path)
            return 1
    for file, name in sorted(pending):
        print(f"{file}::{name}")
    exempted = sum(name in exempt for _, name in python)
    shared = sum(count > 1 for count in Counter(name for _, name in python).values())
    logger.info(
        "%d Python test functions (pytest counts each parametrized case; this counts functions): %d ported, "
        "%d exempt, %d to port in %d files; %d names are used in more than one file",
        len(python), len(python) - len(pending) - exempted, exempted, len(pending),
        len({file for file, _ in pending}), shared,
    )  # fmt: skip
    for stale in sorted(set(exempt) - {name for _, name in python} if path is None else ()):
        logger.warning("exempt but gone from tests/: %s", stale)
    return 1 if strict and pending else 0


LIST_ITEM = re.compile(r"^(?:[-*]|\d+\.) ")
TABLE_RULE = re.compile(r"^\|[\s:|-]+\|$")
COMMENT = ("[//]:", "<!--", "+ ", "-->")


def _item(heading: str, text: str) -> str | None:
    """The checklist line for one paragraph, list item or table row: its bold terms, then its words."""
    text = LIST_ITEM.sub("", text.strip()).strip(" |")
    if not text:
        return None
    terms = ", ".join(dict.fromkeys(f"**{t}**" for t in BOLD.findall(text)))
    words = re.sub(r"\s*\|\s*", " | ", BOLD.sub(r"\1", text))
    summary = words if len(words) <= 100 else words[:97].rstrip() + "…"
    return f"- [ ] {heading}: {terms + ' — ' if terms else ''}{summary}"


def _blocks(lines: list[str]) -> list[tuple[str, str]]:
    """The guide cut into (heading, text) blocks: a paragraph, one list item, or one table row each. Code
    blocks, table header rows and comments are left out."""
    blocks, heading, paragraph, fenced = [], "", [], False

    def flush() -> None:
        if paragraph:
            blocks.append((heading, " ".join(paragraph)))
            paragraph.clear()

    for index, raw in enumerate(lines):
        line = raw.strip()
        following = lines[index + 1].strip() if index + 1 < len(lines) else ""
        if line.startswith("```"):
            flush()
            fenced = not fenced
        elif fenced or line.startswith(COMMENT) or TABLE_RULE.match(line) or TABLE_RULE.match(following):
            continue
        elif line.startswith("#"):
            flush()
            heading = line.lstrip("#").strip()
        elif not line:
            flush()
        elif LIST_ITEM.match(line) or line.startswith("|"):
            flush()
            paragraph.append(line)
            if line.startswith("|"):
                flush()
        else:
            paragraph.append(line)
    flush()
    return blocks


def guide_items() -> list[str]:
    """One checklist line per paragraph, list item and table row of the guide, under its heading."""
    blocks = _blocks(GUIDE.read_text(encoding="utf-8").splitlines())
    return [item for heading, text in blocks if (item := _item(heading, text))]


def _key(line: str) -> str:
    return re.sub(r"^- \[[ x]\] ", "", line).split(" ⇒ ")[0]


def write_checklist() -> int:
    """Rewrite the generated part of ``docs/parity.md`` from the guide, keeping the ticks of unchanged lines."""
    text = CHECKLIST.read_text(encoding="utf-8")
    before, start, rest = text.partition(CHECKLIST_START)
    old, end, after = rest.partition(CHECKLIST_END)
    if not start or not end:
        logger.error("%s has no %s … %s part", CHECKLIST.name, CHECKLIST_START, CHECKLIST_END)
        return 1
    kept = {_key(line): line for line in old.splitlines() if line.startswith("- [x] ")}
    items = [kept.get(_key(line), line) for line in guide_items()]
    block = "\n".join(["", *items, ""])
    CHECKLIST.write_text(before + start + block + end + after, encoding="utf-8", newline="\n")
    done = sum(line.startswith("- [x]") for line in items)
    logger.info("%s: %d of %d ticked", CHECKLIST.relative_to(ROOT).as_posix(), done, len(items))
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="How far the Rust rewrite has come.")
    commands = parser.add_subparsers(dest="command", required=True)
    tests = commands.add_parser("tests", help="list the Python tests with no Rust counterpart yet")
    tests.add_argument("--strict", action="store_true", help="exit 1 while any is left")
    tests.add_argument("--path", help="only the Python tests under this folder or matching this glob (tests/…)")
    commands.add_parser("checklist", help="write the user guide's checklist in docs/parity.md")
    args = parser.parse_args(argv)
    return report_tests(args.strict, args.path) if args.command == "tests" else write_checklist()


if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    sys.exit(main(sys.argv[1:]))
