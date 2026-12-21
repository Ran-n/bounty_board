/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:19.315712
+ Revised: 	2026/12/20 17:50:20.185774
*/

//! The entry row of a store event's card: a chip per signed-in player, the question whether to withdraw one, or the
//! questionnaire of one. Each event's parts are called `entry-<event>-…`, a player's chip `entry-<event>-<player>`.

use super::{
    EntryActions,
    entries::{Who, acts},
    listed,
};
use crate::{
    Located,
    controls::{Availability, Button, ChipTone, StatusChip, hinted},
    icons::Icon,
    messages,
    style::{SMALL, row},
    theme,
};
use bounty_board_check::StoreEventView;
use bounty_board_entries::{ChipLook, EntryRow, PlayerChip, Slot};
use bounty_board_i18n::{shared, t, t_with};
use bounty_board_players::Player;
use bounty_board_stores::StoreEvent;
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div, px};
use jiff::{Timestamp, tz::TimeZone};
use std::{rc::Rc, sync::Arc};

/// A row of the card, its parts going to another line where there is no room.
fn wrapping() -> Div {
    row().w_full().flex_wrap().gap(px(6.0))
}

impl EntryActions {
    /// What the row of `view` shows at `now`.
    fn shown(&self, view: &StoreEventView, now: Timestamp) -> EntryRow {
        let words = (shared(), &TimeZone::system());
        let lookups = &*self.services.entries;
        self.desk.row(&listed(view, now), lookups, words)
    }

    /// The entry row of an event card; nothing for an event that can't be entered any more.
    pub fn row(
        &self,
        view: &StoreEventView,
        now: Timestamp,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let who = |slot: Slot, name: String| {
            let event = Arc::new(view.event.clone());
            Rc::new(Who { slot, name, event })
        };
        let drawn = match self.shown(view, now) {
            EntryRow::Nothing => return None,
            EntryRow::SignInFirst => Self::sign_in_first(view.event.id),
            EntryRow::Chips(chips) => self.chips(chips, &view.event, cx),
            EntryRow::Confirm { slot, name, busy } => Self::confirm(&who(slot, name), !busy, cx),
            EntryRow::Asks { slot, name, .. } => self.questionnaire(&who(slot, name), cx),
        };
        Some(drawn.into_any_element())
    }

    fn sign_in_first(event_id: i64) -> Div {
        let register = Button::new(format!("entry-{event_id}-register"), t("entry.register"))
            .primary()
            .icon(Icon::HowToReg)
            .tooltip(t("entry.register_tip"))
            .on_click(|_, _, cx| messages::error(t("entry.sign_in_first"), cx));
        wrapping().child(register)
    }

    fn chips(&self, chips: Vec<PlayerChip>, event: &StoreEvent, cx: &Context<Self>) -> Div {
        let label = div()
            .text_size(px(SMALL))
            .text_color(theme::active(cx).fg_dim)
            .child(t("entry.row_label"));
        let name = format!("entry-{}-label", event.id);
        let label = hinted(name.clone(), label, t("entry.row_tip")).located(name);
        let event = Arc::new(event.clone());
        let chips = chips.into_iter().map(|chip| {
            let who = Rc::new(Who {
                slot: chip.slot,
                name: self
                    .desk
                    .player(chip.slot)
                    .map_or_else(String::new, Player::handle),
                event: Arc::clone(&event),
            });
            Self::chip(chip, &who, cx)
        });
        wrapping().child(label).children(chips.collect::<Vec<_>>())
    }

    fn chip(chip: PlayerChip, who: &Rc<Who>, cx: &Context<Self>) -> StatusChip {
        let (icon, tone) = dress(chip.look);
        let act = move |this: &mut Self, who: &Who, cx: &mut Context<Self>| match chip.look {
            ChipLook::Enter => this.enter(who, cx),
            ChipLook::Entered => this.ask_to_withdraw(who.slot, cx),
            ChipLook::Arm => this.arm(who, cx),
            ChipLook::Armed => this.disarm(who, cx),
        };
        StatusChip::new(chip_name(chip.slot), (icon, chip.text), tone)
            .busy(chip.busy)
            .tooltip(chip.hint)
            .on_click(acts(who, cx, act))
    }

    /// Asked in place of the chips before an entry is withdrawn.
    fn confirm(who: &Rc<Who>, works: impl Into<Availability>, cx: &Context<Self>) -> Div {
        let (id, works) = (who.slot.event_id, works.into());
        let question = withdraw_question(&who.name);
        let cancel = Button::new(format!("entry-{id}-cancel"), t("entry.cancel"))
            .danger()
            .icon(Icon::EventBusy)
            .enabled(works)
            .on_click(acts(who, cx, Self::withdraw));
        let keep = Button::new(format!("entry-{id}-keep"), t("entry.keep"))
            .quiet()
            .enabled(works)
            .on_click(acts(who, cx, |this, who, cx| this.keep(who.slot, cx)));
        wrapping()
            .child(div().min_w_0().pr_1().child(question))
            .child(cancel)
            .child(keep)
    }
}

fn withdraw_question(name: &str) -> String {
    t_with("entry.confirm_cancel", &[("name", &name)])
}

fn dress(look: ChipLook) -> (Icon, ChipTone) {
    match look {
        ChipLook::Enter => (Icon::PersonAddAlt1, ChipTone::Offer),
        ChipLook::Entered => (Icon::CheckCircle, ChipTone::Done),
        ChipLook::Arm => (Icon::Alarm, ChipTone::Offer),
        ChipLook::Armed => (Icon::AlarmOn, ChipTone::Set),
    }
}

fn chip_name(slot: Slot) -> String {
    format!("entry-{}-{}", slot.event_id, slot.player_id)
}

/// What the rows show, for the UI tests.
#[cfg(feature = "test-driver")]
impl EntryActions {
    /// The entry row of `view` as a person reads it.
    pub fn told(&self, view: &StoreEventView, now: Timestamp) -> serde_json::Value {
        use serde_json::json;
        match self.shown(view, now) {
            EntryRow::Nothing => json!("nothing"),
            EntryRow::SignInFirst => json!("sign in first"),
            EntryRow::Confirm { name, busy, .. } => {
                json!({"confirm": withdraw_question(&name), "busy": busy})
            }
            EntryRow::Asks { slot, name, busy } => self.questions_told(slot, &name, busy.into()),
            EntryRow::Chips(chips) => {
                let chip = |chip: PlayerChip| {
                    let (icon, tone) = dress(chip.look);
                    json!({
                        "icon": format!("{icon:?}"), "tone": format!("{tone:?}"),
                        "name": chip_name(chip.slot), "look": chip.look.as_str(), "text": chip.text,
                        "hint": chip.hint, "busy": chip.busy,
                    })
                };
                json!({"label": t("entry.row_label"), "chips": chips.into_iter().map(chip).collect::<Vec<_>>()})
            }
        }
    }
}
