/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 19:35:30.137374
+ Revised: 	2026/12/15 19:35:30.137374
*/

//! A box index for label placement.

use std::collections::HashMap;

use crate::projection::PixelBox;

/// Boxes bucketed by the square cells they touch, so an overlap test looks only at its neighbours instead of at
/// every box placed (the answers are the same as testing them all).
pub(crate) struct BoxGrid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<PixelBox>>,
}

impl BoxGrid {
    pub(crate) fn new(cell: f64) -> Self {
        Self {
            cell,
            cells: HashMap::new(),
        }
    }

    pub(crate) fn span(&self, b: &PixelBox) -> impl Iterator<Item = (i64, i64)> + use<> {
        let index = |at: f64| (at / self.cell).floor() as i64;
        let (columns, rows) = (
            index(b.left)..=index(b.right),
            index(b.top)..=index(b.bottom),
        );
        columns.flat_map(move |column| rows.clone().map(move |row| (column, row)))
    }

    pub(crate) fn add(&mut self, b: PixelBox) {
        for key in self.span(&b) {
            self.cells.entry(key).or_default().push(b);
        }
    }

    pub(crate) fn overlaps(&self, b: &PixelBox) -> bool {
        self.span(b)
            .filter_map(|key| self.cells.get(&key))
            .flatten()
            .any(|other| b.overlaps(other))
    }
}
