/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:18.799754
+ Revised: 	2026/12/22 11:00:21.629307
*/

//! What this app is: its version and build, who makes it, its licence, and where to find its source and its changes.
//! What others made is on the Credits page.

use crate::{Services, SettingsTab};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Located, TITLE,
    controls::{Link, SelectableText, section},
    links,
    pictures::{BuiltIn, built_in},
    style::{HEADING, SMALL, TINY, column, row},
    theme,
};
use bounty_board_update::names::release_target;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, ImageFormat, IntoElement, ParentElement, Styled,
    div, px,
};
use std::sync::Arc;

pub(crate) const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const AUTHOR: &str = "Ran# · ran.hash@proton.me";
const COMPANY: &str = "https://breren.com";
/// The licence's name and version, as the repository's `LICENSE` file states them.
pub(crate) const LICENCE: &str = "PayBack License (PBL) v2.0";
/// How wide and high the two pictures are: the logo's rings need the room.
const PICTURE: f32 = 48.0;

/// The small links: each one's name, its words' key, and the page it opens under the repository's.
pub(crate) const LINKS: [(&str, &str, &str); 4] = [
    ("about-source", "settings.about.source", ""),
    ("about-releases", "settings.about.releases", "/releases"),
    (
        "about-changelog",
        "settings.about.changelog",
        "/blob/main/CHANGELOG.md",
    ),
    ("about-report", "settings.about.report", "/issues"),
];

static ICON: BuiltIn = BuiltIn::new(ImageFormat::Png, include_bytes!("../../assets/icon-96.png"));

/// Breren's logo in the colours for a light page, and in those for a dark one: gpui reads no media query, and the
/// original's (`breren-logo.svg`) is a warning in the log each time it is read.
static LOGOS: [BuiltIn; 2] = [
    BuiltIn::new(
        ImageFormat::Svg,
        include_bytes!("../../assets/breren-logo-light.svg"),
    ),
    BuiltIn::new(
        ImageFormat::Svg,
        include_bytes!("../../assets/breren-logo-dark.svg"),
    ),
];

fn logo(cx: &App) -> &'static BuiltIn {
    &LOGOS[usize::from(theme::active(cx).dark)]
}

/// The version in use and which build it is.
pub(crate) fn built(version: &str) -> String {
    match release_target() {
        Some(target) => t_with(
            "settings.about.release",
            &[("version", &version), ("target", &target)],
        ),
        None => t_with("settings.about.from_source", &[("version", &version)]),
    }
}

fn link(id: &'static str, text: String, (url, services): (String, &Services)) -> Link {
    let browsers = Arc::clone(&services.browsers);
    let shown = url.clone();
    Link::new(id, text)
        .tooltip(shown)
        .on_click(move |_, _, cx| links::open(&browsers, &url, cx))
}

/// A picture with what is said of it beside it.
fn pictured(picture: AnyElement, said: Div) -> Div {
    row().gap_3().child(picture).child(said.flex_1().min_w_0())
}

fn app(version: &str, cx: &App) -> Div {
    let name = div()
        .text_size(px(HEADING))
        .font_weight(FontWeight::SEMIBOLD)
        .child(TITLE);
    let version = div()
        .text_size(px(SMALL))
        .text_color(theme::active(cx).fg_dim)
        .child(SelectableText::new("about-version", built(version)));
    let said = column()
        .child(name)
        .child(div().child(t("settings.about.what")))
        .child(version);
    let icon = built_in("about-icon", (&ICON, TITLE), PICTURE, cx);
    pictured(icon, said)
}

fn makers(services: &Services, cx: &App) -> Div {
    let company = link(
        "about-company",
        t("settings.about.company"),
        (COMPANY.to_owned(), services),
    );
    let licence = link(
        "about-licence",
        LICENCE.to_owned(),
        (format!("{REPOSITORY}/blob/main/LICENSE"), services),
    );
    let said = column()
        .gap(px(2.0))
        .child(SelectableText::new("about-author", AUTHOR))
        .child(div().flex().child(company))
        .child(div().flex().child(licence));
    let company = t("settings.about.company");
    pictured(
        built_in("about-logo", (logo(cx), company), PICTURE, cx),
        said,
    )
}

fn small_links(services: &Services, cx: &Context<SettingsTab>) -> Div {
    let pages = LINKS.map(|(id, key, page)| {
        link(id, t(key), (format!("{REPOSITORY}{page}"), services)).into_any_element()
    });
    let credits = Link::new("about-credits", t("settings.credits.title"))
        .on_click(cx.listener(|tab, _, _, cx| tab.open_credits(cx)));
    let all: Vec<AnyElement> = pages
        .into_iter()
        .chain([credits.into_any_element()])
        .collect();
    row()
        .flex_wrap()
        .gap_x(px(16.0))
        .gap_y(px(4.0))
        .text_size(px(SMALL))
        .children(all)
}

/// `version` is the one in use.
pub(crate) fn drawn(
    version: &str,
    services: &Services,
    cx: &Context<SettingsTab>,
) -> impl IntoElement + use<> {
    let independent = div()
        .text_size(px(TINY))
        .text_color(theme::active(cx).fg_dim)
        .child(t("settings.about.independent"));
    section(&t("settings.about.title"), None, cx)
        .gap(px(14.0))
        .child(app(version, cx))
        .child(makers(services, cx))
        .child(small_links(services, cx))
        .child(independent)
        .located("settings-about")
}
