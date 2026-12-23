#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/12/15 12:07:50.605200
Revised: 2026/12/20 01:41:17.605707

Checks docs/rust-port-map.md, the map of the Rust rewrite's phases 2 and 3 (docs/rust-rewrite.md):

    uv run python scripts/rust_port_map_check.py           # check the map; exit 1 on any problem
    uv run python scripts/rust_port_map_check.py --write   # and rewrite its generated per-batch section

Every ``.py`` file under ``src/bounty_board/{domain,application,adapters,ui}`` (the Alembic migrations folder as
one row) and under ``tests/`` must be listed exactly once, with a crate that has a skeleton under ``crates/`` and a
batch of the waves table; every name the Moves table sends elsewhere must exist in its file. At most 4 batches share
a wave, and no two of them a crate. Every import of the Python code, read with
``ast``, must then point at a file built in an earlier wave or in the same batch (tests: in the same wave or
earlier), follow the dependency direction (model → model; platform and tools → model and platform;
ui → model and ui, one part of the window never to another; app → all),
and the crate graph it gives must have no cycle. The map's Moves table sends single names to another crate, and
its exemptions table lists the imports the Rust design drops (``ui/*`` stands for every file there).

The imports of ``tests/ui`` and ``tests/desktop`` are not checked: they build whole Flet views through helpers, and
are rewritten against the window, so where each test goes was decided test by test.
"""

import argparse
import ast
import logging
import sys
from collections import defaultdict
from pathlib import Path

from rust_port_map import MAP, ROOT, SRC, TESTS, Home, PortMap, read_map, with_section

logger = logging.getLogger("bounty_board.scripts.rust_port_map_check")

SOURCE_LAYERS = ("domain", "application", "adapters", "ui")
MIGRATIONS = "adapters/sqlite/migrations/"
WINDOW_TESTS = ("ui/", "desktop/")
"""Tests whose imports are not checked (see above)."""
BUILDERS_AT_ONCE = 4
WINDOW_BASE, WINDOW_SHELL = "ui/shared", "ui/workspace"
"""The ``ui/`` crates every part of the window may use, and the one that uses every part."""
I18N = "i18n/"
"""The phase 1 package every layer may use: ``model/i18n``."""
ALLOWED = {
    "model": {"model"},
    "platform": {"model", "platform"},
    "tools": {"model", "platform"},
    "ui": {"model", "ui"},
    "app": {"app", "model", "platform", "tools", "ui"},
}


# ------------------------------------------------------------------ what should be listed


def expected_sources() -> set[str]:
    found = {MIGRATIONS}
    for layer in SOURCE_LAYERS:
        for path in (SRC / layer).rglob("*.py"):
            key = path.relative_to(SRC).as_posix()
            if not key.startswith(MIGRATIONS):
                found.add(key)
    return found


def expected_tests() -> set[str]:
    return {path.relative_to(TESTS).as_posix() for path in TESTS.rglob("*.py")}


def listing_problems(port: PortMap) -> list[str]:
    problems = [f"listed twice: {path}" for path in port.duplicates]
    for kind, listed, expected in (
        ("source", port.sources, expected_sources()),
        ("test", port.tests, expected_tests()),
    ):
        problems += [f"{kind} missing from the map: {key}" for key in sorted(expected - set(listed))]
        problems += [f"{kind} in the map but not in the tree: {key}" for key in sorted(set(listed) - expected)]
    return problems


def move_problems(port: PortMap) -> list[str]:
    """Moved names their file doesn't have (renamed since, or mistyped), so no batch would port them."""
    problems = []
    for file, name in port.moves:
        path = ROOT / file if file.startswith("tests/") else SRC / file
        if not path.is_file():
            problems.append(f"moved from a file that is not there: {file}::{name}")
        elif name not in defined(ast.parse(path.read_bytes())):
            problems.append(f"moved but not in its file: {file}::{name}")
    return problems


def defined(tree: ast.Module) -> set[str]:
    """Every name a module defines or takes from another one at its top level, and its test functions."""
    names: set[str] = set()
    for node in tree.body:
        if isinstance(node, ast.FunctionDef | ast.AsyncFunctionDef | ast.ClassDef):
            names.add(node.name)
        elif isinstance(node, ast.Assign | ast.AnnAssign):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            names |= {target.id for target in targets if isinstance(target, ast.Name)}
        elif isinstance(node, ast.TypeAlias):
            names.add(node.name.id)
        elif isinstance(node, ast.ImportFrom):
            names |= {alias.asname or alias.name for alias in node.names}
    return names


def wave_problems(port: PortMap) -> list[str]:
    """Batches of one wave are built side by side: few enough, and never in the same crate. A crate named with a
    remark (``platform/tcg-plus (read side)``) counts as that crate."""
    problems = []
    for wave in sorted(set(port.waves.values())):
        batches = sorted(batch for batch, number in port.waves.items() if number == wave)
        if len(batches) > BUILDERS_AT_ONCE:
            problems.append(f"wave {wave} has {len(batches)} batches, over {BUILDERS_AT_ONCE}")
        owner: dict[str, str] = {}
        for batch in batches:
            for crate in sorted(port.batch_crates.get(batch, set())):
                if (other := owner.setdefault(crate, batch)) != batch:
                    problems.append(f"wave {wave}: {other} and {batch} both build {crate}")
    return problems


def home_problems(port: PortMap) -> list[str]:
    problems = []
    for key, home in [*port.sources.items(), *port.tests.items(), *(("::".join(k), h) for k, h in port.moves.items())]:
        if not (ROOT / "crates" / home.crate / "Cargo.toml").is_file():
            problems.append(f"{key}: crate {home.crate} has no skeleton under crates/")
        if home.batch not in port.waves:
            problems.append(f"{key}: batch {home.batch} is in no wave")
        elif home.batch in port.batch_crates and home.crate not in port.batch_crates[home.batch]:
            problems.append(f"{key}: {home.crate} is not one of batch {home.batch}'s crates")
    return problems


# ------------------------------------------------------------------ imports


def module_key(parts: list[str]) -> str | None:
    """The map key of ``bounty_board.<parts>``: a module file, a package's ``__init__.py`` or the migrations."""
    relative = "/".join(parts)
    if relative.startswith(MIGRATIONS.rstrip("/")):
        return MIGRATIONS
    if (SRC / f"{relative}.py").is_file():
        return f"{relative}.py"
    if (SRC / relative / "__init__.py").is_file():
        return I18N if relative == "i18n" else f"{relative}/__init__.py"
    return None


def imported(tree: ast.AST, package: list[str]) -> list[tuple[str, str | None]]:
    """Every ``bounty_board`` module the code imports, as (map key, name taken from it or ``None``). A module the
    tree doesn't have is given as its dotted path with a ``?``, so the check reports it."""
    found: list[tuple[str, str | None]] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            found += [_module(a.name.split(".")) for a in node.names if a.name.startswith("bounty_board.")]
        elif isinstance(node, ast.ImportFrom):
            base = package[: len(package) - node.level + 1] if node.level else []
            base = base + (node.module.split(".") if node.module else [])
            if base[:1] == ["bounty_board"]:
                found += [_from(base, alias.name) for alias in node.names]
    return found


def _module(parts: list[str]) -> tuple[str, str | None]:
    return (module_key(parts[1:]) or "/".join(parts[1:]) + "?", None)


def _from(base: list[str], name: str) -> tuple[str, str | None]:
    """``from <base> import <name>``: the module ``name`` when it is one, else the name taken from ``base``."""
    if key := module_key([*base[1:], name]):
        return (key, None)
    return (module_key(base[1:]) or "/".join(base[1:]) + "?", name)


def target(port: PortMap, key: str, name: str | None) -> Home | None:
    if name is not None and (key, name) in port.moves:
        return port.moves[(key, name)]
    if key == I18N:
        return Home("model/i18n", "P1")
    return port.sources.get(key)


def source_trees(port: PortMap) -> dict[str, tuple[ast.AST, list[str]]]:
    trees = {}
    for key in port.sources:
        files = sorted((SRC / key).rglob("*.py")) if key.endswith("/") else [SRC / key]
        for path in files:
            parts = ["bounty_board", *path.relative_to(SRC).with_suffix("").parts]
            trees[f"{key}{path.name}" if key.endswith("/") else key] = (ast.parse(path.read_bytes()), parts[:-1])
    return trees


def is_exempt(port: PortMap, file: str, module: str) -> tuple[str, str] | None:
    """The exemptions row that drops ``file``'s import of ``module``, if one does."""
    rows = ((file, module), (f"{file.split('/')[0]}/*", module))
    return next((row for row in rows if row in port.exempt), None)


def crosses_the_window(importer: str, there: str) -> bool:
    """Whether a ``ui/`` crate uses one it may not: only the shell knows the parts, and the base knows none."""
    if not (importer.startswith("ui/") and there.startswith("ui/")) or importer == WINDOW_SHELL:
        return False
    return there != WINDOW_BASE


def edge_problem(port: PortMap, importer: Home, there: Home, what: str) -> str | None:
    if there == importer:
        return None
    group, other = importer.crate.split("/")[0], there.crate.split("/")[0]
    if other not in ALLOWED[group]:
        return f"{what}: {importer.crate} may not use {there.crate}"
    if there.crate != importer.crate and crosses_the_window(importer.crate, there.crate):
        return f"{what}: {importer.crate} may not use {there.crate}, another part of the window"
    if port.waves[there.batch] >= port.waves[importer.batch] and there.batch != importer.batch:
        return f"{what}: batch {importer.batch} needs {there.batch}, which is not built before it"
    return None


def import_problems(port: PortMap) -> tuple[list[str], dict[str, set[str]], set[tuple[str, str]]]:
    problems: list[str] = []
    graph: dict[str, set[str]] = defaultdict(set)
    used: set[tuple[str, str]] = set()
    for file, (tree, package) in source_trees(port).items():
        owner = MIGRATIONS if file.startswith(MIGRATIONS) else file
        importer = port.sources[owner]
        for key, name in imported(tree, package):
            if row := is_exempt(port, owner, key):
                used.add(row)
                continue
            there = target(port, key, name)
            what = f"{owner} imports {key}{'::' + name if name else ''}"
            if there is None:
                problems.append(f"{what}, which is not in the map")
                continue
            if problem := edge_problem(port, importer, there, what):
                problems.append(problem)
            if there.crate != importer.crate:
                graph[importer.crate].add(there.crate)
    return problems, graph, used


def test_problems(port: PortMap) -> tuple[list[str], set[tuple[str, str]]]:
    """A test is ported by its batch, so what it imports must be built by then (its own wave at the latest). An
    exemption names the test as ``tests/<path>``: the cases that need the later module are ported with it."""
    problems: list[str] = []
    used: set[tuple[str, str]] = set()
    for key, home in port.tests.items():
        if key.startswith(WINDOW_TESTS):
            continue
        tree = ast.parse((TESTS / key).read_bytes())
        for module, name in imported(tree, ["tests", *Path(key).parent.parts]):
            if (f"tests/{key}", module) in port.exempt:
                used.add((f"tests/{key}", module))
                continue
            there = target(port, module, name)
            if there is not None and port.waves[there.batch] > port.waves[home.batch]:
                problems.append(f"test {key} ({home.batch}) imports {module}, built later by {there.batch}")
    return problems, used


def cycles(graph: dict[str, set[str]]) -> list[str]:
    """One message per crate that can reach itself."""
    problems = []
    for start in sorted(graph):
        seen, todo = set(), list(graph[start])
        while todo:
            crate = todo.pop()
            if crate == start:
                problems.append(f"crate cycle through {start}")
                break
            if crate not in seen:
                seen.add(crate)
                todo.extend(graph.get(crate, ()))
    return problems


# ------------------------------------------------------------------ main


def problems_of(port: PortMap) -> list[str]:
    problems = listing_problems(port) + home_problems(port) + move_problems(port) + wave_problems(port)
    if problems:  # imports can't be judged against a map with holes
        return problems
    found, graph, used = import_problems(port)
    in_tests, used_by_tests = test_problems(port)
    problems += found + in_tests + cycles(graph)
    used |= used_by_tests
    problems += [f"exemption not used: {a} → {b}" for a, b in sorted(port.exempt - used)]
    return problems


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Check docs/rust-port-map.md against the Python tree.")
    parser.add_argument("--write", action="store_true", help="rewrite the map's generated per-batch section")
    args = parser.parse_args(argv)
    text = MAP.read_text(encoding="utf-8")
    port = read_map(text)
    problems = problems_of(port)
    if not problems and args.write:
        MAP.write_text(with_section(text, port), encoding="utf-8", newline="\n")
    elif not problems and with_section(text, port) != text:
        problems.append("the generated section is out of date: run with --write")
    for problem in problems:
        logger.error("%s", problem)
    outcome = f"{len(problems)} problem(s)" if problems else "ok"
    logger.info("%d sources, %d tests in %d batches: %s", len(port.sources), len(port.tests), len(port.waves), outcome)
    return 1 if problems else 0


if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    sys.exit(main(sys.argv[1:]))
