#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 12:07:43.390207
Revised: 2026/12/20 01:41:16.948731

Reads docs/rust-port-map.md, the map of the Rust rewrite's phases 2 and 3 (docs/rust-rewrite.md): its tables (which
crate and batch each Python file goes to, the names moved elsewhere, the imports the Rust design drops, the
waves) and its generated per-batch section. ``rust_port_map_check.py`` checks the map against the Python tree.
"""

import ast
import re
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAP = ROOT / "docs" / "rust-port-map.md"
SRC = ROOT / "src" / "bounty_board"
TESTS = ROOT / "tests"
GENERATED = re.compile(r"(<!-- generated: batches -->\n).*?(<!-- end generated -->)", re.S)
LATER = 99
"""The wave of a batch the waves table gives no number (``—``): after every numbered one."""


@dataclass(frozen=True, slots=True)
class Home:
    crate: str
    batch: str


@dataclass(slots=True)
class PortMap:
    sources: dict[str, Home]
    tests: dict[str, Home]
    moves: dict[tuple[str, str], Home]
    exempt: set[tuple[str, str]]
    waves: dict[str, int]
    batch_crates: dict[str, set[str]]
    duplicates: list[str]


# ------------------------------------------------------------------ the tables


def table(text: str, heading: str) -> list[list[str]]:
    """The body rows of the first table under ``heading``, each as its stripped cells."""
    start = text.index(f"\n{heading}\n")
    rows: list[list[str]] = []
    for line in text[start + len(heading) + 2 :].splitlines():
        if not line.startswith("|"):
            if rows:
                break
            continue
        rows.append([cell.strip() for cell in line.strip().strip("|").split("|")])
    return [row for row in rows[2:]]  # header and rule


def parse_waves(text: str) -> dict[str, int]:
    waves: dict[str, int] = {}
    for wave, batches, *_ in table(text, "## Waves and batches"):
        for batch in batches.split(","):
            waves[batch.strip()] = int(wave) if wave.isdigit() else LATER
    return waves


def homes(rows: list[list[str]], duplicates: list[str]) -> dict[str, Home]:
    out: dict[str, Home] = {}
    for path, crate, batch, *_ in rows:
        path = path.strip("`")
        if path in out:
            duplicates.append(path)
        out[path] = Home(crate, batch)
    return out


def crates_of(cell: str) -> set[str]:
    """The crates a batch row names, each without its remark (``platform/tcg-plus (read side)``)."""
    return {re.sub(r"\s*\(.*\)$", "", crate).strip() for crate in cell.split(",")}


def parse_moves(rows: list[list[str]], duplicates: list[str]) -> dict[tuple[str, str], Home]:
    """Each moved name's home. One row may move several names of a file: ``tests/ui/test_a.py::test_x, test_y``."""
    moves: dict[tuple[str, str], Home] = {}
    for symbols, crate, batch, *_ in rows:
        path, _, names = symbols.partition("::")
        for name in (part.strip() for part in names.split(",")):
            if (path, name) in moves:
                duplicates.append(f"{path}::{name}")
            moves[path, name] = Home(crate, batch)
    return moves


def read_map(text: str) -> PortMap:
    duplicates: list[str] = []
    moves = parse_moves(table(text, "## Moves"), duplicates)
    return PortMap(
        sources=homes(table(text, "## Sources"), duplicates),
        tests=homes(table(text, "## Tests"), duplicates),
        moves=moves,
        exempt={(row[0], row[1]) for row in table(text, "## Import exemptions")},
        waves=parse_waves(text),
        batch_crates={row[0]: crates_of(row[1]) for row in table(text, "### What each batch builds")},
        duplicates=duplicates,
    )


# ------------------------------------------------------------------ the generated section


def python_lines(key: str) -> int:
    files = sorted((SRC / key).rglob("*.py")) if key.endswith("/") else [SRC / key]
    return sum(len(path.read_text(encoding="utf-8").splitlines()) for path in files)


def test_names(key: str) -> list[str]:
    """The ``def test_*`` functions of a file under ``tests/``."""
    nodes = ast.walk(ast.parse((TESTS / key).read_bytes()))
    functions = (node.name for node in nodes if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef))
    return [name for name in functions if name.startswith("test_")]


def tests_by_batch(port: PortMap) -> dict[str, dict[str, int]]:
    """batch -> test file -> how many of its test functions the batch ports, the moved ones counted where they go. A
    file with none (helpers) is counted as 0 in its own batch."""
    counts: dict[str, dict[str, int]] = {batch: {} for batch in port.waves}
    for key, home in port.tests.items():
        counts[home.batch].setdefault(key, 0)
        for name in test_names(key):
            batch = port.moves.get((f"tests/{key}", name), home).batch
            counts[batch][key] = counts[batch].get(key, 0) + 1
    return counts


def batch_section(port: PortMap) -> str:
    batches = sorted(port.waves, key=lambda b: (port.waves[b], b))
    rows = ["| Batch | Wave | Crates | Source files | Python lines | Test files | Test functions |", "|---" * 7 + "|"]
    lists: list[str] = []
    ported = tests_by_batch(port)
    for batch in batches:
        sources = sorted(k for k, h in port.sources.items() if h.batch == batch)
        tests = sorted(ported[batch])
        crates = sorted(
            {h.crate for h in port.sources.values() if h.batch == batch} | port.batch_crates.get(batch, set())
        )
        lines, functions = [python_lines(k) for k in sources], [ported[batch][k] for k in tests]
        wave = str(port.waves[batch]) if port.waves[batch] != LATER else "—"
        counts = f"{len(sources)} | {sum(lines):,} | {len(tests)} | {sum(functions):,}"
        rows.append(f"| {batch} | {wave} | {', '.join(crates)} | {counts} |")
        lists.append(f"\n### {batch}\n")
        lists.append(f"Sources: {_listed(sources, lines)}.\n\nTests: {_listed(tests, functions)}.\n")
    head = (
        "\n## Batches (generated)\n\nPython lines of the sources and `def test_*` functions of the tests, per batch.\n"
    )
    return head + "\n" + "\n".join(rows) + "\n" + "".join(lists) + "\n"


def _listed(keys: list[str], counts: list[int]) -> str:
    return ", ".join(f"`{key}` ({count})" for key, count in zip(keys, counts, strict=True)) or "none"


def with_section(text: str, port: PortMap) -> str:
    """The map's text with its generated section rewritten from ``port``."""
    return GENERATED.sub(lambda match: match.group(1) + batch_section(port) + match.group(2), text)
