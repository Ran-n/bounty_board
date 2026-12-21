/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:18.105584
+ Revised: 	2026/12/20 15:58:18.105584
*/

//! A field of the tab that holds one setting: it saves itself, and shows what is saved again each time the tab opens.

use bounty_board_settings::{Settings, SettingsRepository};
use bounty_board_ui_shared::{
    fields::{Outcome, SavingField, TextField, TextInput, whole_number},
    settings::update,
};
use gpui::{App, AppContext, Context, Entity, Window};
use std::{ops::RangeInclusive, rc::Rc, sync::Arc};

type Read = Rc<dyn Fn(&Settings) -> String>;
type Save = Rc<dyn Fn(&str, &mut App) -> Outcome>;

/// A setting that is text: how it is read, and how what was typed is written.
pub(crate) struct Text {
    pub id: &'static str,
    pub read: fn(&Settings) -> String,
    pub write: fn(&mut Settings, &str),
}

/// A setting that is a whole number in a range.
pub(crate) struct Number {
    pub id: &'static str,
    pub range: RangeInclusive<i64>,
    pub read: fn(&Settings) -> i64,
    pub write: fn(&mut Settings, i64),
}

pub(crate) struct Kept {
    settings: Arc<dyn SettingsRepository>,
    input: Entity<TextInput>,
    field: Entity<SavingField>,
    read: Read,
    save: Save,
}

impl Kept {
    pub fn text<V>(
        of: Text,
        settings: &Arc<dyn SettingsRepository>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let (read, write, saved) = (of.read, of.write, Arc::clone(settings));
        let save = move |typed: &str, _: &mut App| {
            Outcome::of(update(&*saved, |settings| write(settings, typed)))
        };
        Self::new((of.id, Rc::new(read), Rc::new(save)), settings, window, cx)
    }

    pub fn number<V>(
        of: Number,
        settings: &Arc<dyn SettingsRepository>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let (read, write, saved) = (of.read, of.write, Arc::clone(settings));
        let save = move |number, _: &mut App| {
            Outcome::of(update(&*saved, |settings| write(settings, number)))
        };
        let read = move |settings: &Settings| read(settings).to_string();
        let save = whole_number(*of.range.start(), *of.range.end(), save);
        Self::new((of.id, Rc::new(read), Rc::new(save)), settings, window, cx)
    }

    fn new<V>(
        (id, read, save): (&'static str, Read, Save),
        settings: &Arc<dyn SettingsRepository>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let value = read(&settings.current());
        let input = cx.new(|cx| TextInput::new(id, &value, window, cx));
        let field = saving(&input, &save, cx);
        Self {
            settings: Arc::clone(settings),
            input,
            field,
            read,
            save,
        }
    }

    /// What is saved, and nothing said of an earlier try.
    pub fn show_saved<V>(&mut self, cx: &mut Context<V>) {
        let value = (self.read)(&self.settings.current());
        self.input
            .update(cx, |input, cx| input.set_text(&value, cx));
        self.field = saving(&self.input, &self.save, cx);
    }

    /// The field as drawn; its section adds the label.
    pub fn drawn(&self, cx: &App) -> TextField {
        self.field.read(cx).field()
    }

    pub fn field(&self) -> &Entity<SavingField> {
        &self.field
    }
}

fn saving<V>(input: &Entity<TextInput>, save: &Save, cx: &mut Context<V>) -> Entity<SavingField> {
    let (input, save) = (input.clone(), Rc::clone(save));
    cx.new(|cx| SavingField::new(input, move |typed, cx| save(typed, cx), cx))
}
