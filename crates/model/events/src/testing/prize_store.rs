/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:12.193378
+ Revised: 	2026/12/15 15:19:12.193378
*/

//! The prize store in memory: a page with no prizes left has no entry, as in the database.

use crate::ports::PrizeStore;
use crate::prizes::{PrizeGallery, PrizePicture, PrizeTable, PrizeTier};
use bounty_board_core::store::StoreError;
use std::collections::BTreeMap;

/// Prize tables and pictures per page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryPrizeStore {
    pub tables: BTreeMap<String, PrizeTable>,
    pub galleries: BTreeMap<String, PrizeGallery>,
}

impl PrizeStore for MemoryPrizeStore {
    fn all(&mut self) -> Result<BTreeMap<String, PrizeTable>, StoreError> {
        Ok(self.tables.clone())
    }

    fn replace(&mut self, page_url: &str, table: &[PrizeTier]) -> Result<(), StoreError> {
        put(&mut self.tables, page_url, table);
        Ok(())
    }

    fn pictures(&mut self) -> Result<BTreeMap<String, PrizeGallery>, StoreError> {
        Ok(self.galleries.clone())
    }

    fn replace_pictures(
        &mut self,
        page_url: &str,
        gallery: &[PrizePicture],
    ) -> Result<(), StoreError> {
        put(&mut self.galleries, page_url, gallery);
        Ok(())
    }
}

/// Stores `rows` as the page's, or drops the page when there are none.
fn put<T: Clone>(all: &mut BTreeMap<String, Vec<T>>, page_url: &str, rows: &[T]) {
    if rows.is_empty() {
        all.remove(page_url);
    } else {
        all.insert(page_url.to_owned(), rows.to_vec());
    }
}
