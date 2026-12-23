/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:22.072588
+ Revised: 	2026/12/20 22:50:27.852802
*/

//! What the user follows: the regions whose tournaments alert, and the words a new event page must have to.

use crate::{
    Services,
    kept::{Kept, Text},
    layout::{chips, slug},
};
use bounty_board_core::words::parse_keywords;
use bounty_board_i18n::{label, t};
use bounty_board_settings::{
    ALL_REGIONS, KNOWN_REGIONS,
    choices::{follows_every_region, toggle_region},
};
use bounty_board_ui_shared::{
    Located,
    controls::{Chip, section},
    settings::save,
};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window};

const KEYWORDS_WIDTH: f32 = 520.0;

pub(crate) struct Following {
    services: Services,
    keywords: Kept,
}

impl Following {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let keywords = Text {
            id: "following-keywords",
            read: |settings| settings.event_keywords.join(", "),
            write: |settings, typed| settings.event_keywords = parse_keywords(typed),
        };
        Self {
            keywords: Kept::text(keywords, &services.settings, window, cx),
            services,
        }
    }

    /// The followed words as the field holds them now, typed or saved, and whether it has the keyboard.
    #[cfg(feature = "test-driver")]
    pub fn typed(&self, window: &Window, cx: &gpui::App) -> serde_json::Value {
        let input = self.keywords.field().read(cx).input().read(cx);
        serde_json::json!({"text": input.text(), "focused": input.is_focused(window)})
    }

    pub fn show_saved(&mut self, cx: &mut Context<Self>) {
        self.keywords.show_saved(cx);
        cx.notify();
    }

    /// A click on a region's chip, or on the one of them all; a refused change is told, and the chips stay.
    pub fn toggle(&mut self, region: &str, cx: &mut Context<Self>) {
        let settings = &*self.services.settings;
        let _told = save(
            settings,
            |settings| toggle_region(&mut settings.regions, region),
            cx,
        );
        cx.notify();
    }

    fn chips(&self, cx: &Context<Self>) -> Vec<Chip> {
        let followed = &self.services.settings.current().regions;
        let everything = follows_every_region(followed);
        let all = Chip::new("region-all", t("settings.following.all_regions"))
            .picked(everything)
            .on_click(cx.listener(|this, _, _, cx| this.toggle(ALL_REGIONS, cx)));
        let one = |region: &'static str| {
            let picked = everything || followed.iter().any(|one| one == region);
            Chip::new(format!("region-{}", slug(region)), label("region", region))
                .picked(picked)
                .enabled(!everything)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(region, cx)))
        };
        std::iter::once(all).chain(KNOWN_REGIONS.map(one)).collect()
    }
}

impl Render for Following {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let regions = self
            .chips(cx)
            .into_iter()
            .map(IntoElement::into_any_element);
        let keywords = self
            .keywords
            .drawn(cx)
            .label(t("settings.following.keywords"))
            .hint(t("settings.following.keywords_hint"))
            .width(KEYWORDS_WIDTH);
        section(
            &t("settings.following.title"),
            Some(t("settings.following.note")),
            cx,
        )
        .child(chips(regions))
        .child(gpui::div().max_w_full().child(keywords))
        .located("settings-following")
    }
}
