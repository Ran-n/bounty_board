#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.676350
Revised: 2026/10/07 10:03:59.840161

Colour themes. A theme has a dark palette, a light one, or both; with both it
follows the system light/dark setting. Gruvbox is the default.

Views never use literal colours: Material roles come from the ColorScheme
built here, and status colours (NEW, CHANGED, …) from ``active().role(...)``.
"""

from dataclasses import dataclass

import flet as ft

from bounty_board.i18n import t

DEFAULT_THEME = "gruvbox"


@dataclass(frozen=True, slots=True)
class Palette:
    bg: str
    surface: str
    surface_high: str
    outline: str
    fg: str
    fg_dim: str
    primary: str
    red: str
    orange: str
    yellow: str
    green: str
    aqua: str
    blue: str
    purple: str
    gray: str
    dark: bool

    def role(self, name: str) -> str:
        """Status colours used by badges and icons."""
        return {
            "new": self.green,
            "changed": self.yellow,
            "soon": self.orange,
            "info": self.blue,
            "removed": self.gray,
            "danger": self.red,
            "accent": self.primary,
        }[name]

    @property
    def on_role(self) -> str:
        """Text colour on top of a status colour."""
        return self.bg


@dataclass(frozen=True, slots=True)
class Theme:
    id: str
    name: str
    dark: Palette | None
    light: Palette | None
    note: str | None = None
    """Catalog key of a note shown after the name ("follows system")."""

    @property
    def label(self) -> str:
        return f"{self.name} ({t(self.note)})" if self.note else self.name

    @property
    def follows_system(self) -> bool:
        return self.dark is not None and self.light is not None


GRUVBOX_DARK = Palette(
    bg="#282828", surface="#32302f", surface_high="#3c3836", outline="#504945", fg="#ebdbb2", fg_dim="#a89984",
    primary="#fabd2f", red="#fb4934", orange="#fe8019", yellow="#fabd2f", green="#b8bb26", aqua="#8ec07c",
    blue="#83a598", purple="#d3869b", gray="#928374", dark=True,
)  # fmt: skip
GRUVBOX_LIGHT = Palette(
    bg="#fbf1c7", surface="#f2e5bc", surface_high="#ebdbb2", outline="#d5c4a1", fg="#3c3836", fg_dim="#7c6f64",
    primary="#b57614", red="#9d0006", orange="#af3a03", yellow="#b57614", green="#79740e", aqua="#427b58",
    blue="#076678", purple="#8f3f71", gray="#7c6f64", dark=False,
)  # fmt: skip
CATPPUCCIN_MOCHA = Palette(
    bg="#1e1e2e", surface="#262637", surface_high="#313244", outline="#45475a", fg="#cdd6f4", fg_dim="#a6adc8",
    primary="#cba6f7", red="#f38ba8", orange="#fab387", yellow="#f9e2af", green="#a6e3a1", aqua="#94e2d5",
    blue="#89b4fa", purple="#cba6f7", gray="#7f849c", dark=True,
)  # fmt: skip
CATPPUCCIN_LATTE = Palette(
    bg="#eff1f5", surface="#e6e9ef", surface_high="#dce0e8", outline="#bcc0cc", fg="#4c4f69", fg_dim="#6c6f85",
    primary="#8839ef", red="#d20f39", orange="#fe640b", yellow="#df8e1d", green="#40a02b", aqua="#179299",
    blue="#1e66f5", purple="#8839ef", gray="#7c7f93", dark=False,
)  # fmt: skip
SOLARIZED_DARK = Palette(
    bg="#002b36", surface="#073642", surface_high="#0a4352", outline="#2e5662", fg="#eee8d5", fg_dim="#93a1a1",
    primary="#268bd2", red="#dc322f", orange="#cb4b16", yellow="#b58900", green="#859900", aqua="#2aa198",
    blue="#268bd2", purple="#6c71c4", gray="#839496", dark=True,
)  # fmt: skip
SOLARIZED_LIGHT = Palette(
    bg="#fdf6e3", surface="#f5efdc", surface_high="#eee8d5", outline="#d9d2bf", fg="#073642", fg_dim="#586e75",
    primary="#268bd2", red="#dc322f", orange="#cb4b16", yellow="#b58900", green="#859900", aqua="#2aa198",
    blue="#268bd2", purple="#6c71c4", gray="#657b83", dark=False,
)  # fmt: skip
EVERFOREST_DARK = Palette(
    bg="#2d353b", surface="#343f44", surface_high="#3d484d", outline="#475258", fg="#d3c6aa", fg_dim="#9da9a0",
    primary="#a7c080", red="#e67e80", orange="#e69875", yellow="#dbbc7f", green="#a7c080", aqua="#83c092",
    blue="#7fbbb3", purple="#d699b6", gray="#859289", dark=True,
)  # fmt: skip
EVERFOREST_LIGHT = Palette(
    bg="#fdf6e3", surface="#f4f0d9", surface_high="#efebd4", outline="#e0dcc7", fg="#5c6a72", fg_dim="#829181",
    primary="#8da101", red="#f85552", orange="#f57d26", yellow="#dfa000", green="#8da101", aqua="#35a77c",
    blue="#3a94c5", purple="#df69ba", gray="#939f91", dark=False,
)  # fmt: skip
NORD = Palette(
    bg="#2e3440", surface="#3b4252", surface_high="#434c5e", outline="#4c566a", fg="#eceff4", fg_dim="#d8dee9",
    primary="#88c0d0", red="#bf616a", orange="#d08770", yellow="#ebcb8b", green="#a3be8c", aqua="#8fbcbb",
    blue="#81a1c1", purple="#b48ead", gray="#7b88a1", dark=True,
)  # fmt: skip
DRACULA = Palette(
    bg="#282a36", surface="#2f3142", surface_high="#383a4a", outline="#44475a", fg="#f8f8f2", fg_dim="#a9abb8",
    primary="#bd93f9", red="#ff5555", orange="#ffb86c", yellow="#f1fa8c", green="#50fa7b", aqua="#8be9fd",
    blue="#6272a4", purple="#bd93f9", gray="#6272a4", dark=True,
)  # fmt: skip
ONE_DARK = Palette(
    bg="#282c34", surface="#2f343e", surface_high="#353b45", outline="#3e4451", fg="#abb2bf", fg_dim="#7f848e",
    primary="#61afef", red="#e06c75", orange="#d19a66", yellow="#e5c07b", green="#98c379", aqua="#56b6c2",
    blue="#61afef", purple="#c678dd", gray="#5c6370", dark=True,
)  # fmt: skip
CRIMSON_DARK = Palette(
    bg="#15140f", surface="#1f1d18", surface_high="#2b2922", outline="#333027", fg="#f1ede4", fg_dim="#a39d92",
    primary="#ff4a5e", red="#ff4a5e", orange="#f0a040", yellow="#e8c547", green="#4cc38a", aqua="#4fc1c6",
    blue="#6ea8fe", purple="#c49bff", gray="#8a857b", dark=True,
)  # fmt: skip
CRIMSON_LIGHT = Palette(
    bg="#f6f4ef", surface="#ffffff", surface_high="#ece7dc", outline="#e4dfd5", fg="#1d1b18", fg_dim="#6f6a62",
    primary="#c8102e", red="#c8102e", orange="#b35c00", yellow="#9a7400", green="#1f7a4d", aqua="#0f766e",
    blue="#1d4ed8", purple="#7c3aed", gray="#6f6a62", dark=False,
)  # fmt: skip

THEMES: dict[str, Theme] = {
    t.id: t
    for t in (
        Theme("gruvbox", "Gruvbox", GRUVBOX_DARK, GRUVBOX_LIGHT, "theme.follows_system"),
        Theme("gruvbox_dark", "Gruvbox Dark", GRUVBOX_DARK, None),
        Theme("gruvbox_light", "Gruvbox Light", None, GRUVBOX_LIGHT),
        Theme("catppuccin", "Catppuccin (Mocha / Latte)", CATPPUCCIN_MOCHA, CATPPUCCIN_LATTE),
        Theme("solarized", "Solarized", SOLARIZED_DARK, SOLARIZED_LIGHT),
        Theme("everforest", "Everforest", EVERFOREST_DARK, EVERFOREST_LIGHT),
        Theme("nord", "Nord", NORD, None),
        Theme("dracula", "Dracula", DRACULA, None),
        Theme("one_dark", "One Dark", ONE_DARK, None),
        Theme("crimson", "Crimson", CRIMSON_DARK, CRIMSON_LIGHT),
    )
}

# Old ids still found in saved settings, mapped to their current theme.
RENAMED: dict[str, str] = {"optcg": "crimson"}

_active: Palette = GRUVBOX_DARK


def get(theme_id: str) -> Theme:
    """The theme with that id (or its renamed successor); unknown ids fall back to the default."""
    return THEMES.get(RENAMED.get(theme_id, theme_id), THEMES[DEFAULT_THEME])


def resolve(theme: Theme, system_dark: bool) -> Palette:
    if theme.dark is not None and (system_dark or theme.light is None):
        return theme.dark
    return theme.light


def active() -> Palette:
    return _active


def apply(page: ft.Page, theme_id: str) -> Palette:
    """Install the theme on the page and make its palette the active one."""
    global _active
    theme = get(theme_id)
    system_dark = page.platform_brightness != ft.Brightness.LIGHT
    _active = resolve(theme, system_dark)
    page.theme = material_theme(theme.light or theme.dark)
    page.dark_theme = material_theme(theme.dark or theme.light)
    if theme.follows_system:
        page.theme_mode = ft.ThemeMode.SYSTEM
    else:
        page.theme_mode = ft.ThemeMode.DARK if theme.dark else ft.ThemeMode.LIGHT
    page.bgcolor = _active.bg
    return _active


def material_theme(p: Palette) -> ft.Theme:
    return ft.Theme(
        color_scheme_seed=p.primary,
        color_scheme=ft.ColorScheme(
            primary=p.primary,
            on_primary=p.bg,
            primary_container=p.surface_high,
            on_primary_container=p.fg,
            secondary=p.orange,
            on_secondary=p.bg,
            secondary_container=p.surface_high,
            on_secondary_container=p.fg,
            tertiary=p.aqua,
            on_tertiary=p.bg,
            error=p.red,
            on_error=p.bg,
            surface=p.bg,
            on_surface=p.fg,
            on_surface_variant=p.fg_dim,
            surface_container_lowest=p.bg,
            surface_container_low=p.surface,
            surface_container=p.surface,
            surface_container_high=p.surface_high,
            surface_container_highest=p.surface_high,
            outline=p.outline,
            outline_variant=p.outline,
            inverse_surface=p.fg,
            on_inverse_surface=p.bg,
        ),
    )
