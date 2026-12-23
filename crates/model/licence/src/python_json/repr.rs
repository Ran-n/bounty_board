/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:55:22.287326
+ Revised: 	2026/12/20 01:11:17.860684
*/

//! The tree `json.loads` gave, for Python's `str()` and `repr()` of it: `None`, `True`, `1.5`, `inf`, `[1, 'a']`,
//! `{'a': None}`.

use super::Json;
use bounty_board_core::python::repr::{Pythonic, Text, View};
use std::borrow::Cow;

impl<'a> Pythonic<'a> for &'a Json {
    fn view(self) -> View<'a, Self> {
        match self {
            Json::Null => View::Nothing,
            Json::Bool(flag) => View::Bool(*flag),
            Json::Int(digits) => View::Int(Cow::Borrowed(digits)),
            Json::Float(number) => View::Float(*number),
            Json::Text(units) => View::Text(Text::Units(units)),
            Json::List(items) => View::List(items.iter().collect()),
            Json::Object(fields) => View::Object(
                fields
                    .iter()
                    .map(|(name, item)| (Text::Units(name), item))
                    .collect(),
            ),
        }
    }
}
