/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/27 11:33:43.555513
+ Revised: 	2026/12/27 12:16:17.229869
*/

//! The one way to change the language: a control that shows the flag of the language in use and opens a list where each
//! language is its flag and its own name. "System" isn't in the list, because it isn't a language: until one is picked,
//! the app speaks the system's and shows that one's flag.
//!
//! The flags are drawings of the app's own (`assets/languages`), all as large; the countries' are in
//! [`flags`](crate::flags).

use crate::{
    controls::{Choice, Dropdown},
    settings::save,
    theme,
};
use bounty_board_i18n::{LANGUAGES, language, t};
use bounty_board_settings::SettingsRepository;
use gpui::{
    App, Div, Image, ImageFormat, ParentElement, RenderImage, SharedString, Styled, div, img, px,
};
use image::{Frame, RgbaImage};
use std::sync::{Arc, OnceLock};

const TARGET: &str = "bounty_board::flags";
/// A flag as drawn, without its border: half of its file's size, so it is sharp on a screen at 200 % too.
const WIDTH: f32 = 24.0;
const HEIGHT: f32 = 16.0;
/// Round it, so the white ones have an edge on a light page.
const BORDER: f32 = 1.0;

/// A language's flag: its file, and that file drawn, the first time it is asked for.
struct Flag {
    language: &'static str,
    svg: &'static [u8],
    drawn: OnceLock<Option<Arc<RenderImage>>>,
}

macro_rules! flag {
    ($language:literal) => {
        Flag {
            language: $language,
            svg: include_bytes!(concat!("../assets/languages/", $language, ".svg")),
            drawn: OnceLock::new(),
        }
    };
}

static FLAGS: [Flag; LANGUAGES.len()] = [
    flag!("en"),
    flag!("es"),
    flag!("gl"),
    flag!("fr"),
    flag!("de"),
    flag!("it"),
    flag!("ja"),
];

/// How the closed control shows the language in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Its flag and its name, under "Language": in Settings.
    Named,
    /// Its flag alone: in the corner of a screen that comes before the app's own.
    Alone,
}

/// The control: a pick is saved in `settings`, which the app's language follows; a refused save is told.
pub fn language_picker(settings: &Arc<dyn SettingsRepository>, shown: Shown) -> Dropdown {
    let in_use = language();
    let settings = Arc::clone(settings);
    let picker = Dropdown::new("language", languages(), in_use)
        .on_pick(move |code, _, cx| pick(&*settings, code, cx));
    match shown {
        Shown::Named => picker.label(t("settings.language.label")),
        Shown::Alone => picker.mark_alone().tooltip(spoken_name(in_use)),
    }
}

/// Speak `code` from now on.
pub fn pick(settings: &dyn SettingsRepository, code: &str, cx: &mut App) {
    tracing::info!(target: TARGET, "language {code} picked");
    let _told = save(settings, |saved| code.clone_into(&mut saved.language), cx);
    cx.refresh_windows();
}

/// "Language: Galego": the control in words.
fn spoken_name(code: &str) -> SharedString {
    let name = LANGUAGES.iter().find(|(one, _)| *one == code);
    let name = name.map_or(code, |(_, name)| name);
    format!("{}: {name}", t("settings.language.label")).into()
}

/// Every language by its own name, with its flag.
pub fn languages() -> Vec<Choice> {
    let choices = LANGUAGES.map(|(code, name)| Choice::new(code, name).language(code));
    choices.into()
}

/// The flag of the language `code`; an empty frame, and why in the log, when it can't be drawn.
pub fn language_flag(code: &str, cx: &App) -> Div {
    div()
        .flex_none()
        .w(px(WIDTH + 2.0 * BORDER))
        .h(px(HEIGHT + 2.0 * BORDER))
        .border(px(BORDER))
        .border_color(theme::active(cx).outline)
        .children(drawn(code, cx).map(|flag| img(flag).w(px(WIDTH)).h(px(HEIGHT))))
}

fn drawn(code: &str, cx: &App) -> Option<Arc<RenderImage>> {
    let Some(flag) = FLAGS.iter().find(|flag| flag.language == code) else {
        tracing::error!(target: TARGET, "no flag for the language {code:?}");
        return None;
    };
    flag.drawn.get_or_init(|| draw(flag, cx)).clone()
}

fn draw(flag: &Flag, cx: &App) -> Option<Arc<RenderImage>> {
    let image = Image::from_bytes(ImageFormat::Svg, flag.svg.to_vec());
    let pixels = image.to_image_data(cx.svg_renderer());
    pixels
        .inspect_err(|error| {
            tracing::error!(target: TARGET, "the flag of {} can't be drawn: {error:#}", flag.language);
        })
        .ok()
        .and_then(|drawn| blue_first(&drawn))
}

/// gpui 0.2.2 leaves a drawing's pixels red first, where the pictures it shows are blue first.
fn blue_first(drawn: &RenderImage) -> Option<Arc<RenderImage>> {
    let size = drawn.size(0);
    let (width, height) = (
        size.width.0.try_into().ok()?,
        size.height.0.try_into().ok()?,
    );
    let mut pixels = RgbaImage::from_raw(width, height, drawn.as_bytes(0)?.to_vec())?;
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use super::{FLAGS, HEIGHT, WIDTH, drawn, languages, spoken_name};
    use crate::controls::Mark;
    use bounty_board_i18n::LANGUAGES;
    use gpui::{TestAppContext, px, size};

    #[test]
    fn unit_every_language_is_listed_by_its_own_name_with_its_flag() {
        let listed: Vec<_> = languages()
            .into_iter()
            .map(|one| (one.key.to_string(), one.text.to_string(), one.mark))
            .collect();
        let expected = LANGUAGES
            .map(|(code, name)| (code.into(), name.into(), Some(Mark::Language(code.into()))));
        assert_eq!(listed, expected);
        assert_eq!(
            FLAGS.each_ref().map(|flag| flag.language),
            LANGUAGES.map(|(code, _)| code)
        );
    }

    #[test]
    fn unit_the_control_says_the_language_in_words() {
        assert_eq!(spoken_name("gl"), "Language: Galego");
    }

    #[gpui::test]
    fn unit_every_flag_is_drawn_as_large(cx: &mut TestAppContext) {
        for (code, _) in LANGUAGES {
            let flag = cx.update(|cx| drawn(code, cx)).expect(code);
            let pixels = flag.size(0).map(|side| px(side.0 as f32));
            assert_eq!(pixels, size(px(2.0 * WIDTH), px(2.0 * HEIGHT)), "{code}");
        }
    }

    /// The top left pixel, blue first: a flag drawn red first is another country's.
    #[gpui::test]
    fn unit_a_flag_keeps_its_colours(cx: &mut TestAppContext) {
        for (code, corner) in [
            ("fr", [0x91, 0x00, 0x00, 0xff]),
            ("es", [0x1b, 0x15, 0xaa, 0xff]),
            ("gl", [0xcc, 0x99, 0x00, 0xff]),
        ] {
            let flag = cx.update(|cx| drawn(code, cx)).expect(code);
            assert_eq!(
                flag.as_bytes(0).map(|bytes| &bytes[..4]),
                Some(&corner[..]),
                "{code}"
            );
        }
    }
}
