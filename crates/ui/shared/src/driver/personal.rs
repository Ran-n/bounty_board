/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:00:14.971524
+ Revised: 	2026/12/20 11:52:11.104903
*/

//! Nothing of whoever runs the tests may be on screen: the state query refuses to answer with their user name or the
//! path of their profile in it, so a baseline or a failed test's output never shows either.

use serde_json::Value;
use std::path::Path;

/// Shorter names are parts of too many words to look for.
const SHORTEST: usize = 3;

/// What would identify the user, in lower case.
#[derive(Debug, Default)]
pub(super) struct Personal {
    terms: Vec<String>,
}

impl Personal {
    /// This PC's: the account's name, the profile folder and that folder's name.
    pub(super) fn of_this_pc() -> Self {
        let read = |name| std::env::var(name).unwrap_or_default();
        Self::named(&read("USERNAME"), &read("USERPROFILE"))
    }

    fn named(user: &str, profile: &str) -> Self {
        let folder = Path::new(profile).file_name();
        let folder = folder.map(|name| name.to_string_lossy().into_owned());
        let terms = [
            user.to_owned(),
            profile.to_owned(),
            folder.unwrap_or_default(),
        ];
        let terms = terms.iter().map(|term| term.trim().to_lowercase());
        Self {
            terms: terms
                .filter(|term| term.chars().count() >= SHORTEST)
                .collect(),
        }
    }

    /// Refuses `state` when a text in it holds one of them; the error says where, never what.
    pub(super) fn refuse_in(&self, state: &Value) -> Result<(), String> {
        match self.place_in(state, "state") {
            Some(place) => Err(format!(
                "{place} shows the user name or the profile folder of this PC"
            )),
            None => Ok(()),
        }
    }

    fn place_in(&self, value: &Value, place: &str) -> Option<String> {
        match value {
            Value::String(text) => self.is_in(text).then(|| place.to_owned()),
            Value::Array(items) => {
                let mut items = items.iter().enumerate();
                items.find_map(|(at, item)| self.place_in(item, &format!("{place}[{at}]")))
            }
            Value::Object(fields) => fields.iter().find_map(|(name, field)| {
                if self.is_in(name) {
                    return Some(format!("a name in {place}"));
                }
                self.place_in(field, &format!("{place}.{name}"))
            }),
            _ => None,
        }
    }

    /// Whether one of them is in `text` as a word of its own: `ann` is not in `planned`.
    fn is_in(&self, text: &str) -> bool {
        let text = text.to_lowercase().replace('/', "\\");
        self.terms.iter().any(|term| {
            text.match_indices(term.as_str()).any(|(at, _)| {
                let before = text[..at].chars().next_back();
                let after = text[at + term.len()..].chars().next();
                ![before, after]
                    .into_iter()
                    .flatten()
                    .any(char::is_alphanumeric)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Personal;
    use serde_json::json;

    fn someone() -> Personal {
        Personal::named("Maria", r"C:\Users\mar-lo")
    }

    #[test]
    fn unit_a_state_with_the_user_in_it_is_refused_and_the_refusal_names_neither() {
        let states = [
            json!({"page": {"path": r"C:\Users\mar-lo\AppData"}}),
            json!({"page": {"path": "c:/users/mar-lo/x"}}),
            json!({"page": ["fine", "Hello MARIA!"]}),
            json!({"drawn": {"elements": {"open-maria": 1}}}),
            json!({"given": {"links": ["https://example.test/~mar-lo"]}}),
        ];
        for state in states {
            let refused = someone().refuse_in(&state).expect_err("refused");
            let said = refused.to_lowercase();
            assert!(
                !said.contains("maria") && !said.contains("mar-lo"),
                "{said}"
            );
        }
    }

    #[test]
    fn unit_a_state_of_the_demo_world_is_answered() {
        let state = json!({"page": {"title": "Marias island", "path": r"C:\Users\Public\tests"}});
        assert_eq!(someone().refuse_in(&state), Ok(()));
        let nobody = Personal::named("", "");
        assert_eq!(nobody.refuse_in(&json!({"page": "anything"})), Ok(()));
        assert!(Personal::named("al", "").terms.is_empty(), "too short");
    }
}
