#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.563122
Revised: 2026/10/05 11:19:49.931429
"""

from types import SimpleNamespace

import flet as ft
import pytest

from bounty_board.ui import themes


def page(brightness=ft.Brightness.DARK):
    return SimpleNamespace(platform_brightness=brightness)


def test_default_is_gruvbox_following_system():
    assert themes.DEFAULT_THEME == "gruvbox" and themes.get("gruvbox").follows_system


def test_unknown_theme_falls_back_to_default():
    assert themes.get("nope").id == themes.DEFAULT_THEME


@pytest.mark.parametrize(("old", "new"), list(themes.RENAMED.items()))
def test_renamed_theme_ids_resolve_to_their_successor(old, new):
    assert new in themes.THEMES and themes.get(old).id == new


@pytest.mark.parametrize(
    ("theme_id", "brightness", "palette", "mode"),
    [
        ("gruvbox", ft.Brightness.DARK, themes.GRUVBOX_DARK, ft.ThemeMode.SYSTEM),
        ("gruvbox", ft.Brightness.LIGHT, themes.GRUVBOX_LIGHT, ft.ThemeMode.SYSTEM),
        ("gruvbox_light", ft.Brightness.DARK, themes.GRUVBOX_LIGHT, ft.ThemeMode.LIGHT),
        ("nord", ft.Brightness.LIGHT, themes.NORD, ft.ThemeMode.DARK),
    ],
)
def test_apply(theme_id, brightness, palette, mode):
    p = page(brightness)
    assert themes.apply(p, theme_id) is palette
    assert themes.active() is palette and p.theme_mode == mode and p.bgcolor == palette.bg
    themes.apply(page(), themes.DEFAULT_THEME)


@pytest.mark.parametrize("theme", list(themes.THEMES.values()), ids=lambda t: t.id)
def test_every_theme_is_complete(theme):
    assert theme.dark or theme.light
    for palette in (theme.dark, theme.light):
        if palette is None:
            continue
        for role in ("new", "changed", "soon", "info", "removed", "danger", "accent"):
            assert palette.role(role).startswith("#") and len(palette.role(role)) == 7
        assert themes.material_theme(palette).color_scheme.surface == palette.bg
