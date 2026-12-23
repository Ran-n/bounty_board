/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:22.687038
+ Revised: 	2026/12/20 17:50:20.452783
*/

//! An event's questionnaire as drawn, in place of its players' chips: TCG+'s intro, the question under its title with
//! Previous and Next when there are several, then Register and Back. Register works on any question once every required
//! one is answered.

use super::{
    EntryActions,
    entries::{Who, acts},
};
use crate::{
    Located,
    controls::{Availability, Button, Checkbox, Radio},
    fields::{TextField, TextInput},
    icons::Icon,
    style::{column, note, row},
};
use bounty_board_core::enlarged::Turn;
use bounty_board_entries::{Form, Question, QuestionKind};
use bounty_board_i18n::{shared, t, t_with};
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    div, px,
};
use std::rc::Rc;

/// Answer fields' widths: room for a sentence or two, and for a number.
const TEXT_WIDTH: f32 = 520.0;
const NUMBER_WIDTH: f32 = 160.0;

impl EntryActions {
    pub(super) fn questionnaire(&self, who: &Rc<Who>, cx: &Context<Self>) -> Div {
        let (works, id) = (self.works(who), who.slot.event_id);
        let drawn = column().w_full().gap_2();
        let Some((form, question)) = self.shown_question(who.slot) else {
            return drawn;
        };
        let title = div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(title_words(&who.name));
        let intro = form.questionnaire().intro.clone();
        let intro = (!intro.is_empty()).then(|| note(intro, cx));
        let step = step_words(form);
        let several = step.is_some();
        let step = step.map(|step| note(step, cx).located(format!("entry-{id}-step")));
        drawn
            .child(title)
            .children(intro)
            .children(step)
            .child(self.question(who, (form, question), cx))
            .children(several.then(|| Self::steps(who, form, works, cx)))
            .child(Self::send(who, form, works, cx))
    }

    /// Whether the questionnaire's controls work: not while the answers are on their way.
    fn works(&self, who: &Who) -> Availability {
        (!self.desk.is_busy(who.slot)).into()
    }

    /// The question under its title, whatever kind of answer it takes: as a field's own label a long one would wrap
    /// inside the box.
    fn question(&self, who: &Rc<Who>, shown: (&Form, &Question), cx: &Context<Self>) -> Div {
        let (form, question) = shown;
        let parts = match question.kind {
            QuestionKind::Text | QuestionKind::Number => {
                let field = self.fields.get(&who.slot);
                let field = field.map(|field| answer_field(field, form, question.kind));
                field.into_iter().collect()
            }
            QuestionKind::Single | QuestionKind::Multiple => {
                Self::options(who, shown, self.works(who), cx)
            }
        };
        column()
            .gap(px(4.0))
            .child(div().child(question_words(question)))
            .children(parts)
    }

    fn options(
        who: &Rc<Who>,
        (form, question): (&Form, &Question),
        works: Availability,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let given = form.values(question.id);
        let single = question.kind == QuestionKind::Single;
        let drawn = |(at, option): (usize, &String)| {
            let id = SharedString::from(format!("entry-{}-option-{at}", who.slot.event_id));
            let (on, label, chosen) = (given.contains(option), option.clone(), option.clone());
            if single {
                let pick = acts(who, cx, move |this, who, cx| {
                    this.pick(who.slot, &chosen, cx);
                });
                let radio = Radio::new(id, label, on).enabled(works);
                return radio.on_pick(pick).into_any_element();
            }
            let tick = acts(who, cx, move |this, who, cx| {
                this.tick(who.slot, &chosen, cx);
            });
            let tick_box = Checkbox::new(id, label, on).enabled(works);
            tick_box.on_change(tick).into_any_element()
        };
        // Each as wide as its words, so a click beside them picks nothing.
        let narrow = |option| div().flex().child(option).into_any_element();
        let options = question.options.iter().enumerate().map(drawn);
        options.map(narrow).collect()
    }

    /// Previous and Next, each dimmed where there is no question that way.
    fn steps(who: &Rc<Who>, form: &Form, works: Availability, cx: &Context<Self>) -> Div {
        let step = |turn: Turn| {
            let (name, icon, none) = match turn {
                Turn::Previous => ("previous", Icon::ChevronLeft, form.at_first()),
                Turn::Next => ("next", Icon::ChevronRight, form.at_last()),
            };
            let words = t(&format!("entry.questionnaire_{name}"));
            Button::new(format!("entry-{}-{name}", who.slot.event_id), words)
                .quiet()
                .icon(icon)
                .enabled(works.is_enabled() && !none)
                .on_click(acts(who, cx, move |this, who, cx| {
                    this.turn(who.slot, turn, cx);
                }))
        };
        row()
            .flex_wrap()
            .gap(px(6.0))
            .child(step(Turn::Previous))
            .child(step(Turn::Next))
    }

    fn send(who: &Rc<Who>, form: &Form, works: Availability, cx: &Context<Self>) -> Div {
        let (id, ready) = (who.slot.event_id, form.is_ready());
        let words = t("entry.questionnaire_submit");
        let submit = Button::new(format!("entry-{id}-register"), words)
            .primary()
            .icon(Icon::HowToReg)
            .enabled(ready)
            .busy(!works.is_enabled())
            .on_click(acts(who, cx, Self::submit));
        let submit = if ready {
            submit
        } else {
            submit.tooltip(t("entry.questionnaire_required_tip"))
        };
        let back = Button::new(format!("entry-{id}-back"), t("entry.questionnaire_back"))
            .quiet()
            .enabled(works)
            .on_click(acts(who, cx, |this, who, cx| this.back(who.slot, cx)));
        row().flex_wrap().gap(px(6.0)).child(submit).child(back)
    }
}

/// Over the questions: whom they are asked for.
pub(super) fn title_words(name: &str) -> String {
    t_with("entry.questionnaire_title", &[("name", &name)])
}

/// Which of how many questions is shown; nothing when there is one.
pub(super) fn step_words(form: &Form) -> Option<String> {
    let (n, total) = form.place();
    let words = || t_with("entry.questionnaire_step", &[("n", &n), ("total", &total)]);
    (total > 1).then(words)
}

/// The question, marked when it must be answered.
pub(super) fn question_words(question: &Question) -> String {
    if question.is_required() {
        format!("{} *", question.title)
    } else {
        question.title.clone()
    }
}

fn answer_field(field: &Entity<TextInput>, form: &Form, kind: QuestionKind) -> AnyElement {
    let field = TextField::new(field);
    if kind == QuestionKind::Text {
        let place = div().w_full().max_w(px(TEXT_WIDTH));
        return place.child(field).into_any_element();
    }
    let field = field.width(NUMBER_WIDTH);
    let field = match form.error_in(shared()) {
        Some(error) => field.error(error),
        None => field,
    };
    field.into_any_element()
}
