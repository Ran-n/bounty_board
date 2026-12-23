/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:26:08.840760
+ Revised: 	2026/12/15 14:29:26.826869
*/

//! A window width or height as `settings.json` holds it: a whole number or a float, written back as it came.

use crate::python_floats::{float_of_marker, write_float};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{self, MapAccess, Visitor},
};
use std::fmt;

/// A window width or height, written back the way it came: a whole number (`1180`, the defaults and a file that
/// held one) or a float (`1400.0`, what the window sets), as the Python app kept whatever it was given.
#[derive(Debug, Clone, Copy)]
pub struct WindowSize {
    pixels: f64,
    form: Form,
}

/// How a [`WindowSize`] is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Whole,
    Float,
}

impl WindowSize {
    /// A size given as a whole number.
    pub fn whole(pixels: i32) -> Self {
        Self {
            pixels: f64::from(pixels),
            form: Form::Whole,
        }
    }

    pub const fn pixels(self) -> f64 {
        self.pixels
    }
}

/// A size the window set: a float.
impl From<f64> for WindowSize {
    fn from(pixels: f64) -> Self {
        Self {
            pixels,
            form: Form::Float,
        }
    }
}

/// Equal sizes are equal however they are written, as in Python (`1180 == 1180.0`).
impl PartialEq for WindowSize {
    fn eq(&self, other: &Self) -> bool {
        self.pixels.total_cmp(&other.pixels).is_eq()
    }
}

impl Serialize for WindowSize {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match i64_of(self.pixels).filter(|_| self.form == Form::Whole) {
            Some(whole) => serializer.serialize_i64(whole),
            None => write_float(self.pixels, serializer),
        }
    }
}

/// `value` as an `i64` when it is a whole number every `f64` near it can tell apart.
fn i64_of(value: f64) -> Option<i64> {
    const LARGEST_EXACT: f64 = 9_007_199_254_740_992.0; // 2^53: every whole number up to it is exact
    let exact = value.fract() == 0.0 && value.abs() <= LARGEST_EXACT;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "whole and within 2^53, checked just above"
    )]
    exact.then_some(value as i64)
}

impl<'de> Deserialize<'de> for WindowSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(SizeVisitor)
    }
}

/// Reads a JSON number, noting whether it was written as a whole number.
struct SizeVisitor;

impl<'de> Visitor<'de> for SizeVisitor {
    type Value = WindowSize;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a number")
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a window size is far below 2^53"
    )]
    fn visit_i64<E: de::Error>(self, value: i64) -> Result<WindowSize, E> {
        Ok(WindowSize {
            pixels: value as f64,
            form: Form::Whole,
        })
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a window size is far below 2^53"
    )]
    fn visit_u64<E: de::Error>(self, value: u64) -> Result<WindowSize, E> {
        Ok(WindowSize {
            pixels: value as f64,
            form: Form::Whole,
        })
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<WindowSize, E> {
        Ok(WindowSize::from(value))
    }

    /// `NaN`, `Infinity` or `-Infinity`, as the file held it (a float).
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<WindowSize, A::Error> {
        float_of_marker(map).map(WindowSize::from)
    }
}
