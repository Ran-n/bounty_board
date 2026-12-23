/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.555466
+ Revised: 	2026/12/16 04:46:16.555466
*/

//! The smaller repositories, as the golden lists them: venues, prizes, prices, players, attendance and counts.

use super::ok;
use crate::Work;
use bounty_board_core::store::Stats;
use bounty_board_events::ports::Prizes;
use bounty_board_players::ports::{Attendance, Players};
use bounty_board_products::ports::Prices;
use bounty_board_stores::ports::Venues;
use serde_json::{Map, Value, json};

/// The venues, the prizes and pictures, the ticket prices.
pub(super) fn places_and_prizes(work: &mut Work) -> Vec<(&'static str, Value)> {
    let known = ok(work.venues().known())
        .into_iter()
        .map(|(q, c)| (q, json!(c.map(|c| [c.latitude, c.longitude]))));
    let prizes = ok(work.prizes().all()).into_iter().map(|(url, table)| {
        let tiers = table.into_iter().map(|t| json!([t.label, t.items]));
        (url, tiers.collect::<Value>())
    });
    let pictures = ok(work.prizes().pictures())
        .into_iter()
        .map(|(url, gallery)| {
            let shown = gallery.into_iter().map(|p| json!([p.caption, p.urls]));
            (url, shown.collect::<Value>())
        });
    let prices = ok(work.prices().all()).into_iter().map(|(id, p)| {
        let money = p.money.map(|m| json!([m.amount_minor, m.currency]));
        (
            id.to_string(),
            json!({"money": money, "checked_at": p.checked_at.as_microsecond()}),
        )
    });
    let countries = ok(work.venues().countries());
    vec![
        (
            "venues",
            json!({"known": known.collect::<Map<_, _>>(), "countries": countries}),
        ),
        (
            "prizes",
            json!({"all": prizes.collect::<Map<_, _>>(), "pictures": pictures.collect::<Map<_, _>>()}),
        ),
        ("prices", Value::Object(prices.collect())),
    ]
}

/// The players, who is going where, and the counts.
pub(super) fn people_and_counts(work: &mut Work) -> Vec<(&'static str, Value)> {
    let players = ok(work.players().all()).into_iter().map(|p| {
        json!({
            "id": p.id, "first_name": p.first_name, "last_name": p.last_name, "bandai_id": p.bandai_id,
            "username": p.username, "email": p.email, "phone_country": p.phone_country, "phone": p.phone,
            "country": p.country, "birth_date": p.birth_date, "email_alerts": p.email_alerts,
            "alert_email": p.alert_email, "telegram_chat_id": p.telegram_chat_id,
            "telegram_alerts": p.telegram_alerts,
        })
    });
    let attendance = ok(work.attendance().all())
        .into_iter()
        .map(|(id, going)| (id.to_string(), json!(going)));
    let counts = ok(work.stats().counts());
    let stats = json!({
        "tournaments": counts.tournaments, "store_events": counts.store_events, "products": counts.products,
        "players": counts.players, "unread_alerts": counts.unread_alerts,
    });
    vec![
        ("players", players.collect()),
        ("attendance", Value::Object(attendance.collect())),
        ("stats", stats),
    ]
}
