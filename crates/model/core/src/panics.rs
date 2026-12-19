/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:44:40.489516
+ Revised: 	2026/12/15 13:44:40.489516
*/

//! What a caught panic said: a bug caught where it happened (a fan-out item, a settings write, a listener) is
//! logged or reported with its own words.

use std::any::Any;

/// What a panic said ("a panic" when it said it with something other than text).
pub fn panic_text(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("a panic")
}
