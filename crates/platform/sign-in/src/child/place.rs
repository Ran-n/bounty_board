/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.949115
+ Revised: 	2026/12/16 03:56:13.747385
*/

//! Where the TCG+ window goes: centred over the app on the monitor the app is on (else the primary one), shrunk to
//! fit that monitor and kept inside it.

use bounty_board_entries::Area;

/// The TCG+ window's size when the monitor has room for it.
pub const WINDOW_SIZE: (i32, i32) = (1000, 800);

fn holds(screen: &Area, x: i32, y: i32) -> bool {
    (screen.left..screen.left + screen.width).contains(&x)
        && (screen.top..screen.top + screen.height).contains(&y)
}

/// The window's area for `size`, over the app's window `over`, on one of `screens`.
pub fn place(size: (i32, i32), over: Option<Area>, screens: &[Area]) -> Area {
    let centre = over.map(|o| (o.left + o.width / 2, o.top + o.height / 2));
    let screen = centre
        .and_then(|(x, y)| screens.iter().find(|s| holds(s, x, y)))
        .or_else(|| screens.iter().find(|s| holds(s, 0, 0)))
        .or_else(|| screens.first());
    let Some(screen) = screen else {
        return Area::new(0, 0, size.0, size.1);
    };
    let (width, height) = (size.0.min(screen.width), size.1.min(screen.height));
    let (cx, cy) = centre.unwrap_or((
        screen.left + screen.width / 2,
        screen.top + screen.height / 2,
    ));
    let x = (cx - width / 2)
        .max(screen.left)
        .min(screen.left + screen.width - width);
    let y = (cy - height / 2)
        .max(screen.top)
        .min(screen.top + screen.height - height);
    Area::new(x, y, width, height)
}
