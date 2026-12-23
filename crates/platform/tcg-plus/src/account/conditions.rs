/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.381481
+ Revised: 	2026/12/20 01:12:00.048177
*/

//! What TCG+ says about entering an event.

use super::TcgPlusAccounts;
use super::request::{Call, Failure};
use crate::values::{moment, whole_number};
use bounty_board_core::python::values::truthy;
use bounty_board_entries::EntryConditions;
use serde_json::{Map, Value};

impl TcgPlusAccounts {
    pub(crate) fn read_conditions(
        &self,
        token: &str,
        event_id: i64,
    ) -> Result<EntryConditions, Failure> {
        let path = format!("/user/event/{event_id}");
        let Some(Value::Object(event)) = self
            .request(&Call::get(&path).token(token))?
            .remove("event")
        else {
            return Err(Failure::layout(format!(
                "TCG+ event {event_id}: no event in the answer"
            )));
        };
        let opens_at = moment(event.get("apply_start_datetime")).map_err(|error| {
            Failure::layout(format!(
                "TCG+ event {event_id}: unreadable registration opening ({})",
                error.name_and_text()
            ))
        })?;
        let teams = whole_number(event.get("team_count")).map_err(|error| {
            Failure::layout(format!(
                "TCG+ event {event_id}: unreadable team count ({})",
                error.name_and_text()
            ))
        })?;
        let flag = |name: &str| event.get(name).is_some_and(truthy);
        Ok(EntryConditions {
            at_store: flag("no_use_tcg_plus"),
            event_cancelled: flag("is_canceled"),
            team: teams > 1,
            identity_check: flag("is_mynumber_auth_entry")
                || flag("event_application_face_recognition_setting"),
            questionnaire: self.questionnaire(token, event_id)?,
            appliable: appliable(&event),
            opens_at,
        })
    }
}

/// Whether TCG+ lets this user apply now: yes unless it says otherwise.
fn appliable(event: &Map<String, Value>) -> bool {
    event.get("is_appliable_by_user").is_none_or(truthy)
}
