#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/11 11:21:49.043557
Revised: 2026/11/11 17:09:36.545142

The packaged app runs on the Python that `flet build` bundles (3.12 with Flet
0.85), not the one the source is developed on: every source must parse for it,
and the project's Python floor, the pinned dev Python and ruff's target must all
name it, so a newer-only form can't come back unnoticed.
"""

import ast
import pathlib
import tomllib

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[1]
BUNDLED = (3, 12)
"""The Python inside `build/windows` (python312.dll); change it with the Flet version."""


def sources() -> list[pathlib.Path]:
    return sorted((ROOT / "src").rglob("*.py"))


@pytest.mark.regression
@pytest.mark.parametrize("path", sources(), ids=lambda path: path.relative_to(ROOT / "src").as_posix())
def test_every_source_parses_for_the_bundled_python(path):
    """0.15.0's and 0.16.0's Windows zips crashed at start on 3.14's ``except A, B:``."""
    ast.parse(path.read_text(encoding="utf-8"), filename=str(path), feature_version=BUNDLED)


def test_the_project_targets_the_bundled_python():
    config = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
    major, minor = BUNDLED
    version = f"{major}.{minor}"
    assert config["project"]["requires-python"] == f">={version}"
    assert config["tool"]["ruff"]["target-version"] == f"py{major}{minor}"
    assert (ROOT / ".python-version").read_text(encoding="utf-8").strip() == version
