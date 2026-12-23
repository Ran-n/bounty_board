/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.726952
+ Revised: 	2026/12/20 01:12:06.968958
*/

//! A local fake of TCG+'s API on 127.0.0.1: each route answers as a test sets it (the latest setting of a route
//! wins), and every request is remembered. A request no route takes is answered 599, so a test sees it.

use super::{EVENT, MASTER};
use bounty_board_http::testing::{Gate, Reply, Seen, Server};
use serde_json::{Map, Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

type Answer = Arc<dyn Fn(&Seen) -> Reply + Send + Sync>;

/// Which paths a route takes.
#[derive(Clone)]
enum Path {
    Exact(String),
    /// Every `/api/user/<id>/register`.
    Withdraws,
}

impl Path {
    fn takes(&self, path: &str) -> bool {
        match self {
            Self::Exact(exact) => exact == path,
            Self::Withdraws => is_withdraw(path),
        }
    }
}

fn is_withdraw(path: &str) -> bool {
    path.strip_prefix("/api/user/")
        .and_then(|rest| rest.strip_suffix("/register"))
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

struct Route {
    method: &'static str,
    path: Path,
    answer: Answer,
}

type Routes = Arc<Mutex<Vec<Route>>>;

pub(super) struct FakeApi {
    server: Server,
    routes: Routes,
}

impl FakeApi {
    pub(super) fn new() -> Self {
        Self::served_by(Server::start)
    }

    /// A fake whose port refuses every connection until its gate opens (TCG+ down for a moment).
    pub(super) fn refusing() -> Self {
        Self::served_by(Server::closed)
    }

    fn served_by(serve: impl FnOnce(Box<dyn Fn(&Seen) -> Reply + Send + Sync>) -> Server) -> Self {
        let routes: Routes = Arc::default();
        let taken = Arc::clone(&routes);
        let server = serve(Box::new(move |seen| {
            let routes = taken.lock().unwrap_or_else(PoisonError::into_inner);
            let route = routes
                .iter()
                .rev()
                .find(|route| route.method == seen.method && route.path.takes(seen.path()));
            route.map_or_else(
                || Reply::new(599, r#"{"unmocked": true}"#),
                |route| (route.answer)(seen),
            )
        }));
        Self { server, routes }
    }

    /// What opens the fake's port (open from the start unless [`FakeApi::refusing`]).
    pub(super) fn gate(&self) -> Arc<Gate> {
        self.server.gate()
    }

    pub(super) fn url(&self, path: &str) -> String {
        self.server.url(path)
    }

    fn add(&self, method: &'static str, path: Path, answer: Answer) {
        self.routes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Route {
                method,
                path,
                answer,
            });
    }

    /// `method` on `path` (under `/api`) answers `reply`, every time.
    pub(super) fn on(&self, method: &'static str, path: &str, reply: Reply) {
        self.add(method, exact(path), Arc::new(move |_| reply.clone()));
    }

    /// `method` on `path` answers each of `replies` in turn, the last one from then on.
    pub(super) fn on_each(&self, method: &'static str, path: &str, replies: Vec<Reply>) {
        let calls = AtomicUsize::new(0);
        self.add(
            method,
            exact(path),
            Arc::new(move |_| {
                let call = calls.fetch_add(1, Ordering::SeqCst);
                replies[call.min(replies.len() - 1)].clone()
            }),
        );
    }

    /// `method` on `path` answers what `answer` makes of the request.
    pub(super) fn on_with(
        &self,
        method: &'static str,
        path: &str,
        answer: impl Fn(&Seen) -> Reply + Send + Sync + 'static,
    ) {
        self.add(method, exact(path), Arc::new(answer));
    }

    /// Every withdraw (`DELETE /api/user/<id>/register`) answers `reply`.
    pub(super) fn on_withdraws(&self, reply: Reply) {
        self.add("DELETE", Path::Withdraws, Arc::new(move |_| reply.clone()));
    }

    /// The requests of `method` on `path` (under `/api`).
    pub(super) fn calls(&self, method: &str, path: &str) -> Vec<Seen> {
        let path = format!("/api{path}");
        self.server
            .requests()
            .into_iter()
            .filter(|seen| seen.method == method && seen.path() == path)
            .collect()
    }

    /// Every withdraw sent, whatever its ID.
    pub(super) fn withdraws(&self) -> Vec<Seen> {
        self.server
            .requests()
            .into_iter()
            .filter(|seen| seen.method == "DELETE" && is_withdraw(seen.path()))
            .collect()
    }

    /// The master data, with the app version the site sends.
    pub(super) fn master(&self) {
        self.on("GET", "/masterdata", Reply::new(200, MASTER));
    }

    /// The entry list shows `entries`, all on one page.
    pub(super) fn entries(&self, entries: Value) {
        let total = entries.as_array().map_or(0, Vec::len);
        self.on(
            "GET",
            "/user/my/event",
            ok(json!({"events": entries, "total": total})),
        );
    }

    /// The event's page shows `event`, and its questionnaire page answers `questionnaire` (none asked by default).
    pub(super) fn event(&self, event: Value, questionnaire: Option<Reply>) {
        self.on(
            "GET",
            &format!("/user/event/{EVENT}"),
            ok(json!({"event": event})),
        );
        let questions = questionnaire.unwrap_or_else(|| ok(json!({"items": []})));
        self.on(
            "GET",
            &format!("/user/event/{EVENT}/before_application_questionnaire"),
            questions,
        );
    }
}

fn exact(path: &str) -> Path {
    Path::Exact(format!("/api{path}"))
}

/// A success answer with these fields.
pub(super) fn ok(body: Value) -> Reply {
    let mut success = Map::new();
    success.insert("code".to_owned(), json!(200));
    if let Value::Object(fields) = body {
        success.extend(fields);
    }
    json_reply(200, &json!({ "success": success }))
}

/// An error answer with these fields.
pub(super) fn refused(status: u16, error: Value) -> Reply {
    let mut fields = Map::new();
    fields.insert("code".to_owned(), json!(status));
    if let Value::Object(given) = error {
        fields.extend(given);
    }
    json_reply(status, &json!({ "error": fields }))
}

pub(super) fn json_reply(status: u16, body: &Value) -> Reply {
    Reply::new(status, body.to_string())
}

/// An answer that comes only after the account gave up waiting: a try that timed out.
pub(super) fn too_slow() -> Reply {
    Reply::new(200, "{}").after(Duration::from_secs(2))
}

/// An ordinary event's page, with `overrides`.
pub(super) fn event(overrides: Value) -> Value {
    let mut event = json!({
        "id": EVENT,
        "no_use_tcg_plus": false,
        "is_canceled": false,
        "team_count": 1,
        "is_mynumber_auth_entry": false,
        "event_application_face_recognition_setting": 0,
        "is_appliable_by_user": true,
        "apply_start_datetime": "2026-09-17T14:00:00+00:00",
    });
    if let (Value::Object(fields), Value::Object(changes)) = (&mut event, overrides) {
        fields.extend(changes);
    }
    event
}

/// A request's body read as JSON.
pub(super) fn body(seen: &Seen) -> Value {
    serde_json::from_slice(&seen.body).expect("a JSON body")
}
