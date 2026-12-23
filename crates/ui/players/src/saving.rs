/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.044162
+ Revised: 	2026/12/20 22:50:27.086498
*/

//! Saving a player's details: each field when it is left or Enter is pressed, each country when it is picked. What is
//! typed is checked at once, and stored in the background.

use crate::{
    TARGET,
    card::{ADDRESS, shown},
    failure::{Failure, words},
    tab::PlayersTab,
};
use bounty_board_core::clock::local_date;
use bounty_board_players::{Player, field_error};
use bounty_board_ui_shared::{
    background::{self, Failures, Job, JobError},
    fields::{Outcome, Wording},
};
use gpui::{App, Context, WeakEntity};
use std::sync::Arc;

const SAVE_THREAD: &str = "bounty-board-player-save";
const PHONE_COUNTRY: &str = "phone_country";
/// Picked and never typed: one that can't be stored goes back to the one that is, as the phone's does.
const COUNTRY: &str = "country";

/// How a save went, with the player as stored.
type Saved = Result<Player, JobError<Failure>>;

impl PlayersTab {
    /// What saves the field called `name` of the player `id`, for its `SavingField`.
    pub(crate) fn saver(
        tab: WeakEntity<Self>,
        id: i64,
        name: &'static str,
    ) -> impl Fn(&str, &mut App) -> Outcome + 'static {
        move |typed, cx| {
            let saving = tab.update(cx, |tab, cx| tab.save_field((id, name), typed, cx));
            saving.unwrap_or_else(|error| {
                tracing::error!(target: TARGET, "{name} of player {id} not saved: {error:#}");
                Outcome::Refused("failure.bug".into())
            })
        }
    }

    /// Why `value` can't be the field called `name`, as words that follow the language.
    fn refusal(&self, name: &'static str, value: &str) -> Option<Wording> {
        let today = local_date(self.services.clock.now());
        field_error(name, value, today)?;
        let value = value.to_owned();
        let words = move || field_error(name, &value, today).unwrap_or_default();
        Some(Wording::new(words))
    }

    fn save_field(
        &mut self,
        (id, name): (i64, &'static str),
        typed: &str,
        cx: &mut Context<Self>,
    ) -> Outcome {
        let value = match self.card(id) {
            Some(card) if name == ADDRESS => card.player.alert_email_to_save(typed),
            _ => typed.to_owned(),
        };
        if let Some(why) = self.refusal(name, &value) {
            return Outcome::Refused(why);
        }
        self.store((id, name, value), cx, move |tab, saved, cx| {
            tab.field_stored((id, name), saved, cx);
        });
        Outcome::UnderWay
    }

    fn store(
        &self,
        (id, name, value): (i64, &'static str, String),
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Saved, &mut Context<Self>) + 'static,
    ) {
        let data = Arc::clone(&self.services.data);
        // Never the value itself: it is personal.
        let job = Job::new(SAVE_THREAD).label(format!("saving {name} of player {id}"));
        let job = job.gate(&self.writes).failures(Failures::Bugs);
        let job = job.awaited_at_quit(); // what was typed is kept, even when the window closes meanwhile
        let work = move || data.set_field(id, name, &value).map_err(Failure::from);
        background::run(job, cx, work, done);
    }

    /// The answer goes to the field once this view is free again: the field may hold a newer text by then, which it
    /// saves through this view.
    fn field_stored(
        &mut self,
        (id, name): (i64, &'static str),
        saved: Saved,
        cx: &mut Context<Self>,
    ) {
        self.stored_something();
        cx.notify();
        let Some(card) = self.card_mut(id) else {
            return; // deleted meanwhile, its fields with it
        };
        let (outcome, stored) = match saved {
            Ok(player) => {
                card.player.adopt(&player, name);
                card.alerts.forget_problem(); // it may have been about this address
                (Outcome::Saved, Some(shown(&card.player, name).to_owned()))
            }
            Err(error) => (Outcome::Refused(Wording::new(move || words(&error))), None),
        };
        if name == "email" {
            card.show_field(ADDRESS, cx); // which follows it, unless it is another
        }
        let Some(field) = card.field(name).cloned() else {
            return;
        };
        cx.defer(move |cx| {
            field.update(cx, |field, cx| {
                match outcome {
                    Outcome::Refused(why) if name == COUNTRY => field.put_back(why, cx),
                    outcome => field.settle(outcome, cx),
                }
                if let Some(stored) = stored {
                    field.saved_elsewhere(&stored, cx); // without the spaces around it
                }
            });
        });
    }

    /// The phone's country `code` was picked. One pick is stored at a time, the newest last.
    pub(crate) fn pick_phone_country(&mut self, id: i64, code: &str, cx: &mut Context<Self>) {
        let problem = self.refusal(PHONE_COUNTRY, code);
        let Some(card) = self.card_mut(id) else {
            return;
        };
        cx.notify();
        let country = &mut card.phone_country;
        country.problem = problem;
        if country.problem.is_some() {
            return; // the one there was stays
        }
        country.picked = Some(code.to_owned());
        if !std::mem::replace(&mut country.saving, true) {
            self.store_phone_country(id, code.to_owned(), cx);
        }
    }

    fn store_phone_country(&self, id: i64, code: String, cx: &mut Context<Self>) {
        let value = code.clone();
        self.store((id, PHONE_COUNTRY, value), cx, move |tab, saved, cx| {
            tab.phone_country_stored((id, &code), saved, cx);
        });
    }

    fn phone_country_stored(
        &mut self,
        (id, code): (i64, &str),
        saved: Saved,
        cx: &mut Context<Self>,
    ) {
        self.stored_something();
        cx.notify();
        let Some(card) = self.card_mut(id) else {
            return;
        };
        let country = &mut card.phone_country;
        country.saving = false;
        let newer = country.picked.take().filter(|picked| picked != code);
        match saved {
            Ok(player) => card.player.adopt(&player, PHONE_COUNTRY),
            Err(error) => country.problem = Some(Wording::new(move || words(&error))),
        }
        if let Some(newer) = newer {
            self.pick_phone_country(id, &newer, cx);
        }
    }
}
