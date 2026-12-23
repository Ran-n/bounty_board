/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:19.645496
+ Revised: 	2026/12/23 15:00:29.292092
*/

//! "Enter *name* here every Monday": in an open store event's details, one button per player signed in to TCG+. A click
//! adds an automatic entry rule for that store with the event's weekday (in the store's own time zone) and type
//! ticked, or ticks them on the player's rule for that store; the message says where to find it.

use super::{
    EntryActions,
    entries::{Who, acts},
};
use crate::{
    background::{self, Failures, Job, JobError},
    controls::Button,
    icons::Icon,
    messages,
    style::row,
};
use bounty_board_check::StoreEventView;
use bounty_board_core::failures::unexpected_failure_text;
use bounty_board_entries::{EntryError, Slot, habit_text};
use bounty_board_i18n::{shared, t_with};
use bounty_board_players::Player;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, px};
use std::{rc::Rc, sync::Arc};

const THREAD: &str = "bounty-board-rule-save";

impl EntryActions {
    /// One button per signed-in player, for the top of the event's open details, called `habit-<event>-<player>`;
    /// nothing for an event the store no longer runs.
    pub fn habits(&self, view: &StoreEventView, cx: &Context<Self>) -> Option<AnyElement> {
        let event = &view.event;
        if view.removed_at.is_some() || event.cancelled || self.players().is_empty() {
            return None;
        }
        let of = Arc::new(event.clone());
        let button = |player: &Player| {
            let who = Rc::new(Who {
                slot: Slot::new(event.id, player.id?),
                name: player.handle(),
                event: Arc::clone(&of),
            });
            let name = format!("habit-{}-{}", event.id, who.slot.player_id);
            let words = habit_text(shared(), &who.name, event);
            let button = Button::new(name, words)
                .quiet()
                .icon(Icon::EventRepeat)
                .enabled(!self.saving_habits.contains(&who.slot));
            Some(button.on_click(acts(&who, cx, Self::add_habit)))
        };
        let buttons: Vec<Button> = self.players().iter().filter_map(button).collect();
        let drawn = row().w_full().flex_wrap().gap(px(6.0)).children(buttons);
        Some(drawn.into_any_element())
    }

    fn add_habit(&mut self, who: &Who, cx: &mut Context<Self>) {
        if !self.saving_habits.insert(who.slot) {
            return;
        }
        cx.notify();
        let player_id = who.slot.player_id;
        let label = format!("weekly rule for player {player_id}");
        // saving the app's own data has no failure of its own to foresee
        let job = Job::new(THREAD)
            .label(label)
            .failures(Failures::Bugs)
            .awaited_at_quit();
        let (entries, event) = (Arc::clone(&self.services.entries), Arc::clone(&who.event));
        let who = who.clone();
        background::run(
            job,
            cx,
            move || entries.add_habit(player_id, &event),
            move |this, result, cx| this.habit_added(&who, result, cx),
        );
    }

    fn habit_added(
        &mut self,
        who: &Who,
        result: Result<(), JobError<EntryError>>,
        cx: &mut Context<Self>,
    ) {
        self.saving_habits.remove(&who.slot);
        let told = match result {
            Ok(()) => Ok(t_with("store.rule_added", &[("name", &who.name)])),
            Err(error) => Err(error.text(|error| unexpected_failure_text(error.cause()))),
        };
        messages::outcome(told, cx);
        cx.notify();
    }
}
