/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:15.944496
+ Revised: 	2026/12/15 20:24:15.944496
*/

//! Alerts about the products of the official site's product list.

use crate::alert::{Alert, AlertKind};
use crate::text::AlertText;
use bounty_board_core::events::FieldChange;
use bounty_board_products::products::{Product, category_label_in};

impl AlertText<'_> {
    pub fn new_product(&self, product: &Product) -> Alert {
        let heading = self.t("alert.label.new_product");
        self.product_alert(AlertKind::NewProduct, &heading, product)
    }

    pub fn product_changed(&self, product: &Product, changes: &[FieldChange]) -> Alert {
        let heading = self.t("alert.label.product_changed");
        let alert = self.product_alert(AlertKind::ProductChanged, &heading, product);
        let detail = alert.detail.clone() + "\n" + &self.changes_text(changes);
        Alert { detail, ..alert }
    }

    pub fn product_release_soon(
        &self,
        product_id: i64,
        product: &Product,
        days_left: i64,
    ) -> Alert {
        let when = self.when(days_left);
        let heading = self.tv("alert.label.soon", &[("when", &when)]);
        let alert = self.product_alert(AlertKind::ProductReleaseSoon, &heading, product);
        Alert {
            product_id: Some(product_id),
            ..alert
        }
    }

    pub fn product_released(&self, product_id: i64, product: &Product) -> Alert {
        let heading = self.t("alert.label.released");
        let alert = self.product_alert(AlertKind::ProductReleased, &heading, product);
        Alert {
            product_id: Some(product_id),
            ..alert
        }
    }

    fn product_alert(&self, kind: AlertKind, heading: &str, product: &Product) -> Alert {
        let release = product.release_date.map_or_else(
            || self.t("alert.release_unknown"),
            |day| self.date(day, "date"),
        );
        let mut lines = vec![
            format!("{heading}: {}", product.title),
            self.line("type", &category_label_in(self.tr, &product.category)),
            self.line("release", &release),
        ];
        if !product.price.is_empty() {
            lines.push(self.line("price", &product.price));
        }
        if !product.tags.is_empty() {
            lines.push(self.line("sold_at", &product.tags.join(", ")));
        }
        lines.push(format!("  {}", product.link));
        let headline = self.with_place(&format!("{heading}: {}", product.title), &release);
        Alert {
            image: product.image.clone(),
            ..Alert::new(kind, headline, lines.join("\n")).linked(&product.link)
        }
    }
}
