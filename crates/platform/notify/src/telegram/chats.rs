/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:22.743584
+ Revised: 	2026/12/15 20:31:36.186392
*/

//! Which chat wrote to the bot last: the most recent private chat, else the most recent group (players sharing
//! one chat, a family's group).

use super::TARGET;
use serde_json::{Value, json};

/// How many of the bot's latest updates are looked through (Telegram's own cap per call).
pub const RECENT_UPDATES: i64 = 100;

/// The `getUpdates` payload: the latest messages. Without an offset Telegram answers with the OLDEST 100
/// unconfirmed updates; a negative one counts from the end.
pub(super) fn request() -> Value {
    json!({"allowed_updates": ["message"], "offset": -RECENT_UPDATES})
}

/// The update's `update_id`, or -1 when Telegram sent none (such updates sort last).
fn update_id(update: &Value) -> i64 {
    update
        .get("update_id")
        .and_then(Value::as_i64)
        .unwrap_or(-1)
}

/// The chat ID of the newest private chat in `result`, else of the newest group; `""` when none wrote.
pub(super) fn newest(result: &Value) -> String {
    let mut updates: Vec<&Value> = result.as_array().map_or_else(Vec::new, |list| {
        list.iter().filter(|u| u.is_object()).collect()
    });
    updates.sort_by_key(|update| std::cmp::Reverse(update_id(update)));
    let chats: Vec<&Value> = updates
        .iter()
        .filter_map(|update| update.get("message")?.get("chat"))
        .filter(|chat| chat.get("id").is_some_and(|id| !id.is_null()))
        .collect();
    let private = chats
        .iter()
        .find(|chat| chat.get("type").and_then(Value::as_str) == Some("private"));
    let Some(chat) = private.or(chats.first()) else {
        tracing::warn!(target: TARGET, "no messages to the bot found; send it any message first");
        return String::new();
    };
    let kind = chat
        .get("type")
        .and_then(Value::as_str)
        .filter(|kind| !kind.is_empty())
        .unwrap_or("unknown");
    tracing::info!(target: TARGET, "found a telegram {kind} chat");
    match &chat["id"] {
        Value::String(id) => id.clone(),
        id => id.to_string(),
    }
}
