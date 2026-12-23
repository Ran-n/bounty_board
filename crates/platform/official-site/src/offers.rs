/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:20:04.517512
+ Revised: 	2026/12/15 15:49:05.187374
*/

//! The schema.org offers a ticket shop embeds in its page (Humanitix, Eventbrite), one line each:
//! "<name> Price: <amount> <currency>", written as the Python app wrote them (`str()` of each JSON value).

use crate::html_text::compiled;
use crate::json_reader::loads;
use crate::python_json::Json;
use regex::Regex;
use std::sync::LazyLock;

const TARGET: &str = "bounty_board::ticket_pages";

static STRUCTURED: LazyLock<Regex> =
    LazyLock::new(|| compiled(r"(?is)<script[^>]*application/ld\+json[^>]*>(.*?)</script>"));
const OFFER_TYPES: [&str; 2] = ["Offer", "AggregateOffer"];
/// The deepest the offer search follows a tree. Python's search is a recursive generator, one frame per level
/// and one more under an object (its `_types` call): with `offer_lines` called from a script's top level its
/// recursion limit of 1000 frames leaves 998 for them (measured; a deeper caller lowers it), so a list or a
/// scalar is followed down to level 998 and an object to level 997, the top being level 1.
const MAX_WALK: usize = 998;

/// One "<name> Price: <amount> <currency>" line per schema.org offer embedded in `page`; a block that isn't
/// JSON, or is nested past what Python's reader or offer search follows, is skipped.
pub fn offer_lines(page: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for block in STRUCTURED.captures_iter(page) {
        let data = match loads(&block[1]) {
            Ok(data) => data,
            Err(error) => {
                tracing::debug!(target: TARGET, "unreadable structured data block skipped: {error}");
                continue;
            }
        };
        let mut walk = Walk::default();
        if walk.visit(&data, "", 1).is_err() {
            tracing::debug!(target: TARGET, "structured data block nested past {MAX_WALK} levels skipped");
            continue;
        }
        lines.extend(
            walk.found
                .into_iter()
                .filter_map(|(name, offer)| line(&name, offer)),
        );
    }
    lines
}

fn line(name: &str, offer: &Json) -> Option<String> {
    let amount = offer.get("price").or_else(|| offer.get("lowPrice"))?;
    let currency = offer.get("priceCurrency")?;
    if matches!(amount, Json::Null) || *amount == Json::Text(String::new()) || !currency.truthy() {
        return None;
    }
    let named = offer
        .get("name")
        .filter(|own| own.truthy())
        .map_or_else(|| name.to_owned(), Json::python_str);
    Some(format!(
        "{named} Price: {} {}",
        amount.python_str(),
        currency.python_str()
    ))
}

/// The schema.org types an `@type` names: one string, or a list of them (anything else names none).
fn is_offer(kind: Option<&Json>) -> bool {
    match kind {
        Some(Json::Text(name)) => OFFER_TYPES.contains(&name.as_str()),
        Some(Json::List(names)) => names
            .iter()
            .any(|name| matches!(name, Json::Text(name) if OFFER_TYPES.contains(&name.as_str()))),
        _ => false,
    }
}

/// A tree nested past [`MAX_WALK`].
struct TooDeep;

/// The offers found so far in a JSON-LD tree, with the name of the nearest thing each is offered for.
#[derive(Default)]
struct Walk<'a> {
    found: Vec<(String, &'a Json)>,
}

impl<'a> Walk<'a> {
    /// Every offer in `node` (at `depth`, the top being 1), named `name` unless something inside names them.
    fn visit(&mut self, node: &'a Json, name: &str, depth: usize) -> Result<(), TooDeep> {
        if depth + usize::from(matches!(node, Json::Object(_))) > MAX_WALK {
            return Err(TooDeep);
        }
        match node {
            Json::List(items) => {
                for item in items {
                    self.visit(item, name, depth + 1)?;
                }
            }
            Json::Object(_) if is_offer(node.get("@type")) => {
                self.found.push((name.to_owned(), node))
            }
            Json::Object(entries) => {
                let here = match node.get("name") {
                    Some(Json::Text(label)) => label.as_str(),
                    _ => name,
                };
                for (_, value) in entries {
                    self.visit(value, here, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
