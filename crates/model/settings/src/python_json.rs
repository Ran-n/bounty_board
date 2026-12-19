/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:04.061560
+ Revised: 	2026/12/20 00:11:09.049388
*/

//! JSON written as Python's `json.dumps(value, indent=2)` writes it, byte for byte: two-space indents, `": "`
//! between key and value, every character past ASCII escaped (`\u00f1`, surrogate pairs past the BMP), and
//! floats as Python's `repr` writes them (`41.15`, `1e-05`, `1e+16`), and a float setting JSON can't hold as its bare
//! literal (`NaN`, `Infinity`, `-Infinity`; see [`crate::python_floats`]).

use crate::python_floats::literal_for_null;
use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter};
use std::io;

/// `value` as Python's `json.dumps(value, indent=2)` writes it, in its own order (a struct's fields in the order
/// they are declared; a [`serde_json::Value`]'s objects keep the order they were filled in).
pub fn python_json<T: Serialize + ?Sized>(value: &T) -> String {
    let mut out = Vec::new();
    let mut writer = serde_json::Serializer::with_formatter(&mut out, PythonFormatter::default());
    value
        .serialize(&mut writer)
        .unwrap_or_else(|error| panic!("JSON into memory never fails: {error}"));
    String::from_utf8(out).unwrap_or_else(|error| panic!("the formatter writes ASCII: {error}"))
}

/// Python's float `repr`: the shortest digits that read back the same, in an exponent form below 1e-4 and from
/// 1e16 on, always with a point or an exponent.
pub fn python_float(value: f64) -> String {
    if !value.is_finite() {
        let name = if value.is_nan() { "NaN" } else { "Infinity" };
        return if value < 0.0 {
            format!("-{name}")
        } else {
            name.to_owned()
        };
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or_default();
    let (sign, mantissa) = mantissa
        .strip_prefix('-')
        .map_or(("", mantissa), |rest| ("-", rest));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let body = if !(-4..16).contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        format!("{first}{point}e{exp_sign}{:02}", exponent.unsigned_abs())
    } else if exponent >= 0 {
        let point = usize::try_from(exponent).unwrap_or_default() + 1;
        let whole = format!("{digits:0<point$}");
        let fraction = digits.get(point..).filter(|f| !f.is_empty()).unwrap_or("0");
        format!("{}.{fraction}", &whole[..point])
    } else {
        let zeros = "0".repeat(usize::try_from(-exponent - 1).unwrap_or_default());
        format!("0.{zeros}{digits}")
    };
    format!("{sign}{body}")
}

/// serde_json's pretty printer with Python's escapes and floats.
#[derive(Default)]
struct PythonFormatter(PrettyFormatter<'static>);

impl Formatter for PythonFormatter {
    /// `null`, or the literal of the float setting serde_json is writing as one.
    fn write_null<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(literal_for_null().unwrap_or("null").as_bytes())
    }

    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        writer.write_all(python_float(value).as_bytes())
    }

    fn write_string_fragment<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        for c in fragment.chars() {
            if (' '..='~').contains(&c) {
                writer.write_all(&[u8::try_from(c).unwrap_or(b'?')])?;
            } else {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    write!(writer, "\\u{unit:04x}")?;
                }
            }
        }
        Ok(())
    }

    fn begin_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.begin_array(writer)
    }

    fn end_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_array(writer)
    }

    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.0.begin_array_value(writer, first)
    }

    fn end_array_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_array_value(writer)
    }

    fn begin_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.begin_object(writer)
    }

    fn end_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_object(writer)
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.0.begin_object_key(writer, first)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.begin_object_value(writer)
    }

    fn end_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_object_value(writer)
    }
}
