/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.922158
+ Revised: 	2026/12/23 15:00:27.681225
*/

//! Adding a player, and deleting one once the question on their card was answered.

use crate::{
    TARGET,
    failure::{Failure, foreseen, sign_out_words, words},
    tab::{Asked, PlayersTab},
};
use bounty_board_ui_shared::{
    background::{self, Failures, Job, JobError},
    messages,
    tab::Tab,
};
use gpui::Context;
use std::sync::Arc;

const ADD_THREAD: &str = "bounty-board-player-add";
const DELETE_THREAD: &str = "bounty-board-player-delete";

impl PlayersTab {
    /// A new player to fill in.
    pub(crate) fn add(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.adding, true) {
            return;
        }
        let data = Arc::clone(&self.services.data);
        let job = Job::new(ADD_THREAD)
            .failures(Failures::Bugs)
            .awaited_at_quit();
        let work = move || data.add_player().map_err(Failure::from);
        background::run(job.gate(&self.writes), cx, work, |tab, added, cx| {
            tab.adding = false;
            tab.stored_something();
            if let Err(error) = added {
                messages::error(words(&error), cx);
            }
            tab.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }

    /// Ask on the card of `player` whether to delete them; on no card with `None`.
    pub(crate) fn ask_to_delete(&mut self, player: Option<i64>, cx: &mut Context<Self>) {
        self.asked = player.map(|player| Asked {
            player,
            deleting: false,
        });
        cx.notify();
    }

    /// Whether the player is being deleted: nobody signs them in any more.
    pub(crate) fn is_going(&self, player: i64) -> bool {
        let asked = self.asked.as_ref();
        asked.is_some_and(|asked| asked.deleting && asked.player == player)
    }

    /// Forget the player's TCG+ session, which must not outlive them, and delete them. They are kept when the session
    /// can't be forgotten. Their sign-in window closes first if it is open: it would sign in nobody. A sign-in TCG+ is
    /// still checking is ended by the sign-out, and keeps nothing (`EntryError::SignedOutMeanwhile`).
    pub(crate) fn delete(&mut self, player: i64, cx: &mut Context<Self>) {
        self.asked = Some(Asked {
            player,
            deleting: true,
        });
        let data = Arc::clone(&self.services.data);
        let signing_in = self.sign_in.waiting == Some(player);
        let work = move || {
            if signing_in {
                data.close_sign_in_window();
            }
            foreseen("signing a player out to delete them", data.sign_out(player))?;
            let deleted = data.delete_player(player);
            // The job takes its errors for foreseen ones, as a locked vault is; nobody foresaw this one.
            deleted.inspect_err(|error| {
                tracing::error!(target: TARGET, "deleting player {player}: {error:#}");
            })?;
            Ok::<(), Failure>(())
        };
        let job = Job::new(DELETE_THREAD).gate(&self.writes).awaited_at_quit();
        background::run(job, cx, work, move |tab, deleted, cx| {
            tab.deleted(player, deleted, cx);
        });
        cx.notify();
    }

    fn deleted(
        &mut self,
        player: i64,
        deleted: Result<(), JobError<Failure>>,
        cx: &mut Context<Self>,
    ) {
        self.stored_something();
        let asked = self.asked.take();
        match deleted {
            Ok(()) => {
                self.asked = asked.filter(|asked| asked.player != player);
                self.cards.retain(|card| card.id != player);
                self.lay_out_again();
            }
            Err(error) => {
                self.asked = asked.map(|asked| Asked {
                    deleting: false,
                    ..asked
                });
                messages::error(sign_out_words(&error), cx);
            }
        }
        self.refresh(cx);
        cx.notify();
    }
}
