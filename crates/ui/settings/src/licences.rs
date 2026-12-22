/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:16.603022
+ Revised: 	2026/12/22 17:37:47.481279
*/

//! About's "Read the licence" fold: the app's own licence, then, under a small "Third-party licences" heading, whose
//! work the app is built with (the icon font, the flags, the places, the maps and every library), each licence to read
//! in place. Closed, it is one line. Open, one list in a box of its own height draws the rows in sight only: the texts
//! run to over half a megabyte.

mod written;

use crate::{Services, layout::slug};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    Located,
    controls::{CardList, Expandable, Link, card},
    links,
    style::{SMALL, column},
};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, ListState, ParentElement,
    Render, Styled, Window, div, px,
};
use std::{collections::BTreeSet, sync::Arc};
pub(crate) use written::{Works, works};

const OSM_COPYRIGHT: &str = "https://www.openstreetmap.org/copyright";
const ESRI_TERMS: &str = "https://www.esri.com/en-us/legal/terms/full-master-agreement";
const ESRI: &str = "Esri, HERE, Garmin and the GIS user community";
const FLAGS: &str = "https://flagcdn.com";
/// The app's own licence, as the repository's `LICENSE` holds it.
const OWN: &str = include_str!("../../../../LICENSE");
/// How high the open fold's box is: room to read, and About's first lines still in sight above it.
const BOX: f32 = 420.0;

/// `text`'s paragraphs, trimmed, whatever its line ends: a checkout that left `LICENSE` with CRLF splits as one
/// with LF does, so the fold looks the same on every machine.
pub(crate) fn paragraphs(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split("\n\n")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The fold, and which of its licences are open.
pub(crate) struct Licences {
    services: Services,
    works: &'static Works,
    /// The app's licence, a row for each of its paragraphs.
    own: Vec<String>,
    shown: bool,
    /// The third-party rows whose licence is open.
    open: BTreeSet<Row>,
    list: ListState,
}

/// A third-party row with a licence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Row {
    Font,
    Library(usize),
}

impl Licences {
    pub fn new(services: Services) -> Self {
        let works = works();
        let own = paragraphs(OWN);
        Self {
            services,
            list: CardList::state(own.len() + 1 + works.libraries.len()),
            works,
            own,
            shown: false,
            open: BTreeSet::new(),
        }
    }

    /// Open the fold, or close it.
    pub fn fold(&mut self, cx: &mut Context<Self>) {
        self.shown = !self.shown;
        cx.notify();
    }

    /// Open a third-party licence under its row's title, or close it.
    pub fn toggle(&mut self, row: Row, cx: &mut Context<Self>) {
        if !self.open.remove(&row) {
            self.open.insert(row);
        }
        let at = match row {
            Row::Font => self.own.len(),
            Row::Library(library) => self.own.len() + 1 + library,
        };
        self.list.splice(at..at + 1, 1); // it is another height now
        cx.notify();
    }

    /// A licence that opens under its row's title.
    fn licence(&self, row: Row, (title, text): (String, String), cx: &Context<Self>) -> Expandable {
        let id = match row {
            Row::Font => "licence-font".to_owned(),
            Row::Library(at) => format!("licence-{}", slug(&self.works.libraries[at].to_string())),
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

    /// The data sources, each with its terms a click away.
    fn sources(&self) -> Div {
        column()
            .gap_2()
            .px_2()
            .child(self.link("licence-flags", t("settings.licences.flags"), FLAGS))
            .child(self.link(
                "licence-places",
                t("settings.licences.places"),
                OSM_COPYRIGHT,
            ))
            .child(self.link(
                "licence-maps",
                t_with("settings.licences.maps", &[("source", &ESRI)]),
                ESRI_TERMS,
            ))
    }

    /// The heading, and what isn't a library: the icons, the flags and the maps.
    fn others(&self, cx: &Context<Self>) -> AnyElement {
        let font = (t("settings.licences.icons"), self.works.font().to_owned());
        let libraries = t_with(
            "settings.licences.libraries",
            &[("count", &self.works.libraries.len())],
        );
        let small = |text: String| {
            div()
                .text_size(px(SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        let heading = small(t("settings.licences.third_party"))
            .pt_4()
            .located("licence-third-party");
        let whole = card(cx)
            .w_full()
            .child(self.licence(Row::Font, font, cx))
            .child(self.sources());
        column()
            .w_full()
            .gap_3()
            .pb_2()
            .child(heading)
            .child(whole)
            .child(small(libraries))
            .into_any_element()
    }

    fn row(&self, at: usize, cx: &Context<Self>) -> AnyElement {
        if let Some(paragraph) = self.own.get(at) {
            let text = div()
                .w_full()
                .px_2()
                .pb_2()
                .text_size(px(SMALL))
                .child(paragraph.clone());
            return text.into_any_element();
        }
        let Some(at) = (at - self.own.len()).checked_sub(1) else {
            return self.others(cx);
        };
        let library = &self.works.libraries[at];
        let title = format!("{library} · {}", library.licence_names());
        let text = self.works.licences_of(library);
        let row = self.licence(Row::Library(at), (title, text), cx);
        div().w_full().child(row).into_any_element()
    }
}

/// The fold's rows, drawn as the list asks for them.
fn rows(licences: &Entity<Licences>, list: &ListState) -> CardList {
    let licences = licences.clone();
    CardList::new("licences", list, move |at, _, cx: &mut App| {
        licences.update(cx, |licences, cx| licences.row(at, cx))
    })
}

impl Render for Licences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown.then(|| {
            let list = rows(&cx.entity(), &self.list);
            div().flex().flex_col().w_full().h(px(BOX)).child(list)
        });
        Expandable::new(
            "about-read-licence",
            t("settings.licences.read"),
            self.shown,
        )
        .on_toggle(cx.listener(|licences, _, _, cx| licences.fold(cx)))
        .children(shown)
    }
}

#[cfg(feature = "test-driver")]
impl Licences {
    pub fn told(&self) -> serde_json::Value {
        serde_json::json!({
            "shown": self.shown,
            "paragraphs": self.own.len(),
            "libraries": self.works.libraries.len(),
            "open": self.open.iter().map(|row| format!("{row:?}")).collect::<Vec<_>>(),
        })
    }
}
