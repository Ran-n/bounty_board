/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:21.517162
+ Revised: 	2026/12/20 17:50:20.292629
*/

//! Answering an event's questionnaire, one question at a time. Picking one of a question's answers moves on to the next
//! by itself, and so does Enter in a number field holding a number or nothing. The answers are the model's `Form`; they
//! belong to that one entry and are never saved. How they are drawn is in `questions_drawn`.

use super::{EntryActions, TARGET};
use crate::fields::{InputEvent, TextInput, finish_editing};
use bounty_board_core::enlarged::{Moved, Turn};
use bounty_board_entries::{Form, Question, QuestionKind, Slot};
use bounty_board_i18n::shared;
use gpui::{AppContext, Context, Entity, Window};

impl EntryActions {
    pub(super) fn back(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.desk.drop_answers(slot);
        self.forget_fields();
        cx.notify();
    }

    pub(super) fn turn(&mut self, slot: Slot, turn: Turn, cx: &mut Context<Self>) {
        if self.desk.go(slot, turn) == Moved::Yes {
            finish_editing(cx); // Enter in a field moves on from it: the next one may have the keyboard
            self.show_field(slot, cx);
            cx.notify();
        }
    }

    /// One of a question's answers is picked: a whole answer, so the next question follows by itself.
    pub(super) fn pick(&mut self, slot: Slot, option: &str, cx: &mut Context<Self>) {
        self.fill(slot, cx, |form, question| form.set(question, option));
        self.turn(slot, Turn::Next, cx);
    }

    pub(super) fn tick(&mut self, slot: Slot, option: &str, cx: &mut Context<Self>) {
        self.fill(slot, cx, |form, question| form.tick(question, option));
    }

    /// Change the answer to the question shown; nothing while the answers are being sent.
    fn fill(&mut self, slot: Slot, cx: &mut Context<Self>, change: impl FnOnce(&mut Form, i64)) {
        let Some(form) = self.desk.form_to_fill(slot) else {
            return;
        };
        if let Some(question) = form.question().map(|question| question.id) {
            change(form, question);
            cx.notify();
        }
    }

    /// Give the question shown its field, when it takes one. The field takes the keyboard once it is seen, which may be
    /// later: TCG+ can answer while another tab is open. Afterwards: a window is needed, and an answer from TCG+ has
    /// none.
    pub(super) fn show_field(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.forget_fields();
        self.fields.remove(&slot);
        let (window, this) = (self.window, cx.weak_entity());
        cx.defer(move |cx| {
            let shown = window.update(cx, |_, window, cx| {
                this.update(cx, |this, cx| this.open_field(slot, window, cx))
            });
            if let Err(error) = shown.and_then(|shown| shown) {
                tracing::info!(target: TARGET, "a question is not shown, its window is closed: {error:#}");
            }
        });
    }

    fn open_field(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        let Some((form, question)) = self.shown_question(slot) else {
            return;
        };
        if question.kind.is_choice() {
            return;
        }
        let typed = form.values(question.id).first().cloned();
        let name = format!("entry-{}-answer", slot.event_id);
        let field = cx.new(|cx| {
            TextInput::new(name, &typed.unwrap_or_default(), window, cx).focused_once_seen()
        });
        cx.subscribe(&field, move |this, field, event, cx| {
            this.typed(slot, (&field, *event), cx);
        })
        .detach();
        self.fields.insert(slot, field);
        cx.notify();
    }

    pub(super) fn shown_question(&self, slot: Slot) -> Option<(&Form, &Question)> {
        let form = self.desk.form(slot)?;
        Some((form, form.question()?))
    }

    /// What is typed is the answer at once. Enter moves on from a number, or from none; in a text it does nothing.
    fn typed(
        &mut self,
        slot: Slot,
        (field, event): (&Entity<TextInput>, InputEvent),
        cx: &mut Context<Self>,
    ) {
        if self.fields.get(&slot) != Some(field) {
            return; // of a question no longer shown
        }
        match event {
            InputEvent::Changed => {
                let text = field.read(cx).text().to_owned();
                self.fill(slot, cx, |form, question| form.set(question, &text));
            }
            InputEvent::Submitted if self.number_stands(slot) => self.turn(slot, Turn::Next, cx),
            InputEvent::Submitted | InputEvent::Left => {}
        }
    }

    /// Whether a number question is shown, answered with a number or not at all.
    fn number_stands(&self, slot: Slot) -> bool {
        let shown = self.shown_question(slot);
        shown.is_some_and(|(form, question)| {
            question.kind == QuestionKind::Number && form.error_in(shared()).is_none()
        })
    }

    /// The fields of questionnaires that went go with them.
    pub(super) fn forget_fields(&mut self) {
        let desk = &self.desk;
        self.fields.retain(|slot, _| desk.form(*slot).is_some());
    }

    /// The field takes no letters while the answers are on their way.
    pub(super) fn lock_or_free_field(&self, slot: Slot, cx: &mut Context<Self>) {
        let works = !self.desk.is_busy(slot);
        if let Some(field) = self.fields.get(&slot) {
            field.update(cx, |field, cx| field.set_availability(works, cx));
        }
    }
}

/// What the questionnaires show, for the UI tests.
#[cfg(feature = "test-driver")]
impl EntryActions {
    pub(super) fn questions_told(
        &self,
        slot: Slot,
        name: &str,
        busy: crate::controls::Availability,
    ) -> serde_json::Value {
        let Some((form, question)) = self.shown_question(slot) else {
            return serde_json::Value::Null;
        };
        use super::questions_drawn::{question_words, step_words, title_words};
        let (step, total) = form.place();
        serde_json::json!({
            "asks": name, "title": title_words(name), "place": step_words(form), "asked": question_words(question),
            "busy": busy.is_enabled(), "intro": form.questionnaire().intro,
            "step": step, "total": total, "question": question.title, "required": question.is_required(),
            "kind": question.kind.as_str(), "options": question.options, "values": form.values(question.id),
            "ready": form.is_ready(), "error": form.error_in(shared()),
        })
    }
}
