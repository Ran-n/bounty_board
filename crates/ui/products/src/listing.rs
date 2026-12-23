/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 14:59:55.359071
+ Revised: 	2026/12/20 16:31:48.285667
*/

//! The list: filtered, ordered and laid out as rows of tiles.

use crate::ProductsTab;
use bounty_board_check::{CardRow, ProductGroup, ProductList, ProductView, card_rows, columns_for};
use bounty_board_core::clock::local_date;
use bounty_board_i18n::{shared, t};
use bounty_board_ui_shared::{
    controls::CardList,
    fields::{InputEvent, TextInput},
    settings::Saved,
};
use gpui::{Context, Entity, ListOffset, ListState};
use std::rc::Rc;

/// How many tiles stand side by side from a width of the window on; one below them.
const COLUMNS: [(f32, usize); 3] = [(576.0, 2), (992.0, 3), (1200.0, 4)];

pub(crate) type Row = CardRow<ProductGroup, ProductView>;

/// Where the list is scrolled to once it holds other tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scroll {
    /// The user asked for another list: from its top.
    Top,
    /// The same list, read again.
    Stay,
}

/// The tiles, laid out.
pub(crate) struct Grid {
    pub(crate) rows: Rc<[Row]>,
    pub(crate) columns: usize,
    pub(crate) scroll: ListState,
}

impl Grid {
    /// No tile yet, in a window `width` wide.
    pub(crate) fn for_width(width: f32) -> Self {
        Self {
            rows: Rc::default(),
            columns: columns_for(width, &COLUMNS),
            scroll: CardList::state(0),
        }
    }
}

impl ProductsTab {
    pub(crate) fn hear_search(
        &mut self,
        search: Entity<TextInput>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Changed => {
                search.read(cx).text().clone_into(&mut self.list.query);
                self.arrange(Scroll::Top);
                cx.notify();
            }
            // What was typed stays typed, and filters, even when it can't be saved.
            InputEvent::Submitted | InputEvent::Left => {
                let _told = self.save(cx);
            }
        }
    }

    /// The window is `width` wide now.
    pub(crate) fn fit(&mut self, width: f32, cx: &mut Context<Self>) {
        let columns = columns_for(width, &COLUMNS);
        if columns != self.grid.columns {
            self.grid.columns = columns;
            self.arrange(Scroll::Stay);
            cx.notify();
        }
    }

    /// Filter or order the list another way; a change that can't be saved is taken back.
    pub(crate) fn change(&mut self, change: impl FnOnce(&mut ProductList), cx: &mut Context<Self>) {
        let before = self.list.clone();
        change(&mut self.list);
        match self.save(cx) {
            Saved::Yes => self.arrange(Scroll::Top),
            Saved::No => self.list = before,
        }
        cx.notify();
    }

    /// Lay out what the filters let through.
    pub(crate) fn arrange(&mut self, scroll: Scroll) {
        let today = local_date(self.services.clock.now());
        let groups = self.list.groups(&self.products, today, shared());
        let rows = card_rows(groups, self.grid.columns);
        let grid = &mut self.grid;
        if *grid.rows != *rows {
            grid.rows = rows.into();
            let top = grid.scroll.logical_scroll_top();
            grid.scroll.reset(grid.rows.len());
            grid.scroll.scroll_to(top);
        }
        if scroll == Scroll::Top {
            grid.scroll.scroll_to(ListOffset::default());
        }
    }

    /// How many products the filters let through.
    pub(crate) fn shown(&self) -> usize {
        let tiles = |row: &Row| match row {
            CardRow::Title(..) => 0,
            CardRow::Cards(products) => products.len(),
        };
        self.grid.rows.iter().map(tiles).sum()
    }

    /// What stands in for the list when no tile is shown.
    pub(crate) fn nothing_shown(&self) -> String {
        if self.products.is_empty() {
            t("products.empty")
        } else {
            t("products.no_match")
        }
    }
}
