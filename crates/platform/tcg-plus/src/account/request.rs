/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.480208
+ Revised: 	2026/12/20 01:12:02.248530
*/

//! One call to TCG+'s API and what its answer means: the `success` object, a refusal, or why there is none.

use super::refusal::TcgPlusRefusal;
use super::{AUTH_HEADER, BLOCKED_STATUSES, TARGET, TcgPlusAccounts, VERSION_HEADER};
use bounty_board_core::failures::SourceError;
use bounty_board_core::python::json::read_json_bytes;
use bounty_board_http::{Method, Request, Response, Timeouts, USER_AGENT};
use serde_json::{Map, Value};
use std::sync::Arc;

/// Why a call gave no `success` object.
#[derive(Debug)]
pub(crate) enum Failure {
    /// TCG+ answered with an error body.
    Refused(TcgPlusRefusal),
    /// No answer, a session TCG+ no longer accepts, or an answer that isn't what TCG+ sends.
    Source(SourceError),
}

impl Failure {
    pub(crate) fn layout(message: impl Into<String>) -> Self {
        Self::Source(SourceError::Layout(message.into()))
    }
}

impl From<Failure> for SourceError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Refused(refusal) => Self::Refused(Arc::new(refusal)),
            Failure::Source(error) => error,
        }
    }
}

impl From<SourceError> for Failure {
    fn from(error: SourceError) -> Self {
        Self::Source(error)
    }
}

/// A call: its method, path (under the API's address), query, token and JSON body.
pub(crate) struct Call<'a> {
    method: Method,
    /// The method as the log names it (`GET`).
    verb: &'static str,
    path: &'a str,
    query: String,
    token: Option<&'a str>,
    body: Option<String>,
}

impl<'a> Call<'a> {
    pub(crate) fn get(path: &'a str) -> Self {
        Self {
            method: Method::Get,
            verb: "GET",
            path,
            query: String::new(),
            token: None,
            body: None,
        }
    }

    pub(crate) fn post(path: &'a str, token: &'a str, body: String) -> Self {
        Self {
            method: Method::Post,
            verb: "POST",
            ..Self::get(path).token(token).body(body)
        }
    }

    pub(crate) fn delete(path: &'a str, token: &'a str, body: String) -> Self {
        Self {
            method: Method::Delete,
            verb: "DELETE",
            ..Self::get(path).token(token).body(body)
        }
    }

    /// The same call with `body` (JSON text).
    fn body(mut self, body: String) -> Self {
        self.body = Some(body);
        self
    }

    pub(crate) fn token(mut self, token: &'a str) -> Self {
        self.token = Some(token);
        self
    }

    /// The same call with `query` (`a=1&b=2`) after its path.
    pub(crate) fn query(mut self, query: String) -> Self {
        self.query = query;
        self
    }
}

/// A JSON object written with its keys in the order given (as the site sends them), from each value's JSON text.
pub(crate) fn object(fields: &[(&str, String)]) -> String {
    let parts: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{}:{value}", Value::String((*name).to_owned())))
        .collect();
    format!("{{{}}}", parts.join(","))
}

impl TcgPlusAccounts {
    /// The `success` object of a TCG+ answer: [`Failure::Refused`] for an error answer, else a
    /// [`SourceError`]: `SignedOut` (401), `Unreachable` (network, or a 403 / 429 / 5xx page that isn't JSON: a
    /// firewall or maintenance page, not a change of the API) or `Layout` (not the expected JSON).
    pub(crate) fn request(&self, call: &Call<'_>) -> Result<Map<String, Value>, Failure> {
        let response = self.http.send(&self.prepared(call)).map_err(|error| {
            let reason = error.reason().to_string();
            tracing::warn!(target: TARGET, "TCG+ {} {} failed: {reason}", call.verb, call.path);
            SourceError::Unreachable(format!("TCG+: {reason}"))
        })?;
        self.clock.keep(response.header("date"));
        if response.status() == 401 {
            return Err(
                SourceError::SignedOut("TCG+ no longer accepts the session".to_owned()).into(),
            );
        }
        let body = body_of(call, &response)?;
        success_of(call, response.status(), body)
    }

    fn prepared(&self, call: &Call<'_>) -> Request {
        let url = if call.query.is_empty() {
            format!("{}{}", self.base, call.path)
        } else {
            format!("{}{}?{}", self.base, call.path, call.query)
        };
        let mut request = Request::new(call.method, url)
            .header("user-agent", USER_AGENT)
            .header(VERSION_HEADER.0, VERSION_HEADER.1)
            .timeouts(Timeouts::all(self.timeout));
        if let Some(token) = call.token {
            request = request.header(AUTH_HEADER, token);
        }
        if let Some(body) = &call.body {
            request = request.body("application/json", body.clone().into_bytes());
        }
        request
    }
}

/// The answer's JSON (`{}` when it has no body).
fn body_of(call: &Call<'_>, response: &Response) -> Result<Value, Failure> {
    if response.bytes().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    read_json_bytes(response.bytes()).map_err(|_| {
        let status = response.status();
        let message = format!("TCG+ {}: HTTP {status}, not JSON", call.path);
        if BLOCKED_STATUSES.contains(&status) || status >= 500 {
            tracing::warn!(
                target: TARGET,
                "TCG+ {} {}: HTTP {status}, not JSON (a firewall or maintenance page)",
                call.verb,
                call.path
            );
            Failure::Source(SourceError::Unreachable(message))
        } else {
            Failure::layout(message)
        }
    })
}

fn success_of(call: &Call<'_>, status: u16, body: Value) -> Result<Map<String, Value>, Failure> {
    if status == 204 {
        return Ok(Map::new());
    }
    let unexpected = || Failure::layout(format!("TCG+ {}: unexpected answer", call.path));
    let succeeded = (200..300).contains(&status);
    let mut body = match body {
        Value::Object(body) => body,
        _ if succeeded => return Err(unexpected()),
        _ => Map::new(),
    };
    if !succeeded || !body.contains_key("success") {
        tracing::info!(target: TARGET, "TCG+ {} {} refused: HTTP {status}", call.verb, call.path);
        let error = match body.remove("error") {
            Some(Value::Object(error)) => error,
            _ => Map::new(),
        };
        return Err(Failure::Refused(TcgPlusRefusal::new(status, error)));
    }
    match body.remove("success") {
        Some(Value::Object(success)) => Ok(success),
        _ => Err(unexpected()),
    }
}
