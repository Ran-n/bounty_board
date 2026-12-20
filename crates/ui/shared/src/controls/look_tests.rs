/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:10.842391
+ Revised: 	2026/12/20 02:48:10.842391
*/

//! The button looks in every theme: the ported cases of `tests/ui/test_themes.py` and `test_background_work.py`
//! that asked how Material's themes were filled in.

use super::{Availability, Emphasis, look};
use crate::theme::{Palette, THEMES};
use gpui::Hsla;

fn palettes() -> impl Iterator<Item = &'static Palette> {
    let pairs = THEMES.iter().flat_map(|theme| [theme.dark, theme.light]);
    pairs.flatten()
}

#[test]
fn test_no_surface_is_darker_than_the_page_in_dark_themes() {
    let light = |color: crate::Color| Hsla::from(color).l;
    for palette in palettes().filter(|palette| palette.dark) {
        for surface in [palette.surface, palette.surface_high] {
            assert!(light(surface) >= light(palette.bg), "{palette:?}");
        }
    }
}

#[test]
fn test_card_text_buttons_use_the_text_colour_with_an_accent_icon() {
    for palette in palettes() {
        let quiet = look(Emphasis::Quiet, Availability::Enabled, palette);
        assert_eq!(quiet.text, palette.fg.into());
        assert_eq!(quiet.icon, palette.primary.into());
    }
}

#[test]
fn regression_disabled_text_buttons_are_dimmed() {
    for palette in palettes() {
        let enabled = look(Emphasis::Quiet, Availability::Enabled, palette);
        let disabled = look(Emphasis::Quiet, Availability::Disabled, palette);
        assert_ne!(disabled.text, enabled.text);
        assert_ne!(disabled.icon, enabled.icon);
        assert_eq!(disabled.text, Hsla::from(palette.fg).opacity(0.38));
        assert_eq!(disabled.icon, Hsla::from(palette.fg).opacity(0.38));
    }
}

#[test]
fn regression_a_coloured_button_dims_when_disabled() {
    for palette in palettes() {
        let enabled = look(Emphasis::Danger, Availability::Enabled, palette);
        let disabled = look(Emphasis::Danger, Availability::Disabled, palette);
        assert_eq!(enabled.fill, Some(palette.red.into()));
        assert_ne!(disabled.fill, enabled.fill);
        assert_ne!(disabled.text, enabled.text);
    }
}

#[test]
fn regression_other_button_kinds_keep_materials_own_disabled_look() {
    // Material's: the text colour at 38 %, over 12 % of it where the button is filled.
    for palette in palettes() {
        let fg = Hsla::from(palette.fg);
        for emphasis in [Emphasis::Primary, Emphasis::Secondary, Emphasis::Danger] {
            let enabled = look(emphasis, Availability::Enabled, palette);
            let disabled = look(emphasis, Availability::Disabled, palette);
            assert_eq!(disabled.text, fg.opacity(0.38), "{emphasis:?}");
            assert_eq!(disabled.fill, enabled.fill.map(|_| fg.opacity(0.12)));
            assert_eq!(disabled.edge.is_some(), enabled.edge.is_some());
        }
    }
}

#[test]
fn unit_every_kind_looks_different_disabled_and_stays_put_under_the_pointer() {
    for palette in palettes() {
        for emphasis in Emphasis::ALL {
            let enabled = look(emphasis, Availability::Enabled, palette);
            let disabled = look(emphasis, Availability::Disabled, palette);
            assert_ne!(enabled.text, disabled.text, "{emphasis:?}");
            assert_ne!(Some(enabled.hover), enabled.fill, "the pointer shows");
            let still = disabled.fill.unwrap_or(gpui::transparent_black());
            assert_eq!(disabled.hover, still, "nothing answers the pointer");
        }
    }
}
