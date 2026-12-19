/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.642458
+ Revised: 	2026/12/16 01:05:19.847981
*/

//! One Bot API call: the token from the credential store, a rate limit waited out, and Telegram's refusal in words
//! for the user. The token is in the address's path, so no address or HTTP error text is ever logged or shown.

use super::{Sleep, TARGET};
use bounty_board_alerts::NotifyError;
use bounty_board_http::{Client, Method, Request, Timeouts};
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::TELEGRAM_TOKEN;
use serde_json::{Map, Value};
use std::time::Duration;

/// Telegram's "too many requests".
pub const TOO_MANY_REQUESTS: i64 = 429;
const UNAUTHORIZED: i64 = 401;
const FORBIDDEN: i64 = 403;
const NOT_FOUND: i64 = 404;

/// Longest rate-limit wait honoured, in seconds; Telegram asking for more fails the message instead.
pub const MAX_WAIT: i64 = 60;

/// Tries of one call, its first included, while Telegram asks to wait.
pub const TRIES: usize = 3;

/// How long each step of a call may take.
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// What the parts of a photo upload are told apart by, a number after it making it unlike anything they hold.
const BOUNDARY: &str = "bounty-board-photo";

/// What a call sends.
pub(super) enum Upload<'a> {
    /// The payload as JSON.
    Json(&'a Value),
    /// A photo: `fields` as form fields and the JPEG as the file `photo` (multipart).
    Photo {
        fields: &'a [(&'a str, &'a str)],
        jpeg: &'a [u8],
    },
}

impl Upload<'_> {
    fn body(&self) -> (String, Vec<u8>) {
        match self {
            Self::Json(payload) => (
                "application/json".to_owned(),
                payload.to_string().into_bytes(),
            ),
            Self::Photo { fields, jpeg } => {
                let boundary = boundary(fields, jpeg);
                (
                    format!("multipart/form-data; boundary={boundary}"),
                    multipart(&boundary, fields, jpeg),
                )
            }
        }
    }
}

/// A boundary found in none of the parts (a caption is scraped text).
fn boundary(fields: &[(&str, &str)], jpeg: &[u8]) -> String {
    let held = |candidate: &str| {
        fields.iter().any(|(_, value)| value.contains(candidate))
            || jpeg
                .windows(candidate.len())
                .any(|bytes| bytes == candidate.as_bytes())
    };
    let mut n = 0_u64;
    loop {
        let candidate = format!("{BOUNDARY}-{n}");
        if !held(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// The form fields, then the JPEG as `picture.jpg`.
fn multipart(boundary: &str, fields: &[(&str, &str)], jpeg: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in fields {
        let part = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        );
        body.extend_from_slice(part.as_bytes());
    }
    let file = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"picture.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
    );
    body.extend_from_slice(file.as_bytes());
    body.extend_from_slice(jpeg);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// What a call needs.
pub(super) struct Call<'a> {
    pub(super) secrets: &'a dyn SecretVault,
    pub(super) client: &'a Client,
    pub(super) api: &'a str,
    pub(super) sleep: &'a Sleep,
}

/// One answer: its HTTP status and Telegram's envelope.
struct Answer {
    status: u16,
    data: Map<String, Value>,
}

impl Answer {
    /// The wait Telegram asks for, when this is a rate limit worth waiting out.
    fn wait(&self) -> Option<u64> {
        if self.data.get("error_code").and_then(Value::as_i64) != Some(TOO_MANY_REQUESTS) {
            return None;
        }
        let wait = self.data.get("parameters")?.get("retry_after")?.as_i64()?;
        u64::try_from(wait).ok().filter(|_| wait <= MAX_WAIT)
    }
}

impl Call<'_> {
    /// The call's `result`; a [`NotifyError`] in words for the user when it failed.
    pub(super) fn call(&self, method: &str, upload: &Upload<'_>) -> Result<Value, NotifyError> {
        let token = self.secrets.get(TELEGRAM_TOKEN).map_err(|error| {
            tracing::error!(target: TARGET, "reading the Telegram bot token failed: {error}");
            NotifyError(bounty_board_i18n::t("notify.telegram.unreadable"))
        })?;
        if token.is_empty() {
            return Err(NotifyError(bounty_board_i18n::t(
                "notify.telegram.no_token",
            )));
        }
        let mut answer = self.post(&token, method, upload)?;
        for _ in 1..TRIES {
            let Some(wait) = answer.wait() else { break };
            tracing::warn!(target: TARGET, "telegram rate limit hit on {method}; waiting {wait}s");
            (self.sleep)(Duration::from_secs(wait));
            answer = self.post(&token, method, upload)?;
        }
        if answer.data.get("ok").is_some_and(truthy) {
            return Ok(answer.data.get("result").cloned().unwrap_or(Value::Null));
        }
        let code = answer
            .data
            .get("error_code")
            .cloned()
            .unwrap_or_else(|| Value::from(answer.status));
        let reason = match answer.data.get("description") {
            Some(Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };
        tracing::error!(target: TARGET, "telegram {method} refused: {code} {reason}");
        Err(NotifyError(bounty_board_i18n::t(&format!(
            "notify.telegram.{}",
            refusal(&code, &reason)
        ))))
    }

    fn post(&self, token: &str, method: &str, upload: &Upload<'_>) -> Result<Answer, NotifyError> {
        let failed = || NotifyError(bounty_board_i18n::t("notify.telegram.failed"));
        let (content_type, body) = upload.body();
        let request = Request::new(Method::Post, format!("{}/bot{token}/{method}", self.api))
            .body(&content_type, body)
            .timeouts(Timeouts::all(TIMEOUT));
        let response = self.client.send(&request).map_err(|error| {
            // the error's address has the bot token in its path: its reason only (the status, or the kind of fault
            // with a few words, never an address)
            tracing::error!(target: TARGET, "telegram {method} failed: {}", error.reason());
            failed()
        })?;
        let status = response.status();
        let data: Value = serde_json::from_slice(response.bytes()).map_err(|error| {
            tracing::error!(target: TARGET, "telegram {method} answered no JSON (HTTP {status}): {error}");
            failed()
        })?;
        let Value::Object(data) = data else {
            // a proxy's or an outage page's JSON: not Telegram's envelope
            tracing::error!(target: TARGET, "telegram {method} answered JSON that is not an object (HTTP {status})");
            return Err(failed());
        };
        Ok(Answer { status, data })
    }
}

/// Python's truth of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Telegram's refusal as a `notify.telegram.*` key, from its `error_code` and `description`.
pub(super) fn refusal(code: &Value, reason: &str) -> &'static str {
    match code.as_i64() {
        // a wrong token reads as an unknown bot: 401, or 404 on its address
        Some(UNAUTHORIZED | NOT_FOUND) => "bad_token",
        Some(FORBIDDEN) => "blocked",
        Some(TOO_MANY_REQUESTS) => "busy",
        _ if reason.to_lowercase().contains("chat not found") => "no_chat",
        _ => "rejected",
    }
}
