/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:15.744614
+ Revised: 	2026/12/16 04:46:15.744614
*/

//! Ticket prices per Regional, read from ticket pages (Python's `SqlTicketPriceStore`).

use super::{exec, rows};
use crate::Work;
use crate::time::Utc;
use bounty_board_core::money::{Money, TicketPrice};
use bounty_board_core::store::StoreError;
use bounty_board_products::ports::TicketPriceStore;
use rusqlite::params;
use std::collections::BTreeMap;

impl TicketPriceStore for Work {
    fn all(&mut self) -> Result<BTreeMap<i64, TicketPrice>, StoreError> {
        let found = rows(
            self.reading(),
            "SELECT regional_id, amount_minor, currency, checked_at FROM ticket_price",
            [],
            |row| {
                let amount: Option<i64> = row.get(1)?;
                let currency: Option<String> = row.get(2)?;
                // A price is shown only with both its parts, the currency not empty.
                let money = amount
                    .zip(currency.filter(|c| !c.is_empty()))
                    .map(|(amount, currency)| Money::new(amount, currency));
                let price = TicketPrice {
                    money,
                    checked_at: row.get::<_, Utc>(3)?.0,
                };
                Ok((row.get::<_, i64>(0)?, price))
            },
        );
        let found = found?;
        Ok(found.into_iter().collect())
    }

    fn put(&mut self, regional_id: i64, price: &TicketPrice) -> Result<(), StoreError> {
        let amount = price.money.as_ref().map(|m| m.amount_minor);
        let currency = price.money.as_ref().map(|m| m.currency.as_str());
        exec(
            self.writing()?,
            "INSERT INTO ticket_price (regional_id, amount_minor, currency, checked_at) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (regional_id) DO UPDATE SET amount_minor = excluded.amount_minor, \
             currency = excluded.currency, checked_at = excluded.checked_at",
            params![regional_id, amount, currency, Utc(price.checked_at)],
        )
    }
}
