/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.502494
+ Revised: 	2026/12/16 04:46:16.502494
*/

//! The product list and the store events, as the golden lists them.

use super::{changes, micros, ok};
use crate::Work;
use crate::zones::zone_name;
use bounty_board_products::ports::Products;
use bounty_board_products::products::Product;
use bounty_board_stores::ports::StoreEvents;
use bounty_board_stores::store_events::StoreEvent;
use serde_json::{Map, Value, json};

fn product(p: &Product) -> Value {
    json!({
        "link": p.link, "title": p.title, "category": p.category,
        "release_date": p.release_date.map(|day| day.to_string()), "price": p.price, "image": p.image, "tags": p.tags,
    })
}

pub(super) fn products(work: &mut Work) -> Value {
    let stored = ok(work.products().stored());
    let mut history = Map::new();
    let mut last_change = Map::new();
    for s in &stored {
        history.insert(s.id.to_string(), changes(ok(work.products().changes(s.id))));
        for field in ["release_date", "price"] {
            last_change.insert(
                format!("{}/{field}", s.id),
                micros(ok(work.products().last_change(s.id, field))),
            );
        }
    }
    let tracked = ok(work.products().tracked()).into_iter().map(|t| {
        json!({
            "id": t.id, "product": product(&t.product), "first_seen": t.first_seen.as_microsecond(),
            "last_changed_at": micros(t.last_changed_at), "announced": t.announced,
        })
    });
    json!({
        "stored": stored.iter().map(|s| json!({"id": s.id, "product": product(&s.product)})).collect::<Vec<_>>(),
        "tracked": tracked.collect::<Vec<_>>(),
        "last_read": micros(ok(work.products().last_read())),
        "changes": history,
        "last_change": last_change,
    })
}

fn store_event(e: &StoreEvent) -> Value {
    json!({
        "id": e.id, "store_id": e.store_id, "store_name": e.store_name, "series": e.series,
        "starts_at": {
            "utc": e.starts_at.timestamp().as_microsecond(), "zone": zone_name(&e.starts_at),
            "offset_seconds": e.starts_at.offset().seconds(),
        },
        "address": e.address,
        "coordinates": e.coordinates.map(|c| json!([c.latitude, c.longitude])),
        "entry_fee": e.entry_fee.as_ref().map(|f| json!([f.amount_minor, f.currency])),
        "capacity": e.capacity, "lottery": e.lottery, "registration_opens_at": micros(e.registration_opens_at),
        "cancelled": e.cancelled, "store_link": e.store_link, "listed_at": micros(e.listed_at),
    })
}

pub(super) fn store_events(work: &mut Work) -> Value {
    let stored = ok(work.store_events().stored());
    let mut history = Map::new();
    let mut last_change = Map::new();
    for id in stored.keys() {
        history.insert(
            id.to_string(),
            changes(ok(work.store_events().changes(*id))),
        );
        for field in ["entry_fee", "starts_at"] {
            last_change.insert(
                format!("{id}/{field}"),
                micros(ok(work.store_events().last_change(*id, field))),
            );
        }
    }
    let tracked = ok(work.store_events().tracked()).into_iter().map(|t| {
        json!({
            "event": store_event(&t.event), "first_seen": t.first_seen.as_microsecond(),
            "removed_at": micros(t.removed_at), "last_changed_at": micros(t.last_changed_at),
        })
    });
    json!({
        "stored": stored.iter().map(|(id, s)| (id.to_string(), json!({"event": store_event(&s.event), "removed": s.removed}))).collect::<Map<_, _>>(),
        "tracked": tracked.collect::<Vec<_>>(),
        "last_sync": micros(ok(work.store_events().last_sync())),
        "changes": history,
        "last_change": last_change,
        "store_names": ok(work.store_events().store_names()).into_iter().map(|(id, name)| (id.to_string(), json!(name))).collect::<Map<_, _>>(),
    })
}
