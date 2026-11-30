#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:18.563122
Revised: 2026/11/15 02:47:42.840214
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


def test_a_theme_without_any_palette_is_refused():
    with pytest.raises(ValueError, match="no palette"):
        themes.resolve(themes.Theme("empty", "Empty", None, None), system_dark=False)
    dark_only = themes.Theme("dark_only", "Dark", themes.GRUVBOX_DARK, None)
    assert themes.resolve(dark_only, system_dark=False) is themes.GRUVBOX_DARK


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


ROLES = ("new", "changed", "soon", "info", "removed", "danger", "accent")
PALETTES = [p for theme in themes.THEMES.values() for p in (theme.dark, theme.light) if p is not None]


@pytest.mark.parametrize(
    ("color", "other", "amount", "expected"),
    [
        ("#ffffff", "#000000", 1, "#ffffff"),
        ("#ffffff", "#000000", 0, "#000000"),
        ("#ff0000", "#0000ff", 0.5, "#800080"),
    ],
)
def test_mix(color, other, amount, expected):
    assert themes.mix(color, other, amount) == expected


def test_contrast_runs_from_1_to_21():
    assert themes.contrast("#123456", "#123456") == pytest.approx(1)
    assert themes.contrast("#000000", "#ffffff") == pytest.approx(21)


def test_readable_keeps_a_colour_that_already_reads():
    assert themes.readable("#ffffff", "#000000", "#ff0000") == "#ffffff"


def test_readable_moves_toward_the_target_until_it_reads():
    out = themes.readable("#333333", "#000000", "#ffffff")
    assert out != "#333333" and themes.contrast(out, "#000000") >= themes.READABLE


def test_readable_gives_the_target_when_nothing_reads():
    assert themes.readable("#777777", "#777777", "#787878") == "#787878"


@pytest.mark.parametrize("palette", PALETTES)
@pytest.mark.parametrize("role", ROLES)
def test_tonal_badge_text_is_readable(palette, role):
    assert themes.contrast(palette.ink(role), palette.tint(role)) >= themes.READABLE


@pytest.mark.parametrize("palette", PALETTES)
@pytest.mark.parametrize("role", ROLES)
def test_text_on_a_solid_fill_is_the_better_of_bg_and_fg(palette, role):
    fill = palette.role(role)
    best = max(themes.contrast(palette.bg, fill), themes.contrast(palette.fg, fill))
    assert themes.contrast(palette.on(fill), fill) == best


@pytest.mark.parametrize("palette", PALETTES)
def test_selected_states_are_a_primary_tint_not_a_grey(palette):
    scheme = themes.material_theme(palette).color_scheme
    assert scheme.primary_container == scheme.secondary_container == palette.primary_soft
    assert palette.primary_soft not in (palette.surface, palette.surface_high, palette.bg)


@pytest.mark.parametrize("palette", PALETTES)
def test_no_surface_is_darker_than_the_page_in_dark_themes(palette):
    scheme = themes.material_theme(palette).color_scheme
    surfaces = (scheme.surface_dim, scheme.surface_container_lowest, scheme.surface_tint)
    assert all(s == palette.bg for s in surfaces)


@pytest.mark.parametrize("palette", PALETTES)
def test_card_text_buttons_use_the_text_colour_with_an_accent_icon(palette):
    style = themes.material_theme(palette).text_button_theme.style
    assert style.color[ft.ControlState.DEFAULT] == palette.fg
    assert style.icon_color[ft.ControlState.DEFAULT] == palette.primary


@pytest.mark.regression
@pytest.mark.parametrize("palette", PALETTES)
def test_disabled_text_buttons_are_dimmed(palette):
    """A plain ``color``/``icon_color`` in the TextButton theme applied to every state, so a disabled text button
    (Mark all read, Send test, Detect...) looked exactly like an enabled one."""
    style = themes.material_theme(palette).text_button_theme.style
    for states in (style.color, style.icon_color):
        assert isinstance(states, dict), "a plain value is the same colour in every state, disabled included"
        disabled = states[ft.ControlState.DISABLED]
        assert disabled != states[ft.ControlState.DEFAULT]
        assert disabled == ft.Colors.with_opacity(0.38, palette.fg)


@pytest.mark.regression
@pytest.mark.parametrize("palette", PALETTES)
@pytest.mark.parametrize(
    "kind", ["outlined_button_theme", "filled_button_theme", "elevated_button_theme", "icon_button_theme"]
)
def test_other_button_kinds_keep_materials_own_disabled_look(palette, kind):
    """Only text buttons are themed; the other kinds must not get a one-colour style that hides disabled."""
    theme = getattr(themes.material_theme(palette), kind, None)
    style = getattr(theme, "style", None)
    if style is None:
        return
    for value in (style.color, style.bgcolor, style.icon_color):
        assert value is None or isinstance(value, dict) and ft.ControlState.DISABLED in value
