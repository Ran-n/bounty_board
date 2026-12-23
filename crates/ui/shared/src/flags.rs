/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.651823
+ Revised: 	2026/12/20 17:14:08.454440
*/

//! Country flags (40 px wide PNGs from flagcdn.com, public domain), embedded, because Windows draws flag emoji as
//! letters. Subdivision flags flagcdn lacks go by their ISO 3166-2 code (`es-ga`, Galicia, from Wikimedia Commons,
//! public domain).

use crate::{
    icons::{Icon, icon},
    theme,
};
use gpui::{
    App, Div, Image, ImageFormat, ParentElement, RenderImage, Styled, StyledImage, div, img, px,
};
use std::sync::{Arc, LazyLock, OnceLock};

/// By code, in order.
static FLAGS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/flags.rs"));
/// A flag as gpui draws it; `None` when it can't be read.
type Decoded = Option<Arc<RenderImage>>;

/// The same flags decoded, each the first time it is drawn.
static IMAGES: LazyLock<Vec<OnceLock<Decoded>>> =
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

/// The flag at `at`, decoded here and now (it is a few hundred bytes): given the PNG itself, gpui decodes it in the
/// background and draws an empty box until it has.
fn image_at(at: usize, cx: &App) -> Decoded {
    let decode = || {
        let (code, png) = FLAGS[at];
        let image = Image::from_bytes(ImageFormat::Png, png.to_vec());
        let decoded = image.to_image_data(cx.svg_renderer());
        decoded
            .inspect_err(|error| {
                tracing::error!(target: "bounty_board::flags", "the flag of {code:?} can't be read: {error:#}");
            })
            .ok()
    };
    IMAGES[at].get_or_init(decode).clone()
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
    match place_of(code).and_then(|at| image_at(at, cx)) {
        Some(flag) => place.child(
            img(flag)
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
    use super::{FLAGS as BUNDLED, flag, image_at};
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

    /// Decoded in the background, a flag was an empty box on its first frames, and in a picture taken then.
    #[gpui::test]
    fn regression_every_flag_is_decoded_when_it_is_first_drawn(cx: &mut gpui::TestAppContext) {
        for (at, (code, _)) in BUNDLED.iter().enumerate() {
            let [first, again] = [(); 2].map(|()| cx.update(|cx| image_at(at, cx)));
            let first = first.unwrap_or_else(|| panic!("{code} can't be read"));
            assert!(first.size(0).width.0 > 0, "{code}");
            let again = again.map(|flag| flag.id);
            assert_eq!(again, Some(first.id), "{code} is decoded once");
        }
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
