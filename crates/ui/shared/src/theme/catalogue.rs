/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.474430
+ Revised: 	2026/12/15 10:34:29.663654
*/

//! Every theme the Settings tab offers, with the Python app's ids and colours (generated once from
//! `ui/themes.py`; `tests::test_the_catalogue_is_the_python_apps` keeps them equal while it lives).

use super::{Theme, color::Color, palette::Palette};

/// The theme a new install and an unknown id get.
pub const DEFAULT_THEME: &str = "gruvbox";

pub static GRUVBOX_DARK: Palette = Palette {
    bg: Color(0x282828),
    surface: Color(0x32302f),
    surface_high: Color(0x3c3836),
    outline: Color(0x504945),
    fg: Color(0xebdbb2),
    fg_dim: Color(0xa89984),
    primary: Color(0xfabd2f),
    red: Color(0xfb4934),
    orange: Color(0xfe8019),
    yellow: Color(0xfabd2f),
    green: Color(0xb8bb26),
    aqua: Color(0x8ec07c),
    blue: Color(0x83a598),
    purple: Color(0xd3869b),
    gray: Color(0x928374),
    dark: true,
};

pub static GRUVBOX_LIGHT: Palette = Palette {
    bg: Color(0xfbf1c7),
    surface: Color(0xf2e5bc),
    surface_high: Color(0xebdbb2),
    outline: Color(0xd5c4a1),
    fg: Color(0x3c3836),
    fg_dim: Color(0x7c6f64),
    primary: Color(0xb57614),
    red: Color(0x9d0006),
    orange: Color(0xaf3a03),
    yellow: Color(0xb57614),
    green: Color(0x79740e),
    aqua: Color(0x427b58),
    blue: Color(0x076678),
    purple: Color(0x8f3f71),
    gray: Color(0x7c6f64),
    dark: false,
};

pub static CATPPUCCIN_MOCHA: Palette = Palette {
    bg: Color(0x1e1e2e),
    surface: Color(0x262637),
    surface_high: Color(0x313244),
    outline: Color(0x45475a),
    fg: Color(0xcdd6f4),
    fg_dim: Color(0xa6adc8),
    primary: Color(0xcba6f7),
    red: Color(0xf38ba8),
    orange: Color(0xfab387),
    yellow: Color(0xf9e2af),
    green: Color(0xa6e3a1),
    aqua: Color(0x94e2d5),
    blue: Color(0x89b4fa),
    purple: Color(0xcba6f7),
    gray: Color(0x7f849c),
    dark: true,
};

pub static CATPPUCCIN_LATTE: Palette = Palette {
    bg: Color(0xeff1f5),
    surface: Color(0xe6e9ef),
    surface_high: Color(0xdce0e8),
    outline: Color(0xbcc0cc),
    fg: Color(0x4c4f69),
    fg_dim: Color(0x6c6f85),
    primary: Color(0x8839ef),
    red: Color(0xd20f39),
    orange: Color(0xfe640b),
    yellow: Color(0xdf8e1d),
    green: Color(0x40a02b),
    aqua: Color(0x179299),
    blue: Color(0x1e66f5),
    purple: Color(0x8839ef),
    gray: Color(0x7c7f93),
    dark: false,
};

pub static SOLARIZED_DARK: Palette = Palette {
    bg: Color(0x002b36),
    surface: Color(0x073642),
    surface_high: Color(0x0a4352),
    outline: Color(0x2e5662),
    fg: Color(0xeee8d5),
    fg_dim: Color(0x93a1a1),
    primary: Color(0x268bd2),
    red: Color(0xdc322f),
    orange: Color(0xcb4b16),
    yellow: Color(0xb58900),
    green: Color(0x859900),
    aqua: Color(0x2aa198),
    blue: Color(0x268bd2),
    purple: Color(0x6c71c4),
    gray: Color(0x839496),
    dark: true,
};

pub static SOLARIZED_LIGHT: Palette = Palette {
    bg: Color(0xfdf6e3),
    surface: Color(0xf5efdc),
    surface_high: Color(0xeee8d5),
    outline: Color(0xd9d2bf),
    fg: Color(0x073642),
    fg_dim: Color(0x586e75),
    primary: Color(0x268bd2),
    red: Color(0xdc322f),
    orange: Color(0xcb4b16),
    yellow: Color(0xb58900),
    green: Color(0x859900),
    aqua: Color(0x2aa198),
    blue: Color(0x268bd2),
    purple: Color(0x6c71c4),
    gray: Color(0x657b83),
    dark: false,
};

pub static EVERFOREST_DARK: Palette = Palette {
    bg: Color(0x2d353b),
    surface: Color(0x343f44),
    surface_high: Color(0x3d484d),
    outline: Color(0x475258),
    fg: Color(0xd3c6aa),
    fg_dim: Color(0x9da9a0),
    primary: Color(0xa7c080),
    red: Color(0xe67e80),
    orange: Color(0xe69875),
    yellow: Color(0xdbbc7f),
    green: Color(0xa7c080),
    aqua: Color(0x83c092),
    blue: Color(0x7fbbb3),
    purple: Color(0xd699b6),
    gray: Color(0x859289),
    dark: true,
};

pub static EVERFOREST_LIGHT: Palette = Palette {
    bg: Color(0xfdf6e3),
    surface: Color(0xf4f0d9),
    surface_high: Color(0xefebd4),
    outline: Color(0xe0dcc7),
    fg: Color(0x5c6a72),
    fg_dim: Color(0x829181),
    primary: Color(0x8da101),
    red: Color(0xf85552),
    orange: Color(0xf57d26),
    yellow: Color(0xdfa000),
    green: Color(0x8da101),
    aqua: Color(0x35a77c),
    blue: Color(0x3a94c5),
    purple: Color(0xdf69ba),
    gray: Color(0x939f91),
    dark: false,
};

pub static NORD: Palette = Palette {
    bg: Color(0x2e3440),
    surface: Color(0x3b4252),
    surface_high: Color(0x434c5e),
    outline: Color(0x4c566a),
    fg: Color(0xeceff4),
    fg_dim: Color(0xd8dee9),
    primary: Color(0x88c0d0),
    red: Color(0xbf616a),
    orange: Color(0xd08770),
    yellow: Color(0xebcb8b),
    green: Color(0xa3be8c),
    aqua: Color(0x8fbcbb),
    blue: Color(0x81a1c1),
    purple: Color(0xb48ead),
    gray: Color(0x7b88a1),
    dark: true,
};

pub static DRACULA: Palette = Palette {
    bg: Color(0x282a36),
    surface: Color(0x2f3142),
    surface_high: Color(0x383a4a),
    outline: Color(0x44475a),
    fg: Color(0xf8f8f2),
    fg_dim: Color(0xa9abb8),
    primary: Color(0xbd93f9),
    red: Color(0xff5555),
    orange: Color(0xffb86c),
    yellow: Color(0xf1fa8c),
    green: Color(0x50fa7b),
    aqua: Color(0x8be9fd),
    blue: Color(0x6272a4),
    purple: Color(0xbd93f9),
    gray: Color(0x6272a4),
    dark: true,
};

pub static ONE_DARK: Palette = Palette {
    bg: Color(0x282c34),
    surface: Color(0x2f343e),
    surface_high: Color(0x353b45),
    outline: Color(0x3e4451),
    fg: Color(0xabb2bf),
    fg_dim: Color(0x7f848e),
    primary: Color(0x61afef),
    red: Color(0xe06c75),
    orange: Color(0xd19a66),
    yellow: Color(0xe5c07b),
    green: Color(0x98c379),
    aqua: Color(0x56b6c2),
    blue: Color(0x61afef),
    purple: Color(0xc678dd),
    gray: Color(0x5c6370),
    dark: true,
};

pub static CRIMSON_DARK: Palette = Palette {
    bg: Color(0x15140f),
    surface: Color(0x1f1d18),
    surface_high: Color(0x2b2922),
    outline: Color(0x333027),
    fg: Color(0xf1ede4),
    fg_dim: Color(0xa39d92),
    primary: Color(0xff4a5e),
    red: Color(0xff4a5e),
    orange: Color(0xf0a040),
    yellow: Color(0xe8c547),
    green: Color(0x4cc38a),
    aqua: Color(0x4fc1c6),
    blue: Color(0x6ea8fe),
    purple: Color(0xc49bff),
    gray: Color(0x8a857b),
    dark: true,
};

pub static CRIMSON_LIGHT: Palette = Palette {
    bg: Color(0xf6f4ef),
    surface: Color(0xffffff),
    surface_high: Color(0xece7dc),
    outline: Color(0xe4dfd5),
    fg: Color(0x1d1b18),
    fg_dim: Color(0x6f6a62),
    primary: Color(0xc8102e),
    red: Color(0xc8102e),
    orange: Color(0xb35c00),
    yellow: Color(0x9a7400),
    green: Color(0x1f7a4d),
    aqua: Color(0x0f766e),
    blue: Color(0x1d4ed8),
    purple: Color(0x7c3aed),
    gray: Color(0x6f6a62),
    dark: false,
};

/// The themes in the order Settings lists them.
pub static THEMES: [Theme; 10] = [
    Theme {
        id: "gruvbox",
        name: "Gruvbox",
        dark: Some(&GRUVBOX_DARK),
        light: Some(&GRUVBOX_LIGHT),
        note: Some("theme.follows_system"),
    },
    Theme {
        id: "gruvbox_dark",
        name: "Gruvbox Dark",
        dark: Some(&GRUVBOX_DARK),
        light: None,
        note: None,
    },
    Theme {
        id: "gruvbox_light",
        name: "Gruvbox Light",
        dark: None,
        light: Some(&GRUVBOX_LIGHT),
        note: None,
    },
    Theme {
        id: "catppuccin",
        name: "Catppuccin (Mocha / Latte)",
        dark: Some(&CATPPUCCIN_MOCHA),
        light: Some(&CATPPUCCIN_LATTE),
        note: None,
    },
    Theme {
        id: "solarized",
        name: "Solarized",
        dark: Some(&SOLARIZED_DARK),
        light: Some(&SOLARIZED_LIGHT),
        note: None,
    },
    Theme {
        id: "everforest",
        name: "Everforest",
        dark: Some(&EVERFOREST_DARK),
        light: Some(&EVERFOREST_LIGHT),
        note: None,
    },
    Theme {
        id: "nord",
        name: "Nord",
        dark: Some(&NORD),
        light: None,
        note: None,
    },
    Theme {
        id: "dracula",
        name: "Dracula",
        dark: Some(&DRACULA),
        light: None,
        note: None,
    },
    Theme {
        id: "one_dark",
        name: "One Dark",
        dark: Some(&ONE_DARK),
        light: None,
        note: None,
    },
    Theme {
        id: "crimson",
        name: "Crimson",
        dark: Some(&CRIMSON_DARK),
        light: Some(&CRIMSON_LIGHT),
        note: None,
    },
];

/// Old ids still found in saved settings, each with the theme that replaced it.
pub const RENAMED: [(&str, &str); 1] = [("optcg", "crimson")];

/// The theme with that id (or its renamed successor); an unknown id gets the default.
pub fn get(id: &str) -> &'static Theme {
    let id = RENAMED
        .iter()
        .find(|(old, _)| *old == id)
        .map_or(id, |(_, new)| *new);
    THEMES
        .iter()
        .find(|theme| theme.id == id)
        .or_else(|| THEMES.iter().find(|theme| theme.id == DEFAULT_THEME))
        .unwrap_or(&THEMES[0])
}
