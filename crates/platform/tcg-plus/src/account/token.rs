/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.504829
+ Revised: 	2026/12/20 01:59:01.862004
*/

//! What the session token and the profile say about the account.

use super::TARGET;
use super::request::Failure;
use crate::values::clean_text;
use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use bounty_board_core::python::json::{python_str, read_json_bytes};
use bounty_board_core::python::values::truthy;
use serde_json::{Map, Value};

/// Base64url with or without its padding, as Python's `urlsafe_b64decode` of a padded payload reads it.
const PAYLOAD: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// The Bandai Namco ID named in a session token's payload; `""` when it names none.
pub fn account_id(token: &str) -> String {
    named_account(token).unwrap_or_else(|| {
        tracing::warn!(
            target: TARGET,
            "TCG+ session token names no account; duplicate sign-ins can't be told apart"
        );
        String::new()
    })
}

fn named_account(token: &str) -> Option<String> {
    let payload = token.split('.').nth(1)?;
    let bytes = PAYLOAD.decode(payload).ok()?;
    let data: Value = read_json_bytes(&bytes).ok()?;
    let id = data.as_object()?.get("bnid")?.as_object()?.get("userID")?;
    Some(python_str(id))
}

/// The answer's `name`, which it must have.
pub(crate) fn field(body: &Map<String, Value>, name: &str) -> Result<String, Failure> {
    match body.get(name) {
        Some(value) if truthy(value) => Ok(python_str(value)),
        _ => Err(Failure::layout(format!("TCG+ answer has no {name}"))),
    }
}

/// The first `name` value anywhere in a nested answer.
pub(crate) fn find_text(value: &Value, name: &str) -> String {
    let children: Vec<&Value> = match value {
        Value::Object(fields) => {
            if let Some(found) = fields.get(name).filter(|found| truthy(found)) {
                return clean_text(Some(found));
            }
            fields.values().collect()
        }
        Value::Array(items) => items.iter().collect(),
        _ => return String::new(),
    };
    children
        .into_iter()
        .map(|child| find_text(child, name))
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}
