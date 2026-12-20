/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.943773
+ Revised: 	2026/12/20 01:08:00.943773
*/

//! Python's own forms of values, where Rust's differ and the result would show or be stored: `repr()` and `str()`
//! ([`repr`]), `int()` and `float()` of a text ([`numbers`]) and of any JSON value ([`values`]), and `json.loads`
//! with the words of everything it refuses ([`json`]). The answers of TCG+, Nominatim and the forges, and the files
//! the 0.x app wrote, are read and worded with them as the Python app read and worded them.
//!
//! Python 3.12's rules, held to it by the goldens of the crates that read through this module.

pub mod json;
mod json_error;
mod json_scan;
pub mod numbers;
mod printable;
pub mod repr;
mod unreadable;
pub mod values;
