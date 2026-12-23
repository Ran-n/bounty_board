/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.608056
+ Revised: 	2026/12/23 04:18:08.477894
*/

//! What every repository reads from the taken-over database, in the golden's shape (`scripts/goldens/c1.py` at tag
//! `v1.0.0`).

mod listed;
mod small;

use crate::Database;
use crate::Work;
use bounty_board_alerts::log::Notifications;
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::store::{RunRecord, Runs, StoreError, UnitOfWorkFactory};
use bounty_board_entries::ports::{Arming, EntryRules};
use bounty_board_events::ports::{DatedChange, Events};
use jiff::{SignedDuration, Timestamp};
use serde_json::{Map, Value, json};

pub(super) fn ok<T>(result: Result<T, StoreError>) -> T {
    result.unwrap_or_else(|error| panic!("{error}"))
}

pub(super) fn micros(moment: Option<Timestamp>) -> Value {
    moment.map_or(Value::Null, |m| json!(m.as_microsecond()))
}

/// The fixture's moments: 2026-10-01 09:30:15.123456 UTC moved by days and seconds (`c1_fixture.at`).
fn at(days: i64, seconds: i64) -> Timestamp {
    let base: Timestamp = "2026-10-01T09:30:15.123456Z"
        .parse()
        .unwrap_or_else(|error| panic!("{error}"));
    base.checked_add(SignedDuration::from_secs(days * 86_400 + seconds))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Each section the Python app read equals what this app reads.
pub(super) fn assert_reads_as_python(db: &Database, python: &Value) {
    let mut work = db.begin().unwrap_or_else(|error| panic!("{error}"));
    let sections = [
        ("events", events(&mut work)),
        ("notifications", notifications(&mut work)),
        ("entries", entries(&mut work)),
        ("products", listed::products(&mut work)),
        ("store_events", listed::store_events(&mut work)),
        ("runs", runs(&mut work)),
    ];
    let small = small::places_and_prizes(&mut work)
        .into_iter()
        .chain(small::people_and_counts(&mut work));
    for (name, read) in sections.into_iter().chain(small) {
        assert_eq!(read, python[name], "section {name}");
    }
}

fn page(p: &EventPage) -> Value {
    json!({"url": p.url, "title": p.title, "kind": p.kind, "period": p.period})
}

fn regional(r: &Regional) -> Value {
    json!({
        "page_url": r.page_url, "region": r.region, "organizer": r.organizer, "date_text": r.date_text,
        "venue": r.venue, "link": r.link, "registration_note": r.registration_note,
    })
}

pub(super) fn changes(history: Vec<DatedChange>) -> Value {
    history
        .into_iter()
        .map(|(at, c)| json!([at.as_microsecond(), c.field, c.old, c.new]))
        .collect()
}

fn events(work: &mut Work) -> Value {
    let stored = ok(work.events().stored_pages());
    let regionals = ok(work.events().regionals());
    let mut page_changes = Map::new();
    let mut stored_regionals = Map::new();
    for url in stored.keys() {
        page_changes.insert(url.clone(), changes(ok(work.events().page_changes(url))));
        let found = ok(work.events().stored_regionals(url));
        let found = found
            .iter()
            .map(|s| json!({"id": s.id, "regional": regional(&s.regional), "removed": s.removed}));
        stored_regionals.insert(url.clone(), found.collect());
    }
    let mut history = Map::new();
    let mut last_change = Map::new();
    for t in &regionals {
        history.insert(t.id.to_string(), changes(ok(work.events().changes(t.id))));
        for field in ["date_text", "venue"] {
            last_change.insert(
                format!("{}/{field}", t.id),
                micros(ok(work.events().last_change(t.id, field))),
            );
        }
    }
    json!({
        "is_empty": ok(work.events().is_empty()),
        "stored_pages": stored.iter().map(|(url, s)| (url.clone(), json!({"page": page(&s.page), "removed": s.removed}))).collect::<Map<_, _>>(),
        "pages": ok(work.events().pages()).iter().map(|t| json!({
            "page": page(&t.page), "first_seen": t.first_seen.as_microsecond(),
            "removed_at": micros(t.removed_at), "last_changed_at": micros(t.last_changed_at),
        })).collect::<Vec<_>>(),
        "page_changes": page_changes,
        "stored_regionals": stored_regionals,
        "regionals": regionals.iter().map(|t| json!({
            "id": t.id, "regional": regional(&t.regional), "first_seen": t.first_seen.as_microsecond(),
            "removed_at": micros(t.removed_at), "last_changed_at": micros(t.last_changed_at),
        })).collect::<Vec<_>>(),
        "changes": history,
        "last_change": last_change,
    })
}

fn notifications(work: &mut Work) -> Value {
    let log = work.notifications();
    let sent = sent(log);
    let recent = ok(log.recent(200)).into_iter().map(|n| json!({
        "id": n.id, "created_at": n.created_at.as_microsecond(), "kind": n.kind, "title": n.title,
        "body": n.body, "link": n.link, "read": n.read,
        "deliveries": n.deliveries.iter().map(|d| json!([d.channel, d.ok, d.error])).collect::<Vec<_>>(),
    }));
    json!({
        "recent": recent.collect::<Vec<_>>(),
        "recent_2": ok(log.recent(2)).iter().map(|n| n.id).collect::<Vec<_>>(),
        "unread_count": ok(log.unread_count()),
        "sent": sent,
    })
}

/// Whether each kind of alert went out about the fixture's tournaments, store event, page and product.
fn sent(log: &mut dyn bounty_board_alerts::log::NotificationLog) -> Map<String, Value> {
    let mut sent = Map::new();
    let sinces = [
        ("ever", None),
        ("t0", Some(at(0, 0))),
        ("t1", Some(at(1, 0))),
    ];
    for (kind, owner) in [("reminder", 1), ("reminder", 2), ("summary", 1)] {
        for (name, since) in sinces {
            sent.insert(
                format!("regional/{kind}/{owner}/{name}"),
                json!(ok(log.sent_since(kind, owner, since))),
            );
        }
    }
    let page_b = "https://example.test/events/treasure-cup.html";
    for (name, since) in [
        ("ever", None),
        ("t1", Some(at(1, 30))),
        ("later", Some(at(1, 31))),
    ] {
        sent.insert(
            format!("store_event/{name}"),
            json!(ok(log.sent_for_store_event("store_reminder", 101, since))),
        );
        sent.insert(
            format!("page/{name}"),
            json!(ok(log.sent_for_page("site_warning", page_b, since))),
        );
        sent.insert(
            format!("product/{name}"),
            json!(ok(log.sent_for_product("product_released", 1, since))),
        );
    }
    sent
}

fn entries(work: &mut Work) -> Value {
    let armed = ok(work.auto_entries().armed());
    let rules = ok(work.auto_entry_rules().all()).into_iter().map(|r| {
        json!({
            "player_id": r.player_id, "scope": r.scope.as_str(), "store_id": r.store_id,
            "weekdays": r.weekdays, "kinds": r.kinds, "id": r.id, "position": r.position,
        })
    });
    json!({
        "armed": armed.iter().map(|a| json!([a.player_id, a.event_id, a.armed_at.as_microsecond()])).collect::<Vec<_>>(),
        "rules": rules.collect::<Vec<_>>(),
        "skipped": ok(work.auto_entry_rules().skipped()).into_iter().map(|(p, e)| json!([p, e])).collect::<Vec<_>>(),
    })
}

fn run(record: Option<RunRecord>) -> Value {
    record.map_or(Value::Null, |r| json!({
        "id": r.id, "started_at": r.started_at.as_microsecond(), "finished_at": micros(r.finished_at),
        "outcome": r.outcome.map(|o| json!({
            "ok": o.ok, "pages_found": o.pages_found, "regionals_found": o.regionals_found, "alerts": o.alerts,
            "error": o.error, "store_events_found": o.store_events_found,
        })),
    }))
}

fn runs(work: &mut Work) -> Value {
    json!({"last": run(ok(work.runs().last())), "last_successful": run(ok(work.runs().last_successful()))})
}
