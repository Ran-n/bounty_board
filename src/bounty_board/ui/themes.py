#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/04 16:54:29.676350
Revised: 2026/11/15 02:47:42.413639

Colour themes. A theme has a dark palette, a light one, or both; with both it
follows the system light/dark setting. Gruvbox is the default.

Views never use literal colours: Material roles come from the ColorScheme
built here, and status colours (NEW, CHANGED, …) from ``active().role(...)``.

How a palette colours the window:

* Surfaces step up from ``bg`` (page) to ``surface`` (cards, chips) to
  ``surface_high`` (panels inside cards); nothing is darker than the page.
* ``primary`` marks what is selected or is the one main action (Check now,
  switches, the picked chip and tab), always as a soft tint of itself; the
  everyday text buttons on cards stay in the text colour with a primary icon,
  so a row of actions doesn't turn into a wall of accent colour.
* Status colours are only for statuses, shown as tonal badges (a tint of the
  colour with the colour as text, nudged toward white or black until it
  is readable); the tournament
  type is an outlined label so it never looks like NEW or CHANGED.
* Text on a solid fill (map pins, the error message) is whichever of ``bg``
  and ``fg`` reads better on it.
"""

from dataclasses import dataclass

import flet as ft

from bounty_board.i18n import t

DEFAULT_THEME = "gruvbox"

SOFT = 0.22
"""How much of an accent or status colour goes into its tint over a surface."""
READABLE = 4.5
"""WCAG AA contrast that tinted badge text is pushed to."""


def _rgb(color: str) -> tuple[int, int, int]:
    return int(color[1:3], 16), int(color[3:5], 16), int(color[5:7], 16)


def mix(color: str, other: str, amount: float) -> str:
    """``amount`` of ``color`` blended into ``other`` (1 is all ``color``)."""
    a, b = _rgb(color), _rgb(other)
    return "#" + "".join(f"{round(x * amount + y * (1 - amount)):02x}" for x, y in zip(a, b, strict=True))


def _luminance(color: str) -> float:
    def channel(c: int) -> float:
        v = c / 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    r, g, b = (channel(c) for c in _rgb(color))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: str, b: str) -> float:
    """WCAG contrast ratio between two colours (1 to 21)."""
    hi, lo = sorted((_luminance(a), _luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def readable(color: str, on: str, toward: str, ratio: float = READABLE) -> str:
    """``color``, blended step by step toward ``toward`` until it reaches ``ratio`` against ``on``."""
    for step in range(11):
        candidate = mix(toward, color, step / 10)
        if contrast(candidate, on) >= ratio:
            return candidate
    return toward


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

    def tint(self, name: str) -> str:
        """Background of a tonal badge: a little of the status colour over a card."""
        return mix(self.role(name), self.surface, SOFT)

    def ink(self, name: str) -> str:
        """Text of a tonal badge: the status colour, made readable on its tint."""
        return readable(self.role(name), self.tint(name), "#ffffff" if self.dark else "#000000")

    def on(self, fill: str) -> str:
        """Text or icon colour on a solid ``fill``: ``bg`` or ``fg``, whichever reads better."""
        return self.bg if contrast(self.bg, fill) >= contrast(self.fg, fill) else self.fg

    @property
    def primary_soft(self) -> str:
        """Selected chips, the selected tab and tonal buttons: primary tinted into the page."""
        return mix(self.primary, self.bg, SOFT)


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


def _first_palette(*candidates: Palette | None) -> Palette:
    """The first palette given; a theme with none is a bug in the catalogue, so it is refused here."""
    for palette in candidates:
        if palette is not None:
            return palette
    raise ValueError("a theme has no palette")


def resolve(theme: Theme, system_dark: bool) -> Palette:
    if theme.dark is not None and (system_dark or theme.light is None):
        return theme.dark
    return _first_palette(theme.light, theme.dark)


def active() -> Palette:
    return _active


def apply(page: ft.Page, theme_id: str) -> Palette:
    """Install the theme on the page and make its palette the active one."""
    global _active
    theme = get(theme_id)
    system_dark = page.platform_brightness != ft.Brightness.LIGHT
    _active = resolve(theme, system_dark)
    page.theme = material_theme(_first_palette(theme.light, theme.dark))
    page.dark_theme = material_theme(_first_palette(theme.dark, theme.light))
    if theme.follows_system:
        page.theme_mode = ft.ThemeMode.SYSTEM
    else:
        page.theme_mode = ft.ThemeMode.DARK if theme.dark else ft.ThemeMode.LIGHT
    page.bgcolor = _active.bg
    return _active


def _text_button_style(p: Palette) -> ft.ButtonStyle:
    """Text buttons in the text colour with an accent icon, dimmed when disabled.

    A plain colour on a ``ButtonStyle`` is one value for every state in Flet 0.85, disabled included, so the
    states are spelled out (the same approach as ``toolkit.coloured_button``).
    """
    dimmed = ft.Colors.with_opacity(0.38, p.fg)
    return ft.ButtonStyle(
        color={ft.ControlState.DISABLED: dimmed, ft.ControlState.DEFAULT: p.fg},
        icon_color={ft.ControlState.DISABLED: dimmed, ft.ControlState.DEFAULT: p.primary},
    )


def material_theme(p: Palette) -> ft.Theme:
    """Every ColorScheme role set from the palette, so nothing falls back to colours seeded from ``primary``."""
    return ft.Theme(
        color_scheme_seed=p.primary,
        color_scheme=ft.ColorScheme(
            primary=p.primary,
            on_primary=p.on(p.primary),
            primary_container=p.primary_soft,
            on_primary_container=p.fg,
            inverse_primary=p.primary,
            secondary=p.primary,
            on_secondary=p.on(p.primary),
            secondary_container=p.primary_soft,
            on_secondary_container=p.fg,
            tertiary=p.aqua,
            on_tertiary=p.on(p.aqua),
            tertiary_container=mix(p.aqua, p.bg, SOFT),
            on_tertiary_container=p.fg,
            error=p.red,
            on_error=p.on(p.red),
            error_container=mix(p.red, p.bg, SOFT),
            on_error_container=p.fg,
            surface=p.bg,
            on_surface=p.fg,
            on_surface_variant=p.fg_dim,
            surface_tint=p.bg,
            surface_dim=p.bg,
            surface_bright=p.surface_high,
            surface_container_lowest=p.bg,
            surface_container_low=p.surface,
            surface_container=p.surface,
            surface_container_high=p.surface_high,
            surface_container_highest=p.surface_high,
            outline=p.outline,
            outline_variant=p.outline,
            inverse_surface=p.fg,
            on_inverse_surface=p.bg,
            shadow="#000000",
            scrim="#000000",
        ),
        chip_theme=ft.ChipTheme(
            bgcolor=p.surface,
            selected_color=p.primary_soft,
            check_color=p.primary,
            label_text_style=ft.TextStyle(color=p.fg),
            border_side=ft.BorderSide(1, p.outline),
        ),
        text_button_theme=ft.TextButtonTheme(style=_text_button_style(p)),
        navigation_rail_theme=ft.NavigationRailTheme(bgcolor=p.bg, indicator_color=p.primary_soft),
        divider_color=p.outline,
        tooltip_theme=ft.TooltipTheme(
            decoration=ft.BoxDecoration(bgcolor=p.fg, border_radius=6), text_style=ft.TextStyle(color=p.bg)
        ),
    )
