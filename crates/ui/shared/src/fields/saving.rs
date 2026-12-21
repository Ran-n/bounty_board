/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:12.499734
+ Revised: 	2026/12/20 17:14:08.486689
*/

//! A field that saves what is typed when it is left or Enter is pressed. A value that is refused is kept on screen
//! with why under it, and is not saved.

use super::{InputEvent, TextField, TextInput};
use crate::settings::refusal_text;
use bounty_board_core::words::parse_bounded_int;
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::SettingsLocked;
use gpui::{App, AppContext, Context, Entity, Window};
use std::{fmt, rc::Rc};

/// Words made when they are drawn, so they follow the language.
#[derive(Clone)]
pub struct Wording(Rc<dyn Fn() -> String>);

impl Wording {
    pub fn new(words: impl Fn() -> String + 'static) -> Self {
        Self(Rc::new(words))
    }

    pub fn text(&self) -> String {
        (self.0)()
    }
}

/// A catalog key is words by itself.
impl From<&'static str> for Wording {
    fn from(key: &'static str) -> Self {
        Self::new(move || t(key))
    }
}

impl fmt::Debug for Wording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Wording({:?})", self.text())
    }
}

/// How saving a value went.
#[derive(Clone, Debug)]
pub enum Outcome {
    Saved,
    /// Not saved, and why.
    Refused(Wording),
    /// It takes a while (the vault, the network): [`SavingField::settle`] says how it went. Until then nothing else
    /// is saved, so every answer is about the one value on its way.
    UnderWay,
}

impl Outcome {
    /// A setting's change, as `settings::update` tells it.
    pub fn of(changed: Result<(), SettingsLocked>) -> Self {
        match changed {
            Ok(()) => Self::Saved,
            Err(refused) => Self::Refused(Wording::new(move || refusal_text(refused))),
        }
    }
}

type Save = Rc<dyn Fn(&str, &mut App) -> Outcome>;

/// Hears how a save went.
type Told = Box<dyn FnOnce(&Outcome, &mut App)>;

/// A value put in the field, and who is to hear how its save went.
struct Filled {
    value: String,
    told: Told,
}

/// The field, the value last saved and what is said under it.
pub struct SavingField {
    input: Entity<TextInput>,
    saved: String,
    /// The value on its way, until it is settled.
    trying: Option<String>,
    /// The field was left again meanwhile: what is in it then is looked at once the one on its way is settled.
    again: bool,
    filled: Option<Filled>,
    said: Option<Outcome>,
    save: Save,
}

impl SavingField {
    /// `input` holds the saved value; `save` is given what was typed as it is.
    pub fn new(
        input: Entity<TextInput>,
        save: impl Fn(&str, &mut App) -> Outcome + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&input, |field, _, event, cx| {
            if *event != InputEvent::Changed {
                field.commit(cx);
            } else if field.just_saved() {
                field.said = None; // what is in the field now is not
                cx.notify();
            }
        })
        .detach();
        Self {
            saved: input.read(cx).text().to_owned(),
            input,
            trying: None,
            again: false,
            filled: None,
            said: None,
            save: Rc::new(save),
        }
    }

    /// A field called `id` holding `value`.
    pub fn with_value(
        (id, value): (&'static str, &str),
        save: impl Fn(&str, &mut App) -> Outcome + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(id, value, window, cx));
        Self::new(input, save, cx)
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    /// Why what was typed isn't saved.
    pub fn error(&self) -> Option<String> {
        match &self.said {
            Some(Outcome::Refused(why)) => Some(why.text()),
            _ => None,
        }
    }

    /// Whether what was typed was saved just now.
    pub fn just_saved(&self) -> bool {
        matches!(self.said, Some(Outcome::Saved))
    }

    /// Put `value` in the field and save it as typing would (a detected chat, a picked country).
    pub fn fill(&mut self, value: &str, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_text(value, cx));
        self.commit(cx);
    }

    /// [`fill`](Self::fill), and tell `told` how saving this very value went: `Saved` or `Refused`, once it is known,
    /// however long that takes. It is told nothing when the value was typed over before its turn to be saved came.
    pub fn fill_then(
        &mut self,
        value: &str,
        told: impl FnOnce(&Outcome, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.input.update(cx, |input, cx| input.set_text(value, cx));
        self.filled = Some(Filled {
            value: self.input.read(cx).text().to_owned(),
            told: Box::new(told),
        });
        self.commit(cx);
    }

    /// `value` was settled: whoever put it in the field hears of it.
    fn tell(&mut self, value: &str, outcome: &Outcome, cx: &mut Context<Self>) {
        if let Some(filled) = self.filled.take_if(|filled| filled.value == value) {
            (filled.told)(outcome, cx);
        }
    }

    /// The saved value is another (the setting was changed elsewhere): show it, unless it is being typed over.
    pub fn saved_elsewhere(&mut self, value: &str, cx: &mut Context<Self>) {
        let untouched = self.input.read(cx).text() == self.saved;
        value.clone_into(&mut self.saved);
        if untouched {
            self.input.update(cx, |input, cx| input.set_text(value, cx));
        }
        cx.notify();
    }

    /// Save what is in the field, if it isn't what is saved; while another value is on its way, after that one.
    pub fn commit(&mut self, cx: &mut Context<Self>) {
        let typed = self.input.read(cx).text().to_owned();
        if self.trying.is_some() {
            self.again = true;
            return;
        }
        self.filled = self.filled.take().filter(|filled| filled.value == typed);
        if typed == self.saved {
            // A refused edit put back to the saved value: nothing is wrong any more.
            if self.error().is_some() {
                self.said = None;
                cx.notify();
            }
            self.tell(&typed, &Outcome::Saved, cx);
            return;
        }
        let save = Rc::clone(&self.save);
        let outcome = save(&typed, cx);
        self.trying = Some(typed);
        self.settle(outcome, cx);
    }

    /// Say how the save that was under way went. It is told of only while the field still holds the value it was for;
    /// what was typed and left since is saved next.
    pub fn settle(&mut self, outcome: Outcome, cx: &mut Context<Self>) {
        cx.notify();
        if matches!(outcome, Outcome::UnderWay) {
            self.said = Some(outcome);
            return;
        }
        let Some(tried) = self.trying.take() else {
            tracing::error!(target: "bounty_board::window", "an answer to a save that no field waits for: {outcome:?}");
            return;
        };
        let still_there = self.input.read(cx).text() == tried;
        self.tell(&tried, &outcome, cx);
        if matches!(outcome, Outcome::Saved) {
            self.saved = tried;
        }
        self.said = still_there.then_some(outcome);
        if std::mem::take(&mut self.again) && !still_there {
            self.commit(cx);
        } else {
            self.filled = None; // typed over before its turn
        }
    }

    /// [`settle`](Self::settle) for a field that is picked and never typed, whose value was not saved: it shows what is
    /// saved again, and why. What was picked since is saved next, as ever.
    pub fn put_back(&mut self, why: Wording, cx: &mut Context<Self>) {
        self.settle(Outcome::Refused(why), cx);
        if self.error().is_some() {
            let saved = self.saved.clone();
            self.input
                .update(cx, |input, cx| input.set_text(&saved, cx));
        }
    }

    /// The field as drawn, saying how the last save went; its view adds the label and the rest.
    pub fn field(&self) -> TextField {
        let field = TextField::new(&self.input);
        match &self.said {
            Some(Outcome::Refused(why)) => field.error(why.text()),
            Some(Outcome::Saved) => field.help(t("settings.saved")),
            Some(Outcome::UnderWay) | None => field,
        }
    }
}

/// Saves whole numbers from `low` to `high` with `save`, and refuses anything else, saying so.
pub fn whole_number(
    low: i64,
    high: i64,
    save: impl Fn(i64, &mut App) -> Outcome + 'static,
) -> impl Fn(&str, &mut App) -> Outcome + 'static {
    move |typed, cx| match parse_bounded_int(typed, low, high) {
        Some(number) => save(number, cx),
        None => Outcome::Refused(Wording::new(move || {
            t_with("settings.whole_number", &[("low", &low), ("high", &high)])
        })),
    }
}
