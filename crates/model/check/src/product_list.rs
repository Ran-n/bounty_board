/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:46:01.508559
+ Revised: 	2026/12/20 14:46:01.508559
*/

//! What the Products tab shows as a list: the products its filters let through in the order picked, how many they are,
//! and the line that says when the list was read (the Python app's `ui/views/products.py`, without the drawing).

use crate::board::known_first;
use crate::header::Tone;
use crate::list_controls::ListOrder;
use crate::products::ProductView;
use bounty_board_core::option_filter::OptionFilter;
use bounty_board_core::text::{casefold, strip};
use bounty_board_core::words::{Words, shorten};
use bounty_board_i18n::Translator;
use bounty_board_products::products::{PRODUCT_CATEGORIES, category_label_in};
use bounty_board_settings::view_state::{PRODUCT_ORDERS, ProductFilters};
use jiff::Timestamp;
use jiff::civil::Date;
use std::cmp::Reverse;

/// Characters of a failed read's reason the status line shows.
pub const STATUS_LENGTH: usize = 160;

/// The titled groups of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductGroup {
    ComingSoon,
    OutNow,
    RecentlyAnnounced,
}

impl ProductGroup {
    /// The catalog key of its title.
    pub fn key(self) -> &'static str {
        match self {
            Self::ComingSoon => "products.coming_soon",
            Self::OutNow => "products.out_now",
            Self::RecentlyAnnounced => "products.recently_announced",
        }
    }
}

/// What the tab filters and orders by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductList {
    pub query: String,
    pub upcoming_only: bool,
    pub order: ListOrder,
    pub categories: OptionFilter,
}

impl ProductList {
    /// As it was left.
    pub fn new(saved: &ProductFilters) -> Self {
        Self {
            query: saved.query.clone(),
            upcoming_only: saved.upcoming_only,
            order: ListOrder::new(PRODUCT_ORDERS, &saved.order),
            categories: OptionFilter::new(saved.categories.as_deref()),
        }
    }

    /// Puts what to remember of it in `saved`; the product open isn't its own.
    pub fn save_into(&self, saved: &mut ProductFilters) {
        self.query.clone_into(&mut saved.query);
        saved.upcoming_only = self.upcoming_only;
        self.order.current().clone_into(&mut saved.order);
        saved.categories = self.categories.saved();
    }

    /// Offer the categories `products` have: the known ones in the site's order, then any other by name.
    pub fn offer_categories_of(&mut self, products: &[ProductView]) {
        let seen = products.iter().map(|v| v.product.category.as_str());
        self.categories
            .set_options(known_first(seen, &PRODUCT_CATEGORIES));
    }

    /// The products shown, as titled groups in the order picked. A category is searched as `translator` names it.
    pub fn groups(
        &self,
        products: &[ProductView],
        today: Date,
        translator: &Translator,
    ) -> Vec<(ProductGroup, Vec<ProductView>)> {
        let needle = casefold(strip(&self.query));
        let searched = |v: &ProductView| casefold(&searchable(v, translator)).contains(&needle);
        let shown = products.iter().filter(|v| {
            self.categories.shows(&v.product.category)
                && (!self.upcoming_only || v.product.is_upcoming(today))
                && (needle.is_empty() || searched(v))
        });
        let mut groups = if self.order.current() == PRODUCT_ORDERS[1] {
            vec![(ProductGroup::RecentlyAnnounced, announced(shown.cloned()))]
        } else {
            by_release(shown.cloned(), today)
        };
        groups.retain(|(_, products)| !products.is_empty());
        groups
    }
}

/// News, the newest first. Only news ranks by when it was first seen: an old product a later read found was merely
/// missed before.
fn announced(shown: impl Iterator<Item = ProductView>) -> Vec<ProductView> {
    let mut shown: Vec<_> = shown.collect();
    shown.sort_by_key(|v| {
        let seen = v.announced.then_some(v.first_seen);
        (!v.announced, Reverse(seen), v.id)
    });
    shown
}

/// Not out yet, the soonest first and those without a date last; then out now, the newest first.
fn by_release(
    shown: impl Iterator<Item = ProductView>,
    today: Date,
) -> Vec<(ProductGroup, Vec<ProductView>)> {
    let (mut coming, mut out): (Vec<_>, Vec<_>) = shown.partition(|v| v.product.is_upcoming(today));
    coming.sort_by_key(|v| (v.product.release_date.unwrap_or(Date::MAX), v.id));
    out.sort_by_key(|v| Reverse((v.product.release_date, v.id)));
    vec![
        (ProductGroup::ComingSoon, coming),
        (ProductGroup::OutNow, out),
    ]
}

fn searchable(v: &ProductView, translator: &Translator) -> String {
    let p = &v.product;
    let category = category_label_in(translator, &p.category);
    let words = [p.title.as_str(), &category, &p.price].into_iter();
    let words: Vec<&str> = words.chain(p.tags.iter().map(String::as_str)).collect();
    words.join(" ")
}

/// How many products there are, and how many of them are shown when not all.
pub fn product_count(shown: usize, total: usize, translator: &Translator) -> String {
    let all = translator.tn(
        "count.products",
        i64::try_from(total).unwrap_or(i64::MAX),
        &[],
    );
    if shown == total {
        return all;
    }
    translator.t("count.of", &[("shown", &shown), ("total", &all)])
}

/// How reading the product list went, as the tab last heard.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProductReading {
    /// It is being read now, on its own or in a full check.
    pub under_way: bool,
    /// Why the latest read failed; empty once one succeeded.
    pub problem: String,
    /// When it was last read; `Some(None)`: never. `None` while the tab has not read its data yet.
    pub last_read: Option<Option<Timestamp>>,
}

impl ProductReading {
    /// The line under the filters.
    pub fn status(&self, now: Timestamp, words: &Words<'_>) -> (String, Tone) {
        let tr = words.translator();
        if self.under_way {
            return (tr.t("products.checking", &[]), Tone::Quiet);
        }
        if !self.problem.is_empty() {
            let error = shorten(&self.problem, STATUS_LENGTH);
            let text = tr.t("products.read_failed", &[("error", &error)]);
            return (text, Tone::Wrong);
        }
        let text = match self.last_read {
            None => String::new(),
            Some(None) => tr.t("products.never_read", &[]),
            Some(Some(read)) => {
                let ago = words.relative_time(read, now);
                tr.t("products.last_read", &[("ago", &ago)])
            }
        };
        (text, Tone::Quiet)
    }
}
