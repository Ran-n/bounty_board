/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.588116
+ Revised: 	2026/12/23 04:18:08.828111
*/

//! Ported from `tests/ui/test_themes.py` (the Flet `material_theme` cases move to the controls that use the
//! palette, in phase 3), plus the differential golden: the catalogue equals the Python app's.

use super::{
    Brightness, DEFAULT_THEME, NoPalette, Palette, RENAMED, Role, THEMES, Theme,
    catalogue::{GRUVBOX_DARK, GRUVBOX_LIGHT, NORD},
    color::{Color, READABLE, contrast, mix, readable},
    get,
};
use proptest::prelude::*;

fn palettes() -> Vec<&'static Palette> {
    THEMES
        .iter()
        .flat_map(|theme| [theme.dark, theme.light])
        .flatten()
        .collect()
}

#[test]
fn test_default_is_gruvbox_following_system() {
    assert_eq!(DEFAULT_THEME, "gruvbox");
    assert!(get("gruvbox").follows_system());
}

#[test]
fn test_unknown_theme_falls_back_to_default() {
    assert_eq!(get("nope").id, DEFAULT_THEME);
}

#[test]
fn test_a_theme_without_any_palette_is_refused() {
    let empty = Theme {
        id: "empty",
        name: "Empty",
        dark: None,
        light: None,
        note: None,
    };
    assert_eq!(
        empty.resolve(Brightness::Light),
        Err(NoPalette { id: "empty" })
    );
    let dark_only = Theme {
        dark: Some(&GRUVBOX_DARK),
        ..empty
    };
    assert_eq!(dark_only.resolve(Brightness::Light), Ok(&GRUVBOX_DARK));
}

#[test]
fn test_renamed_theme_ids_resolve_to_their_successor() {
    for (old, new) in RENAMED {
        assert!(THEMES.iter().any(|theme| theme.id == new));
        assert_eq!(get(old).id, new);
    }
}

#[test]
fn test_apply() {
    let cases = [
        ("gruvbox", Brightness::Dark, &GRUVBOX_DARK),
        ("gruvbox", Brightness::Light, &GRUVBOX_LIGHT),
        ("gruvbox_light", Brightness::Dark, &GRUVBOX_LIGHT),
        ("nord", Brightness::Light, &NORD),
    ];
    for (id, system, palette) in cases {
        assert_eq!(get(id).resolve(system), Ok(palette), "{id} {system:?}");
    }
}

#[test]
fn test_every_theme_is_complete() {
    for theme in &THEMES {
        assert!(theme.resolve(Brightness::Dark).is_ok(), "{}", theme.id);
    }
}

#[test]
fn test_mix() {
    let cases = [
        (0xffffff, 0x000000, 1.0, 0xffffff),
        (0xffffff, 0x000000, 0.0, 0x000000),
        (0xff0000, 0x0000ff, 0.5, 0x800080),
    ];
    for (color, other, amount, expected) in cases {
        assert_eq!(mix(Color(color), Color(other), amount), Color(expected));
    }
}

#[test]
fn test_contrast_runs_from_1_to_21() {
    assert!((contrast(Color(0x123456), Color(0x123456)) - 1.0).abs() < 1e-9);
    assert!((contrast(Color(0x000000), Color(0xffffff)) - 21.0).abs() < 1e-9);
}

#[test]
fn test_readable_keeps_a_colour_that_already_reads() {
    assert_eq!(
        readable(Color(0xffffff), Color(0x000000), Color(0xff0000), READABLE),
        Color(0xffffff)
    );
}

#[test]
fn test_readable_moves_toward_the_target_until_it_reads() {
    let out = readable(Color(0x333333), Color(0x000000), Color(0xffffff), READABLE);
    assert_ne!(out, Color(0x333333));
    assert!(contrast(out, Color(0x000000)) >= READABLE);
}

#[test]
fn test_readable_gives_the_target_when_nothing_reads() {
    assert_eq!(
        readable(Color(0x777777), Color(0x777777), Color(0x787878), READABLE),
        Color(0x787878)
    );
}

#[test]
fn test_tonal_badge_text_is_readable() {
    for palette in palettes() {
        for role in Role::ALL {
            assert!(
                contrast(palette.ink(role), palette.tint(role)) >= READABLE,
                "{role:?}"
            );
        }
    }
}

#[test]
fn test_text_on_a_solid_fill_is_the_better_of_bg_and_fg() {
    for palette in palettes() {
        for role in Role::ALL {
            let fill = palette.role(role);
            let best = contrast(palette.bg, fill).max(contrast(palette.fg, fill));
            assert!((contrast(palette.on(fill), fill) - best).abs() < 1e-12);
        }
    }
}

#[test]
fn test_selected_states_are_a_primary_tint_not_a_grey() {
    for palette in palettes() {
        let soft = palette.primary_soft();
        assert!(![palette.surface, palette.surface_high, palette.bg].contains(&soft));
    }
}

#[test]
fn test_the_catalogue_is_the_python_apps() {
    let golden: serde_json::Value = serde_json::from_str(include_str!("../../goldens/themes.json"))
        .expect("the golden is JSON");
    assert_eq!(themes_as_json(), golden);
}

proptest! {
    #[test]
    fn property_a_mix_stays_between_its_two_colours(a in 0u32..=0xff_ffff, b in 0u32..=0xff_ffff, amount in 0.0f64..=1.0) {
        let mixed = mix(Color(a), Color(b), amount).0.to_be_bytes();
        let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
        for i in 1..4 {
            prop_assert!(mixed[i] >= a[i].min(b[i]) && mixed[i] <= a[i].max(b[i]));
        }
    }
}

const ROLE_NAMES: [(Role, &str); 7] = [
    (Role::New, "new"),
    (Role::Changed, "changed"),
    (Role::Soon, "soon"),
    (Role::Info, "info"),
    (Role::Removed, "removed"),
    (Role::Danger, "danger"),
    (Role::Accent, "accent"),
];

/// The catalogue in the golden's shape (`scripts/rust_goldens.py` at tag `v1.0.0` writes the Python side).
fn themes_as_json() -> serde_json::Value {
    use serde_json::json;
    let palette = |palette: Option<&Palette>| {
        palette.map(|p| {
            let roles = |f: &dyn Fn(Role) -> Color| -> serde_json::Map<String, serde_json::Value> {
                ROLE_NAMES.iter().map(|(role, name)| ((*name).to_owned(), json!(f(*role).hex()))).collect()
            };
            json!({
                "bg": p.bg.hex(), "surface": p.surface.hex(), "surface_high": p.surface_high.hex(),
                "outline": p.outline.hex(), "fg": p.fg.hex(), "fg_dim": p.fg_dim.hex(), "primary": p.primary.hex(),
                "red": p.red.hex(), "orange": p.orange.hex(), "yellow": p.yellow.hex(), "green": p.green.hex(),
                "aqua": p.aqua.hex(), "blue": p.blue.hex(), "purple": p.purple.hex(), "gray": p.gray.hex(),
                "dark": p.dark, "primary_soft": p.primary_soft().hex(),
                "tint": roles(&|role| p.tint(role)), "ink": roles(&|role| p.ink(role)),
                "on": roles(&|role| p.on(p.role(role))),
            })
        })
    };
    let themes: Vec<_> = THEMES
        .iter()
        .map(|t| json!({"id": t.id, "name": t.name, "note": t.note, "dark": palette(t.dark), "light": palette(t.light)}))
        .collect();
    let renamed: serde_json::Map<_, _> = RENAMED
        .iter()
        .map(|(old, new)| ((*old).to_owned(), json!(new)))
        .collect();
    json!({"default": DEFAULT_THEME, "renamed": renamed, "themes": themes})
}

/// What the TCG+ window's title bar is drawn in: the palette activated last, read from another thread; Gruvbox's
/// dark one before any.
#[test]
fn unit_the_palette_shown_last_is_read_from_any_thread() {
    let shown = super::active::Shown::new();
    assert!(std::ptr::eq(shown.get(), &GRUVBOX_DARK));
    shown.set(&NORD);
    let read = std::thread::scope(|scope| scope.spawn(|| shown.get()).join().expect("no panic"));
    assert!(std::ptr::eq(read, &NORD));
    shown.set(&GRUVBOX_LIGHT);
    assert!(std::ptr::eq(shown.get(), &GRUVBOX_LIGHT));
}
