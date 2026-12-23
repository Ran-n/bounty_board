/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:25.334406
+ Revised: 	2026/12/21 00:28:46.455219
*/

//! What the tab says of itself to the UI tests.

use crate::{ProductsTab, draw::group_title, open_product::Zoom};
use bounty_board_alerts::text::AlertText;
use bounty_board_check::{
    CardRow, ProductView,
    product_card::{picked_at, picture_counter, product_badges, release_text},
};
use bounty_board_core::{clock::local_date, words::words};
use bounty_board_i18n::shared;
use bounty_board_products::products::category_label;
use bounty_board_ui_shared::driver::Inspect;
use gpui::{App, Window};
use serde_json::{Map, Value, json};

impl ProductsTab {
    /// The titles in their order, each followed by its tiles'.
    fn told_groups(&self) -> Vec<(String, Vec<&str>)> {
        let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
        for row in self.grid.rows.iter() {
            match row {
                CardRow::Title(group, count) => {
                    groups.push((group_title(group.key(), *count), Vec::new()));
                }
                CardRow::Cards(products) => {
                    if let Some((_, titles)) = groups.last_mut() {
                        titles.extend(products.iter().map(|view| view.product.title.as_str()));
                    }
                }
            }
        }
        groups
    }

    /// A product's number, what its badges say, its release and its price.
    fn told_product(&self, view: &ProductView) -> Value {
        let now = self.services.clock.now();
        let today = local_date(now);
        let badges = product_badges(view, now, today);
        let badges: Vec<String> = badges.iter().map(|badge| badge.words(&words()).0).collect();
        let release = release_text(view.product.release_date, today, shared());
        json!({"id": view.id, "badges": badges, "release": release, "price": view.product.price})
    }

    fn told_page(&self, view: &ProductView) -> Value {
        let (link, pictures) = (&view.product.link, self.pictures());
        let details = self.pages.details(link);
        let details = details
            .map(|page| json!({"lead": page.lead, "facts": page.facts, "notes": page.notes}));
        let history = self.history.as_ref().filter(|(id, _)| *id == view.id);
        let history = history.map(|(_, changes)| {
            let text = AlertText::shared();
            let lines = changes.iter().map(|(_, change)| text.change_line(change));
            lines.collect::<Vec<_>>()
        });
        let at = picked_at(&pictures, self.open.picked());
        json!({
            "title": view.product.title,
            "product": self.told_product(view),
            "details": details,
            "problem": self.pages.problem(link),
            "at": at,
            "counter": picture_counter(at, pictures.len(), shared()),
            "pictures": pictures,
            "enlarged": self.open.zoom() == Zoom::Enlarged,
            "history": history,
        })
    }
}

impl Inspect for ProductsTab {
    fn inspect(&self, window: &Window, cx: &App) -> Value {
        let products = self.products.iter();
        let products = products.map(|view| (view.product.title.clone(), self.told_product(view)));
        let categories = self.list.categories.options().iter();
        let categories: Vec<String> = categories.map(|key| category_label(key)).collect();
        json!({
            "loaded": self.loader.loaded(),
            "groups": self.told_groups(),
            "products": products.collect::<Map<String, Value>>(),
            "nothing": self.grid.rows.is_empty().then(|| self.nothing_shown()),
            "count": self.count(),
            "status": self.status().0,
            "under_way": self.under_way,
            "query": self.search.read(cx).text(),
            "searching": self.search.read(cx).is_focused(window),
            "categories": categories,
            "picked": self.list.categories.saved(),
            "order": self.list.order.current(),
            "upcoming": self.list.upcoming_only,
            "columns": self.grid.columns,
            "page": self.opened().map(|view| self.told_page(view)),
        })
    }
}
