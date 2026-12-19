/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:43.800171
+ Revised: 	2026/12/15 15:19:43.800171
*/

//! The product list and the ticket pages as a test sets them up, and the product the fakes build.

use crate::ports::{ProductSource, TicketPage, TicketPageError, TicketPages};
use crate::products::{Product, ProductDetails};
use bounty_board_core::failures::SourceError;
use jiff::civil::date;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A product as the fakes build it (Python's `product()`): change fields with struct update syntax.
pub fn product() -> Product {
    Product {
        link: "https://example.test/products/op18.html".to_owned(),
        title: "BOOSTER PACK -THE DOMINANCE OF GOD- [OP-18]".to_owned(),
        category: "boosters".to_owned(),
        release_date: Some(date(2026, 11, 20)),
        price: "USD $4.99 per pack".to_owned(),
        image: "https://example.test/img/op18.webp".to_owned(),
        tags: Vec::new(),
        listed_on: None,
    }
}

/// The product list; `result` is what a read gives. Reads are counted.
#[derive(Debug)]
pub struct FakeProductSource {
    pub result: Mutex<Result<Vec<Product>, SourceError>>,
    pub details: Mutex<BTreeMap<String, Result<ProductDetails, SourceError>>>,
    pub reads: Mutex<usize>,
    pub pages_read: Mutex<Vec<String>>,
}

impl Default for FakeProductSource {
    fn default() -> Self {
        Self {
            result: Mutex::new(Ok(Vec::new())),
            details: Mutex::default(),
            reads: Mutex::default(),
            pages_read: Mutex::default(),
        }
    }
}

impl FakeProductSource {
    pub fn returns(&self, result: Result<Vec<Product>, SourceError>) {
        *locked(&self.result) = result;
    }

    pub fn reads(&self) -> usize {
        *locked(&self.reads)
    }

    pub fn pages_read(&self) -> Vec<String> {
        locked(&self.pages_read).clone()
    }
}

impl ProductSource for FakeProductSource {
    fn fetch_products(&self) -> Result<Vec<Product>, SourceError> {
        *locked(&self.reads) += 1;
        locked(&self.result).clone()
    }

    fn fetch_details(&self, link: &str) -> Result<ProductDetails, SourceError> {
        locked(&self.pages_read).push(link.to_owned());
        locked(&self.details)
            .get(link)
            .cloned()
            .unwrap_or_else(|| Ok(ProductDetails::default()))
    }
}

/// Ticket page text per URL; a missing URL fails like an unreachable page.
#[derive(Debug, Default)]
pub struct FakeTicketPages {
    pub pages: Mutex<BTreeMap<String, String>>,
    pub currency: Mutex<String>,
    pub reads: Mutex<Vec<String>>,
}

impl FakeTicketPages {
    pub fn set(&self, url: &str, text: &str) {
        locked(&self.pages).insert(url.to_owned(), text.to_owned());
    }

    /// Drops every page: they all fail from now on, until set again.
    pub fn clear(&self) {
        locked(&self.pages).clear();
    }

    pub fn declare_currency(&self, currency: &str) {
        currency.clone_into(&mut locked(&self.currency));
    }

    pub fn reads(&self) -> Vec<String> {
        locked(&self.reads).clone()
    }
}

impl TicketPages for FakeTicketPages {
    fn read(&self, url: &str) -> Result<TicketPage, TicketPageError> {
        locked(&self.reads).push(url.to_owned());
        let text = locked(&self.pages)
            .get(url)
            .cloned()
            .ok_or_else(|| TicketPageError(format!("{url}: unreachable")))?;
        Ok(TicketPage {
            text,
            currency: locked(&self.currency).clone(),
        })
    }
}
