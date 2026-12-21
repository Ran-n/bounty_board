/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:16.603022
+ Revised: 	2026/12/20 15:58:16.603022
*/

//! The Credits page, opened from a small link in About: whose work the app is built with, and every library with its
//! licence to read in place.

mod written;

use crate::{Services, layout::slug};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Icon, Located,
    controls::{CardList, Expandable, IconButton, Link, card},
    links,
    style::{SMALL, TITLE, column, note, row},
};
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, IntoElement, ListState,
    ParentElement, Render, Styled, Window, div, px,
};
use std::{collections::BTreeSet, sync::Arc};
pub(crate) use written::{Works, works};

const OSM_COPYRIGHT: &str = "https://www.openstreetmap.org/copyright";
const ESRI_TERMS: &str = "https://www.esri.com/en-us/legal/terms/full-master-agreement";
const ESRI: &str = "Esri, HERE, Garmin and the GIS user community";
const FLAGS: &str = "https://flagcdn.com";
/// The first rows of the page: what isn't a library.
const BEFORE: usize = 1;

/// The user goes back to the settings.
pub(crate) struct Closed;

impl EventEmitter<Closed> for Credits {}

pub(crate) struct Credits {
    services: Services,
    works: &'static Works,
    /// The rows whose licence is open.
    open: BTreeSet<Row>,
    list: ListState,
}

/// A row with a licence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Row {
    Font,
    Library(usize),
}

impl Credits {
    pub fn new(services: Services) -> Self {
        let works = works();
        Self {
            services,
            list: CardList::state(BEFORE + works.libraries.len()),
            works,
            open: BTreeSet::new(),
        }
    }

    pub fn toggle(&mut self, row: Row, cx: &mut Context<Self>) {
        if !self.open.remove(&row) {
            self.open.insert(row);
        }
        let at = match row {
            Row::Font => 0,
            Row::Library(library) => BEFORE + library,
        };
        self.list.splice(at..at + 1, 1); // it is another height now
        cx.notify();
    }

    /// A licence that opens under its row's title.
    fn licence(&self, row: Row, (title, text): (String, String), cx: &Context<Self>) -> Expandable {
        let id = match row {
            Row::Font => "credit-font".to_owned(),
            Row::Library(at) => format!("credit-{}", slug(&self.works.libraries[at].to_string())),
        };
        let open = self.open.contains(&row);
        let shown = open.then(|| div().px_2().pb_2().text_size(px(SMALL)).child(text));
        Expandable::new(id, title, open)
            .on_toggle(cx.listener(move |this, _, _, cx| this.toggle(row, cx)))
            .children(shown)
    }

    fn link(&self, id: &'static str, text: String, url: &'static str) -> AnyElement {
        let browsers = Arc::clone(&self.services.browsers);
        let link = Link::new(id, text)
            .tooltip(url)
            .on_click(move |_, _, cx| links::open(&browsers, url, cx));
        div().flex().child(link).into_any_element()
    }

    /// What isn't a library: the icons, the flags and the maps.
    fn others(&self, cx: &Context<Self>) -> AnyElement {
        let font = (t("settings.credits.icons"), self.works.font().to_owned());
        let libraries = t_with(
            "settings.credits.libraries",
            &[("count", &self.works.libraries.len())],
        );
        let sources = column()
            .gap_2()
            .px_2()
            .child(self.link("credit-flags", t("settings.credits.flags"), FLAGS))
            .child(self.link("credit-places", t("settings.credits.places"), OSM_COPYRIGHT))
            .child(self.link(
                "credit-maps",
                t_with("settings.credits.maps", &[("source", &ESRI)]),
                ESRI_TERMS,
            ));
        let whole = card(cx)
            .w_full()
            .child(self.licence(Row::Font, font, cx))
            .child(sources);
        column()
            .w_full()
            .gap_3()
            .pb_2()
            .child(note(t("settings.credits.intro"), cx))
            .child(whole)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(libraries))
            .into_any_element()
    }

    fn row(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        let Some(at) = at.checked_sub(BEFORE) else {
            return self.others(cx);
        };
        let library = &self.works.libraries[at];
        let title = format!("{library} · {}", library.licence_names());
        let text = self.works.licences_of(library);
        let row = self.licence(Row::Library(at), (title, text), cx);
        div().w_full().child(row).into_any_element()
    }
}

/// The page's rows, drawn as the list asks for them.
fn rows(credits: &Entity<Credits>, list: &ListState) -> CardList {
    let credits = credits.clone();
    CardList::new("credits", list, move |at, _, cx: &mut App| {
        credits.update(cx, |credits, cx| credits.row(at, cx))
    })
}

impl Render for Credits {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let back = IconButton::new("credits-back", Icon::ArrowBack, t("settings.credits.back"))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed)));
        let title = div()
            .text_size(px(TITLE * 0.8))
            .font_weight(FontWeight::SEMIBOLD)
            .child(t("settings.credits.title"));
        column()
            .size_full()
            .gap_2()
            .child(row().gap_2().child(back).child(title))
            .child(rows(&cx.entity(), &self.list))
            .located("settings-credits")
    }
}

#[cfg(feature = "test-driver")]
impl Credits {
    pub fn told(&self) -> serde_json::Value {
        serde_json::json!({
            "libraries": self.works.libraries.len(),
            "open": self.open.iter().map(|row| format!("{row:?}")).collect::<Vec<_>>(),
        })
    }
}
