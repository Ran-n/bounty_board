/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:49:21.664329
+ Revised: 	2026/12/23 17:04:53.360491
*/

//! The basemap's tiles as the tab draws them: asked of the tile source off the window's thread, a few at a time,
//! and kept decoded for gpui. A tile that fails to load is asked again after [`FAILED_FOR`], or once the palette changes
//! (the Python app rebuilt its map then); the first failure logs one warning and shows a note ([`TileOutage`]), until
//! every tile in sight is drawn.

use crate::{MapTab, stage::told};
use bounty_board_map::{Tile, TileError, TileKey, TileOutage, TileSource};
use bounty_board_ui_shared::{
    Palette,
    background::{self, Gate, Job},
};
use gpui::{Context, RenderImage};
use image::{Frame, RgbaImage};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    convert::Infallible,
    sync::Arc,
    time::{Duration, Instant},
};

/// The thread every tile is read on.
const TILE_THREAD: &str = "bounty-board-tiles";
/// Tiles read at once.
const AT_ONCE: usize = 6;
/// Tiles kept decoded; the oldest not in sight go first.
const KEPT: usize = 400;
/// How long a tile that failed isn't asked for again.
const FAILED_FOR: Duration = Duration::from_secs(60);

/// A decoded tile, ready to draw.
pub(crate) type Drawn = Arc<RenderImage>;

pub(crate) struct Tiles {
    source: Arc<dyn TileSource>,
    gate: Gate,
    drawn: HashMap<TileKey, Drawn>,
    /// In the order they came, for letting the oldest go.
    order: VecDeque<TileKey>,
    asked: HashSet<TileKey>,
    /// When each last failed.
    failed: HashMap<TileKey, Instant>,
    /// The tiles in sight at the last ask.
    wanted: HashSet<TileKey>,
    outage: TileOutage,
    /// Whether a look at the failed ones is planned.
    retrying: bool,
    /// The palette the failures are of.
    palette: Option<Palette>,
}

impl Tiles {
    pub(crate) fn new(source: Arc<dyn TileSource>) -> Self {
        Self {
            source,
            gate: Gate::new(AT_ONCE),
            drawn: HashMap::new(),
            order: VecDeque::new(),
            asked: HashSet::new(),
            failed: HashMap::new(),
            wanted: HashSet::new(),
            outage: TileOutage::default(),
            retrying: false,
            palette: None,
        }
    }

    pub(crate) fn drawn(&self, key: &TileKey) -> Option<&Drawn> {
        self.drawn.get(key)
    }

    /// Whether any of `keys` is neither drawn, asked for nor failed a short while ago.
    pub(crate) fn lacks(&self, keys: impl IntoIterator<Item = TileKey>) -> bool {
        keys.into_iter().any(|key| {
            !self.drawn.contains_key(&key)
                && !self.asked.contains(&key)
                && self
                    .failed
                    .get(&key)
                    .is_none_or(|at| at.elapsed() >= FAILED_FOR)
        })
    }

    /// How many tiles are on their way.
    #[cfg(feature = "test-driver")]
    pub(crate) fn pending(&self) -> usize {
        self.asked.len()
    }

    /// How many failed since the palette last changed.
    #[cfg(feature = "test-driver")]
    pub(crate) fn failures(&self) -> usize {
        self.failed.len()
    }

    /// Whether tiles fail to load: the note is shown then.
    pub(crate) fn down(&self) -> bool {
        self.outage.is_down()
    }

    /// The palette is now `palette`: a new one tries the failed tiles again, as the Python app's rebuilt map did.
    pub(crate) fn palette_is(&mut self, palette: Palette) {
        if self.palette.is_some_and(|known| known != palette) {
            self.failed.clear();
            self.outage.reset();
        }
        self.palette = Some(palette);
    }

    /// Whether the palette is another than the failures are of.
    pub(crate) fn palette_changed(&self, palette: Palette) -> bool {
        self.palette != Some(palette)
    }

    /// Whether the tiles in sight are others than at the last ask.
    pub(crate) fn sees_others(&self, keys: impl IntoIterator<Item = TileKey>) -> bool {
        keys.into_iter().collect::<HashSet<_>>() != self.wanted
    }

    /// The tiles are back once every one in sight is drawn.
    fn note_recovery(&self) {
        if self.wanted.iter().all(|key| self.drawn.contains_key(key)) {
            self.outage.reset();
        }
    }

    /// Reads those of `keys`, the tiles in sight now, that aren't there yet.
    pub(crate) fn ask(&mut self, keys: Vec<TileKey>, cx: &mut Context<MapTab>) {
        self.wanted = keys.iter().copied().collect();
        let blank = self.wanted.iter().any(|key| self.failed.contains_key(key));
        if blank {
            self.outage.failed(); // it failed while out of sight
        }
        if self.down() {
            self.note_recovery();
            cx.notify();
        }
        let missing: Vec<TileKey> = keys.into_iter().filter(|key| self.lacks([*key])).collect();
        for key in missing {
            self.asked.insert(key);
            let source = Arc::clone(&self.source);
            let job = Job::new(TILE_THREAD).gate(&self.gate);
            // The work never fails as the jobs count it: a tile's failure is the outage's to tell, once.
            let work = move || Ok::<_, Infallible>(source.tile(key).map(|tile| decoded(&tile)));
            background::run(job, cx, work, move |tab: &mut MapTab, read, cx| {
                let read = read.unwrap_or_else(|bug| {
                    Err(TileError::Undecodable(bug.text(|never| match *never {})))
                });
                tab.tiles.arrived(key, read, cx);
                cx.notify();
            });
        }
    }

    pub(crate) fn arrived(
        &mut self,
        key: TileKey,
        read: Result<Option<Drawn>, TileError>,
        cx: &mut Context<MapTab>,
    ) {
        self.asked.remove(&key);
        match read {
            Ok(Some(drawn)) => self.keep(key, drawn, cx),
            Ok(None) => self.failed(
                key,
                &TileError::Undecodable(format!("tile {key} has no pixels")),
            ),
            Err(error) => self.failed(key, &error),
        }
        if !self.failed.is_empty() {
            self.retry_later(cx);
        }
    }

    /// Draws the map again once the failed tiles may be asked for again: nothing else would on a window left alone.
    fn retry_later(&mut self, cx: &mut Context<MapTab>) {
        if std::mem::replace(&mut self.retrying, true) {
            return;
        }
        cx.spawn(async move |tab, cx| {
            cx.background_executor().timer(FAILED_FOR).await;
            told(tab.update(cx, |tab, cx| {
                let tiles = &mut tab.tiles;
                tiles.retrying = false;
                tiles.failed.retain(|key, _| tiles.wanted.contains(key));
                if !tiles.failed.is_empty() {
                    tiles.retry_later(cx);
                    cx.notify();
                }
            }));
        })
        .detach();
    }

    fn failed(&mut self, key: TileKey, error: &TileError) {
        tracing::debug!(target: crate::TARGET, "tile {key} not drawn: {error}");
        self.failed.insert(key, Instant::now());
        if self.wanted.contains(&key) {
            self.outage.failed(); // one left behind by a pan says nothing of the map in sight
        }
    }

    fn keep(&mut self, key: TileKey, drawn: Drawn, cx: &mut Context<MapTab>) {
        self.failed.remove(&key);
        self.drawn.insert(key, drawn);
        self.note_recovery();
        self.order.push_back(key);
        while self.drawn.len() > KEPT {
            let Some(oldest) = self.order.iter().position(|key| !self.wanted.contains(key)) else {
                return;
            };
            if let Some(gone) = self
                .order
                .remove(oldest)
                .and_then(|key| self.drawn.remove(&key))
            {
                cx.drop_image(gone, None);
            }
        }
    }
}

/// How many pixels of its own edge a drawn tile has around it ([`decoded`]): enough to stay out of sight at every
/// scale a tile is drawn at (up to 1.42 times, between two whole zooms) and past the pixel tiles overlap by.
pub(crate) const RIM: u32 = 4;

/// `tile` as gpui draws it: blue, green, red and alpha, with its edge pixels repeated [`RIM`] wide around it. gpui
/// reads a picture's outer pixels blended with what lies beside it in its texture atlas, which drew a faint dark seam
/// between tiles; the map shows only the tile itself and leaves the rim out of sight. `None` when its size doesn't
/// match its pixels.
fn decoded(tile: &Tile) -> Option<Drawn> {
    let pixels = RgbaImage::from_raw(tile.width, tile.height, tile.rgba.clone())?;
    let (width, height) = (tile.width + 2 * RIM, tile.height + 2 * RIM);
    let rimmed = RgbaImage::from_fn(width, height, |x, y| {
        let inside = |at: u32, size: u32| at.saturating_sub(RIM).min(size - 1);
        let mut pixel = *pixels.get_pixel(inside(x, tile.width), inside(y, tile.height));
        pixel.0.swap(0, 2);
        pixel
    });
    Some(Arc::new(RenderImage::new(vec![Frame::new(rimmed)])))
}
