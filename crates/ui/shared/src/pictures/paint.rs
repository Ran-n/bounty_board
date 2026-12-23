/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 08:33:31.377019
+ Revised: 	2026/12/21 09:00:31.876742
*/

//! A read picture painted so that it lands on the same pixels in every frame and every run.
//!
//! gpui keeps every picture in one atlas, side by side with nothing between them, and samples it with a linear filter.
//! A picture drawn larger than it is reads, at its outermost pixels, a little of whatever lies next to it in the atlas,
//! and that depends on which pictures were read before and in what order: the same page then showed its pictures'
//! edges in other colours from run to run. Here the picture is drawn where gpui would, and the pixels that would read
//! past it are clipped away, so every pixel shown comes from the picture alone.

use gpui::{
    Bounds, ContentMask, Corners, DevicePixels, IntoElement, ObjectFit, Pixels, RenderImage, Size,
    Styled, Window, canvas, point, px, size,
};
use std::sync::Arc;

const TARGET: &str = "bounty_board::window";

/// `image` fitted in all the room it is given, `fit` deciding how, its corners `round` pixels round.
pub(crate) fn painted(image: Arc<RenderImage>, fit: ObjectFit, round: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |room, (), window, _| paint(room, (&image, fit), round, window),
    )
    .size_full()
}

fn paint(
    room: Bounds<Pixels>,
    (image, fit): (&Arc<RenderImage>, ObjectFit),
    round: f32,
    window: &mut Window,
) {
    let texels = image.size(0);
    if texels.width.0 <= 0 || texels.height.0 <= 0 {
        return; // nothing to draw; gpui refused to read it, and said so where it was read
    }
    let fitted = fit.get_bounds(room, texels);
    let (kept, cut) = read_alone(fitted, texels, window.scale_factor());
    let round = rounded_after_cut(round, cut);
    let corners = Corners::all(px(round)).clamp_radii_for_quad_size(fitted.size);
    window.with_content_mask(Some(ContentMask { bounds: kept }), |window| {
        if let Err(error) = window.paint_image(fitted, corners, Arc::clone(image), 0, false) {
            tracing::error!(target: TARGET, "a picture can't be drawn: {error:#}");
        }
    });
}

/// The part of a picture drawn at `fitted` whose pixels read only its own `texels`, on a screen of `scale` pixels to a
/// point. gpui draws it from the whole pixel at or before its start, as many whole pixels long as it is (rounded up);
/// a pixel reads the texels within half a texel of its middle, so the outermost `(stretch - 1) / 2` pixels of each
/// side, rounded up, read past it when it is stretched. With how much was cut from a side, at most, in points.
pub(crate) fn read_alone(
    fitted: Bounds<Pixels>,
    texels: Size<DevicePixels>,
    scale: f32,
) -> (Bounds<Pixels>, f32) {
    let along = |start: Pixels, length: Pixels, texels: i32| {
        let start = (f32::from(start) * scale).floor();
        let length = (f32::from(length) * scale).ceil();
        let stretch = length / texels as f32;
        let past = ((stretch - 1.0) / 2.0).max(0.0).ceil();
        let kept = (length - 2.0 * past).max(0.0);
        (px((start + past) / scale), px(kept / scale), past / scale)
    };
    let (x, width, across) = along(fitted.origin.x, fitted.size.width, texels.width.0);
    let (y, height, down) = along(fitted.origin.y, fitted.size.height, texels.height.0);
    let kept = Bounds {
        origin: point(x, y),
        size: size(width, height),
    };
    (kept, across.max(down))
}

/// How round the corners of a picture are drawn so that, `cut` points cut from each side, they still look `round`
/// points round. gpui rounds the whole picture and the cut takes a corner's curve away: drawn rounder, the curve left
/// goes as deep into the corner (along its diagonal) as one of `round` points would.
pub(crate) fn rounded_after_cut(round: f32, cut: f32) -> f32 {
    if round <= 0.0 || cut <= 0.0 {
        return round;
    }
    round + cut * (2.0 + std::f32::consts::SQRT_2)
}

#[cfg(test)]
mod tests {
    use super::{read_alone, rounded_after_cut};
    use gpui::{Bounds, DevicePixels, Pixels, Size, point, px, size};

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        }
    }

    fn texels(width: i32, height: i32) -> Size<DevicePixels> {
        size(DevicePixels(width), DevicePixels(height))
    }

    /// The products page: a picture 240 texels wide drawn from x = 120.4, 399.2 wide, lost its pixels at x = 120 and
    /// x = 519 to what lay beside it.
    #[test]
    fn regression_the_products_picture_keeps_its_edge_columns_out() {
        let kept = read_alone(bounds(120.4, 10.0, 399.2, 240.0), texels(240, 240), 1.0);
        assert_eq!(kept, (bounds(121.0, 10.0, 398.0, 240.0), 1.0));
    }

    #[test]
    fn unit_a_picture_not_stretched_is_kept_whole_on_whole_pixels() {
        let kept = read_alone(bounds(10.6, 3.2, 50.0, 20.0), texels(100, 40), 1.0);
        assert_eq!(kept, (bounds(10.0, 3.0, 50.0, 20.0), 0.0));
    }

    #[test]
    fn unit_the_more_it_is_stretched_the_more_pixels_are_left_out() {
        let kept = read_alone(bounds(0.0, 0.0, 240.0, 24.0), texels(24, 24), 1.0);
        assert_eq!(
            kept,
            (bounds(5.0, 0.0, 230.0, 24.0), 5.0),
            "ten times as wide"
        );
    }

    #[test]
    fn unit_on_a_screen_of_two_pixels_a_point_the_pixels_are_counted_there() {
        let kept = read_alone(bounds(1.25, 0.0, 60.0, 30.0), texels(40, 60), 2.0);
        assert_eq!(kept, (bounds(1.5, 0.0, 59.0, 30.0), 0.5));
    }

    /// Along its diagonal, a corner's curve goes `round * (√2 - 1)` deep into it; cut, it must go as deep.
    #[test]
    fn unit_a_cut_corner_is_drawn_rounder_and_as_deep_as_before() {
        let depth = |round: f32, cut: f32| (round - cut) * std::f32::consts::SQRT_2 - round;
        let drawn = rounded_after_cut(8.0, 3.0);
        assert!(
            (depth(drawn, 3.0) - depth(8.0, 0.0)).abs() < 1e-4,
            "{drawn}"
        );
        assert_eq!(rounded_after_cut(8.0, 0.0), 8.0, "nothing cut");
        assert_eq!(rounded_after_cut(0.0, 3.0), 0.0, "square stays square");
    }
}
