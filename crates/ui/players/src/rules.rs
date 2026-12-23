/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.981200
+ Revised: 	2026/12/23 15:00:27.913990
*/

//! A player's automatic entry rules, edited in place: every change is stored at once, its line dimmed meanwhile. One
//! that can't be stored leaves the line as it is stored, and the reason is told.

use crate::{
    TARGET,
    failure::{Failure, words},
    services::PlayersData,
    tab::PlayersTab,
};
use bounty_board_entries::{AutoEntryRule, RuleScope};
use bounty_board_players::RulePlace;
use bounty_board_ui_shared::{
    background::{self, Failures, Job},
    messages,
    tab::Tab,
};
use gpui::Context;
use std::sync::Arc;

const SAVE_THREAD: &str = "bounty-board-rule-save";

/// What is being stored of the rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RuleWork {
    /// A new one of this player.
    Adding(i64),
    /// A change of this one, or its end.
    Changing(i64),
}

/// The place `rule` looks in.
pub(crate) fn place_of(rule: &AutoEntryRule) -> RulePlace {
    match rule.scope {
        RuleScope::Favourites => RulePlace::Favourites,
        RuleScope::Radius => RulePlace::Radius,
        RuleScope::Store => RulePlace::Store(rule.store_id.unwrap_or_default()),
    }
}

/// `rule` looking in `place`.
pub(crate) fn with_place(rule: &AutoEntryRule, place: RulePlace) -> AutoEntryRule {
    let (scope, store_id) = match place {
        RulePlace::Favourites => (RuleScope::Favourites, None),
        RulePlace::Radius => (RuleScope::Radius, None),
        RulePlace::Store(id) => (RuleScope::Store, Some(id)),
    };
    AutoEntryRule {
        scope,
        store_id,
        ..rule.clone()
    }
}

/// `rule` with `day` (Monday 0) ticked, or no longer.
pub(crate) fn with_day(rule: &AutoEntryRule, day: u8) -> AutoEntryRule {
    let mut rule = rule.clone();
    if !rule.weekdays.remove(&day) {
        rule.weekdays.insert(day);
    }
    rule
}

/// `rule` with the event type `kind` ticked, or no longer.
pub(crate) fn with_kind(rule: &AutoEntryRule, kind: &str) -> AutoEntryRule {
    let mut rule = rule.clone();
    if !rule.kinds.remove(kind) {
        rule.kinds.insert(kind.to_owned());
    }
    rule
}

impl PlayersTab {
    /// A new rule at the end of the player's.
    pub(crate) fn add_rule(&mut self, player_id: i64, cx: &mut Context<Self>) {
        let what = format!("adding a rule for {player_id}");
        let work = (RuleWork::Adding(player_id), what);
        self.write_rule(work, cx, move |data| {
            Ok(data.add_rule(player_id).map(drop)?)
        });
    }

    /// Store the rule as changed.
    pub(crate) fn save_rule(&mut self, rule: AutoEntryRule, cx: &mut Context<Self>) {
        let Some(id) = rule.id else {
            tracing::error!(target: TARGET, "a rule that isn't stored can't be changed");
            return;
        };
        let work = (RuleWork::Changing(id), format!("saving rule {id}"));
        self.write_rule(work, cx, move |data| Ok(data.save_rule(&rule).map(drop)?));
    }

    pub(crate) fn delete_rule(&mut self, id: i64, cx: &mut Context<Self>) {
        let work = (RuleWork::Changing(id), format!("deleting rule {id}"));
        self.write_rule(work, cx, move |data| Ok(data.delete_rule(id)?));
    }

    /// Do `write` in the background, what it is about dimmed until it is stored and shown.
    fn write_rule(
        &mut self,
        (what, label): (RuleWork, String),
        cx: &mut Context<Self>,
        write: impl FnOnce(&dyn PlayersData) -> Result<(), Failure> + Send + 'static,
    ) {
        if !self.rules_busy.insert(what) {
            return; // being stored already
        }
        let data = Arc::clone(&self.services.data);
        let job = Job::new(SAVE_THREAD).label(label).gate(&self.writes);
        let work = move || {
            write(&*data)?;
            // At once, so the line is never undimmed as it was before.
            Ok::<_, Failure>(data.rules()?)
        };
        let job = job.failures(Failures::Bugs).awaited_at_quit();
        background::run(job, cx, work, move |tab, written, cx| {
            tab.rules_busy.remove(&what);
            tab.stored_something();
            match written {
                Ok(rules) => tab.rules = rules,
                Err(error) => messages::error(words(&error), cx),
            }
            tab.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{place_of, with_day, with_kind, with_place};
    use bounty_board_entries::AutoEntryRule;
    use bounty_board_players::RulePlace;

    #[test]
    fn unit_a_rule_looks_where_its_place_says() {
        let rule = AutoEntryRule::new(1);
        for place in [
            RulePlace::Radius,
            RulePlace::Store(30),
            RulePlace::Favourites,
        ] {
            assert_eq!(place_of(&with_place(&rule, place)), place);
        }
        let store = with_place(&rule, RulePlace::Store(30));
        assert_eq!(with_place(&store, RulePlace::Radius).store_id, None);
    }

    #[test]
    fn unit_a_second_tick_takes_the_first_back() {
        let rule = AutoEntryRule::new(1);
        let without = with_day(&rule, 0);
        assert!(!without.weekdays.contains(&0) && without.weekdays.len() == 6);
        assert_eq!(with_day(&without, 0), rule);
        let with = with_kind(&rule, "Pre-release");
        assert!(with.ready());
        assert_eq!(with_kind(&with, "Pre-release"), rule);
    }
}
