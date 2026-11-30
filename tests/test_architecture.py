#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.335248
Revised: 2026/11/15 00:18:25.135760

Dependency direction of the hexagonal layout (see docs/architecture.md):

    i18n        ← imports nothing from the app (shared kernel: every layer may use it)
    domain      ← i18n only
    application ← domain (+ i18n)
    adapters    ← domain + application (never ui or bootstrap)
    ui          ← domain + application (never adapters or bootstrap)
    bootstrap   ← anything (composition root)
"""

import ast
from pathlib import Path

import pytest

SRC = Path(__file__).resolve().parents[1] / "src" / "bounty_board"

ALLOWED = {
    "i18n": {"i18n"},
    "domain": {"domain", "i18n"},
    "application": {"domain", "application", "i18n"},
    "adapters": {"domain", "application", "adapters", "i18n"},
    "ui": {"domain", "application", "ui", "i18n"},
}


def internal_imports(path: Path) -> set[str]:
    """The layers of ``bounty_board`` a module imports, however it spells it: ``import bounty_board.ui.x``,
    ``from bounty_board.ui import x``, ``from bounty_board import ui`` or a relative ``from ..ui import x``."""
    return imported_layers(path.read_text(encoding="utf-8"), path.relative_to(SRC.parent).with_suffix("").parts)


def imported_layers(source: str, module: tuple[str, ...]) -> set[str]:
    """``module`` is the importing module's dotted path in parts (``("bounty_board", "ui", "app")``)."""
    package = module[:-1]
    layers = set()
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Import):
            names = [a.name.split(".") for a in node.names]
        elif isinstance(node, ast.ImportFrom):
            base = list(package[: len(package) - node.level + 1]) if node.level else []
            base += node.module.split(".") if node.module else []
            names = [[*base, a.name] for a in node.names]  # the name may itself be the layer
        else:
            continue
        layers |= {parts[1] for parts in names if parts[0] == "bounty_board" and len(parts) > 1 and parts[1] in LAYERS}
    return layers


LAYERS = {p.name for p in SRC.iterdir() if p.is_dir() and (p / "__init__.py").is_file()}
"""Every package under ``bounty_board``: names imported from it that aren't one (a function) are not layers."""


@pytest.mark.parametrize(
    ("source", "found"),
    [
        ("import bounty_board.ui.app", {"ui"}),
        ("from bounty_board.adapters.sqlite import db", {"adapters"}),
        ("from bounty_board import ui, i18n", {"ui", "i18n"}),
        ("from ..ui import app", {"ui"}),
        ("from .. import adapters", {"adapters"}),
        ("from . import board", {"application"}),
        ("from .board import Board", {"application"}),
        ("import os; from pathlib import Path", set()),
    ],
)
def test_every_way_of_importing_a_layer_is_seen(source, found):
    """Only ``bounty_board.<layer>`` module paths were looked at: ``from bounty_board import ui`` and relative
    imports would have crossed a layer unnoticed."""
    assert imported_layers(source, ("bounty_board", "application", "services")) == found


@pytest.mark.parametrize("layer", sorted(ALLOWED))
def test_layer_dependencies(layer):
    violations = {}
    for path in (SRC / layer).rglob("*.py"):
        bad = internal_imports(path) - ALLOWED[layer]
        if bad:
            violations[str(path.relative_to(SRC))] = sorted(bad)
    assert violations == {}


def test_domain_has_no_io_or_framework_imports():
    forbidden = {"flet", "sqlalchemy", "httpx", "keyring", "pystray", "alembic", "smtplib", "subprocess", "socket"}
    for path in (SRC / "domain").rglob("*.py"):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        roots = {
            (n.module or "").split(".")[0] if isinstance(n, ast.ImportFrom) else a.name.split(".")[0]
            for n in ast.walk(tree)
            if isinstance(n, ast.Import | ast.ImportFrom)
            for a in (n.names if isinstance(n, ast.Import) else [n])
        }
        assert not roots & forbidden, path
