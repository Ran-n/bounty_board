/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:03.514062
+ Revised: 	2026/12/20 02:48:22.620877
*/

//! Colours and the arithmetic the themes need: blending, WCAG contrast, and nudging a colour until it reads.

/// An opaque sRGB colour, `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

/// How much of an accent or status colour goes into its tint over a surface.
pub const SOFT: f64 = 0.22;
/// WCAG AA contrast that tinted badge text is pushed to.
pub const READABLE: f64 = 4.5;

pub const WHITE: Color = Color(0xff_ff_ff);
pub const BLACK: Color = Color(0x00_00_00);

impl Color {
    fn channels(self) -> [u8; 3] {
        let [_, r, g, b] = self.0.to_be_bytes();
        [r, g, b]
    }

    fn from_channels([r, g, b]: [u8; 3]) -> Self {
        Self(u32::from_be_bytes([0, r, g, b]))
    }

    /// `#rrggbb`, as the Python app writes colours.
    pub fn hex(self) -> String {
        format!("#{:06x}", self.0)
    }
}

impl From<Color> for gpui::Hsla {
    fn from(color: Color) -> Self {
        gpui::rgb(color.0).into()
    }
}

/// So a palette's colour fills an element as it is.
impl From<Color> for gpui::Fill {
    fn from(color: Color) -> Self {
        gpui::Hsla::from(color).into()
    }
}

/// `amount` of `color` blended into `other` (1 is all `color`), rounded as Python's `round` does.
pub fn mix(color: Color, other: Color, amount: f64) -> Color {
    let (a, b) = (color.channels(), other.channels());
    let blend = |x: u8, y: u8| {
        let value = (f64::from(x) * amount + f64::from(y) * (1.0 - amount)).round_ties_even();
        // Both inputs are 0..=255 and `amount` is 0..=1, so the blend is too.
        value.clamp(0.0, 255.0) as u8
    };
    Color::from_channels([blend(a[0], b[0]), blend(a[1], b[1]), blend(a[2], b[2])])
}

fn luminance(color: Color) -> f64 {
    let channel = |c: u8| {
        let v = f64::from(c) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b] = color.channels();
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// WCAG contrast ratio between two colours (1 to 21).
pub fn contrast(a: Color, b: Color) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    let (high, low) = if x >= y { (x, y) } else { (y, x) };
    (high + 0.05) / (low + 0.05)
}

/// `color`, blended step by step toward `toward` until it reaches `ratio` against `on`.
pub fn readable(color: Color, on: Color, toward: Color, ratio: f64) -> Color {
    (0..=10)
        .map(|step| mix(toward, color, f64::from(step) / 10.0))
        .find(|candidate| contrast(*candidate, on) >= ratio)
        .unwrap_or(toward)
}
