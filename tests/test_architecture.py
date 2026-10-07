#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:30.335248
Revised: 2026/10/07 10:04:01.342187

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
    tree = ast.parse(path.read_text(encoding="utf-8"))
    layers = set()
    for node in ast.walk(tree):
        names = []
        if isinstance(node, ast.ImportFrom) and node.module:
            names = [node.module]
        elif isinstance(node, ast.Import):
            names = [a.name for a in node.names]
        for name in names:
            parts = name.split(".")
            if parts[0] == "bounty_board" and len(parts) > 1:
                layers.add(parts[1])
    return layers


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
