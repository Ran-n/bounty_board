/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.424550
+ Revised: 	2026/12/22 20:18:02.860072
*/

//! The ported Python tests of the licence (`tests/domain/test_licence.py`, `tests/application/test_licence.py`),
//! case by case, the goldens that hold the hand-ported rules to the Python app's output, and the tests of the
//! in-memory Clavren the crates above run against.

mod activating;
mod base64;
mod checker;
mod claims;
mod daily;
mod fakes;
mod goldens;
mod key;
mod offline;
mod python;
mod saved;
mod state;
mod tokens;
mod unlocked;
mod words;
