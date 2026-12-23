/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.397634
+ Revised: 	2026/12/22 14:28:51.579787
*/

//! What the window answered about itself.

use serde_json::Value;
use std::fmt;

/// One answer to `state`.
#[derive(Clone)]
pub struct State(Value);

/// A rectangle in the window, in pixels from its inside's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Place {
    pub fn centre(self) -> (f64, f64) {
        (self.left + self.width / 2.0, self.top + self.height / 2.0)
    }

    /// Whether `point` is inside, its edges included.
    pub fn contains(self, (x, y): (f64, f64)) -> bool {
        let across = self.left <= x && x <= self.left + self.width;
        across && self.top <= y && y <= self.top + self.height
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

impl State {
    /// Fails when two elements of the frame carry one name: a click would go to either.
    pub(super) fn new(answer: Value) -> Self {
        let repeated = answer["drawn"]["repeated"].as_array();
        assert!(
            repeated.is_some_and(Vec::is_empty),
            "names of more than one element: {repeated:?}"
        );
        Self(answer)
    }

    /// How many frames were drawn.
    pub fn frame(&self) -> u64 {
        self.0["drawn"]["frame"].as_u64().unwrap_or(0)
    }

    /// What the page says of itself ([`crate::driver::Inspect`]).
    pub fn page(&self) -> &Value {
        &self.0["page"]
    }

    /// The messages on screen, the newest last: whether it is a failure, and its words.
    pub fn messages(&self) -> Vec<(bool, &str)> {
        let messages = self.0["messages"].as_array().into_iter().flatten();
        let told = |message: &'_ Value| message[0] == "Failure";
        messages
            .map(|message| (told(message), message[1].as_str().unwrap_or_default()))
            .collect()
    }

    /// What the window put on its own clipboard last, or the test did.
    pub fn clipboard(&self) -> Option<&str> {
        self.0["given"]["clipboard"].as_str()
    }

    /// The links the window handed to the system's browser, in order.
    pub fn links(&self) -> Vec<&str> {
        self.given("links")
    }

    /// The name each file dialog opened with, in order.
    pub fn offered(&self) -> Vec<&str> {
        self.given("offered")
    }

    /// What the picture called `name` is drawn from (a file or an address) and what it is said to show.
    pub fn picture(&self, name: &str) -> Option<(&str, &str)> {
        let picture = self.0["drawn"]["pictures"].get(name)?;
        Some((picture["source"].as_str()?, picture["label"].as_str()?))
    }

    /// The names of the pictures still being read, which nothing or a quiet mark is drawn for.
    pub fn unread_pictures(&self) -> Vec<&str> {
        let pictures = self.0["drawn"]["pictures"].as_object();
        let unread = pictures
            .into_iter()
            .flatten()
            .filter(|(_, picture)| picture["read"] == false);
        unread.map(|(name, _)| name.as_str()).collect()
    }

    /// The words on the button `name`, as the last frame drew it.
    pub fn label(&self, name: &str) -> Option<&str> {
        self.0["drawn"]["labels"].get(name)?.as_str()
    }

    /// What the text field `name` showed in the last frame, an input method's composition under way included.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.0["drawn"]["texts"].get(name)?.as_str()
    }

    /// What an input method was composing in the text field `name` in the last frame; `None` when nothing.
    pub fn composing(&self, name: &str) -> Option<&str> {
        self.0["drawn"]["composing"].get(name)?.as_str()
    }

    /// What was selected in the text field `name` in the last frame; `None` when nothing.
    pub fn selection(&self, name: &str) -> Option<&str> {
        self.0["drawn"]["selections"].get(name)?.as_str()
    }

    /// The names of the controls drawn as the one picked, such as the rail's open tab.
    pub fn selected(&self) -> Vec<&str> {
        let selected = self.0["drawn"]["selected"].as_array().into_iter().flatten();
        selected.filter_map(Value::as_str).collect()
    }

    /// The words of the hints on screen: one, at most, is the pointer's.
    pub fn hints(&self) -> Vec<&str> {
        let hints = self.0["drawn"]["hints"].as_array().into_iter().flatten();
        hints.filter_map(Value::as_str).collect()
    }

    fn given(&self, what: &str) -> Vec<&str> {
        let given = self.0["given"][what].as_array().into_iter().flatten();
        given.filter_map(Value::as_str).collect()
    }

    /// The window's inside as the frame was drawn, as width and height.
    pub fn size(&self) -> [f64; 2] {
        [0, 1].map(|side| self.0["drawn"]["size"][side].as_f64().unwrap_or(0.0))
    }

    /// The names of the elements drawn, whether in sight or scrolled out of it.
    pub fn names(&self) -> Vec<&str> {
        let elements = self.0["drawn"]["elements"].as_object();
        elements.map_or_else(Vec::new, |all| all.keys().map(String::as_str).collect())
    }

    /// Where the element called `name` is, the parts out of sight included; `None` when it isn't drawn.
    pub fn whole(&self, name: &str) -> Option<Place> {
        self.place(name, "whole")
    }

    /// The part of it in sight; `None` when it isn't drawn or is scrolled away.
    pub fn visible(&self, name: &str) -> Option<Place> {
        self.place(name, "visible")
            .filter(|place| !place.is_empty())
    }

    fn place(&self, name: &str, part: &str) -> Option<Place> {
        let place = self.0["drawn"]["elements"].get(name)?.get(part)?;
        let side = |index: usize| place[index].as_f64();
        Some(Place {
            left: side(0)?,
            top: side(1)?,
            width: side(2)?,
            height: side(3)?,
        })
    }
}

/// For a failed test: what the page says, and the names in sight and out of it.
impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.names().into_iter();
        let (seen, unseen): (Vec<_>, Vec<_>) = names.partition(|name| self.visible(name).is_some());
        write!(
            f,
            "frame {}, {:?}, page {}, messages {}, given {}\nin sight: {seen:?}\nout of sight: {unseen:?}",
            self.frame(),
            self.size(),
            self.page(),
            self.0["messages"],
            self.0["given"]
        )
    }
}
