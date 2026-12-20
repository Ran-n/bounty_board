/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.651823
+ Revised: 	2026/12/20 02:48:12.651823
*/

//! Country flags (40 px wide PNGs from flagcdn.com, public domain), embedded, because Windows draws flag emoji as
//! letters. Subdivision flags flagcdn lacks go by their ISO 3166-2 code (`es-ga`, Galicia, from Wikimedia Commons,
//! public domain).

use crate::{
    icons::{Icon, icon},
    theme,
};
use gpui::{App, Div, Image, ImageFormat, ParentElement, Styled, StyledImage, div, img, px};
use std::sync::{Arc, LazyLock, OnceLock};

/// By code, in order.
static FLAGS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/flags.rs"));
/// The same flags as gpui draws them, each made the first time it is.
static IMAGES: LazyLock<Vec<OnceLock<Arc<Image>>>> =
    LazyLock::new(|| FLAGS.iter().map(|_| OnceLock::new()).collect());
/// How wide a flag is drawn.
pub const FLAG_WIDTH: f32 = 22.0;
/// The box a flag sits in, so a list of them lines up whatever each one's shape.
const FLAG_HEIGHT: f32 = 16.0;

/// The PNG of the flag for ISO country `code` (any case); `None` when there is none.
pub fn flag(code: &str) -> Option<&'static [u8]> {
    place_of(code).map(|at| FLAGS[at].1)
}

/// Where `code`'s flag is in [`FLAGS`].
fn place_of(code: &str) -> Option<usize> {
    if code.is_empty() {
        return None;
    }
    let code = code.to_lowercase();
    let found = FLAGS.binary_search_by_key(&code.as_str(), |(known, _)| known);
    if found.is_err() {
        tracing::warn!(target: "bounty_board::flags", "no flag image for {code:?}");
    }
    found.ok()
}

fn image_at(at: usize) -> Arc<Image> {
    let made = || Arc::new(Image::from_bytes(ImageFormat::Png, FLAGS[at].1.to_vec()));
    Arc::clone(IMAGES[at].get_or_init(made))
}

/// The country's flag, or a globe when there is none (no country picked).
pub fn flag_image(code: &str, cx: &App) -> Div {
    let place = div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(FLAG_WIDTH))
        .h(px(FLAG_HEIGHT));
    match place_of(code) {
        Some(at) => place.child(
            img(image_at(at))
                .max_w(px(FLAG_WIDTH))
                .max_h(px(FLAG_HEIGHT))
                .object_fit(gpui::ObjectFit::Contain),
        ),
        None => place.child(icon(
            Icon::Public,
            FLAG_HEIGHT + 2.0,
            theme::active(cx).fg_dim,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::flag;
    use bounty_board_events::phone_countries::PHONE_COUNTRIES;
    use bounty_board_i18n::{FLAGS, LANGUAGES};

    const PNG: &[u8] = b"\x89PNG";

    #[test]
    fn test_every_phone_country_has_a_bundled_flag() {
        let without: Vec<_> = PHONE_COUNTRIES
            .iter()
            .filter(|country| !flag(country.code).unwrap_or_default().starts_with(PNG))
            .map(|country| country.code)
            .collect();
        assert!(without.is_empty(), "{without:?}");
    }

    #[test]
    fn test_flag_ignores_case_and_is_none_when_missing() {
        assert!(flag("es").is_some() && flag("es") == flag("ES"));
        assert_eq!((flag(""), flag("zz")), (None, None));
    }

    #[test]
    fn test_every_language_has_a_bundled_flag() {
        for (language, _) in LANGUAGES {
            let code = FLAGS.iter().find(|(of, _)| *of == language);
            assert!(
                code.is_some_and(|(_, code)| flag(code).is_some()),
                "{language}"
            );
        }
    }
}
