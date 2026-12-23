/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 18:01:42.193787
+ Revised: 	2026/12/23 18:01:42.193787
*/

//! The pictures kept decoded: each no larger than twice the largest place it can be drawn in, and all of them within
//! [`BOUND`]. gpui reads and decodes them (its image loader) and would keep every one, whole, until the app ends; here
//! the one drawn longest ago goes first, and is read again when it is next drawn.

use bounty_board_core::pictures::ImageSource;
use gpui::{
    AbsoluteLength, App, Asset, AssetLogger, DefiniteLength, Global, ImageAssetLoader,
    ImageCacheError, Length, ObjectFit, RenderImage, Resource, Window,
};
use image::{Frame, RgbaImage, imageops::thumbnail};
use std::{collections::HashMap, sync::Arc};

/// How many bytes of decoded pictures are kept, those in sight aside: a few hundred thumbnails, or some twenty
/// pictures enlarged on a large screen.
const BOUND: usize = 256 * 1024 * 1024;

/// A picture as it is asked for: where from, and how large it can be drawn at most.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Wanted {
    resource: Resource,
    /// In pixels of the screen, each rounded up to a power of two: a window made larger bit by bit doesn't read its
    /// pictures again at every step.
    most: (u32, u32),
    /// It fills its place, its edges cut; else it lies whole in it.
    covers: bool,
}

impl Wanted {
    /// `source` drawn in a place of `size` by `fit`; a side that depends on the room is at most the window's.
    pub(crate) fn new(
        source: &ImageSource,
        (width, height): (Length, Length),
        fit: &ObjectFit,
        window: &Window,
    ) -> Self {
        let room = window.viewport_size();
        let most = |side: Length, room: gpui::Pixels| {
            let side = match side {
                Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(side))) => side,
                _ => room,
            };
            let pixels = (f32::from(side) * window.scale_factor()).ceil().max(1.0);
            (pixels as u32).next_power_of_two()
        };
        Self {
            resource: match source {
                ImageSource::File(path) => Resource::Path(path.as_path().into()),
                ImageSource::Url(url) => Resource::Uri(url.clone().into()),
            },
            most: (most(width, room.width), most(height, room.height)),
            covers: matches!(fit, ObjectFit::Cover),
        }
    }

    /// The size a picture of `size` is kept at: its own, unless it is drawn smaller than that.
    fn kept(&self, (width, height): (u32, u32)) -> (u32, u32) {
        let across = f64::from(self.most.0) / f64::from(width);
        let down = f64::from(self.most.1) / f64::from(height);
        let by = if self.covers {
            across.max(down)
        } else {
            across.min(down)
        };
        if by >= 1.0 {
            return (width, height);
        }
        let side = |side: u32| ((f64::from(side) * by).ceil() as u32).max(1);
        (side(width), side(height))
    }
}

/// A picture read.
#[derive(Clone)]
pub(crate) struct Read {
    pub(crate) image: Arc<RenderImage>,
    /// Its width to its height as it was saved; `None` when it has none to speak of.
    pub(crate) shape: Option<f32>,
}

impl Read {
    fn bytes(&self) -> usize {
        self.image.as_bytes(0).map_or(0, <[u8]>::len)
    }
}

/// gpui's own loader, then the picture made as small as it is wanted; still off the UI thread.
pub(crate) enum Small {}

impl Asset for Small {
    type Source = Wanted;
    type Output = Result<Read, ImageCacheError>;

    fn load(
        wanted: Self::Source,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let whole = ImageAssetLoader::load(wanted.resource.clone(), cx);
        async move { Ok(small(whole.await?, &wanted)) }
    }
}

type Logged = AssetLogger<Small>;

/// `whole` as small as it is `wanted`. Only its first frame is ever drawn, so only that is kept.
fn small(whole: Arc<RenderImage>, wanted: &Wanted) -> Read {
    let size = whole.size(0);
    let (width, height) = (size.width.0.unsigned_abs(), size.height.0.unsigned_abs());
    if width == 0 || height == 0 {
        return Read {
            image: whole,
            shape: None,
        };
    }
    let shape = Some(width as f32 / height as f32);
    let kept = wanted.kept((width, height));
    if kept == (width, height) && whole.frame_count() == 1 {
        return Read {
            image: whole,
            shape,
        };
    }
    let pixels = whole.as_bytes(0).unwrap_or_default().to_vec();
    drop(whole);
    // The order of the colours doesn't matter to it: each is averaged by itself.
    let image = RgbaImage::from_raw(width, height, pixels)
        .map(|pixels| {
            if kept == (width, height) {
                pixels
            } else {
                thumbnail(&pixels, kept.0, kept.1)
            }
        })
        .unwrap_or_default();
    Read {
        image: Arc::new(RenderImage::new(vec![Frame::new(image)])),
        shape,
    }
}

/// What is kept, by how it was asked for.
struct Kept {
    pictures: HashMap<Wanted, Picture>,
    /// Counts the frames that drew a picture.
    frame: u64,
    /// The end of this frame is waited for.
    waiting: bool,
    bound: usize,
}

struct Picture {
    /// The last frame that drew it.
    drawn: u64,
    /// What it takes, once it is read (nothing when it can't be).
    bytes: Option<usize>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            pictures: HashMap::new(),
            frame: 0,
            waiting: false,
            bound: BOUND,
        }
    }
}

impl Global for Kept {}

/// The picture `wanted`, for this frame; `None` until it is read (the view is then drawn again). A failure is logged
/// where it is read, and holds until the app ends.
pub(crate) fn read(
    wanted: &Wanted,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Read, ImageCacheError>> {
    let read = window.use_asset::<Logged>(wanted, cx);
    let kept = cx.default_global::<Kept>();
    let frame = kept.frame;
    let picture = kept.pictures.entry(wanted.clone()).or_insert(Picture {
        drawn: frame,
        bytes: None,
    });
    picture.drawn = frame;
    if !std::mem::replace(&mut kept.waiting, true) {
        window.defer(cx, end_frame);
    }
    read
}

/// After a frame that drew pictures: those drawn longest ago go until the rest fit, never one this frame drew.
fn end_frame(window: &mut Window, cx: &mut App) {
    let unread: Vec<Wanted> = {
        let kept = cx.default_global::<Kept>();
        let unread = kept.pictures.iter();
        let unread = unread.filter(|(_, picture)| picture.bytes.is_none());
        unread.map(|(wanted, _)| wanted.clone()).collect()
    };
    for wanted in unread {
        if let Some(read) = window.get_asset::<Logged>(&wanted, cx) {
            let bytes = read.map_or(0, |read| read.bytes());
            let kept = cx.default_global::<Kept>();
            if let Some(picture) = kept.pictures.get_mut(&wanted) {
                picture.bytes = Some(bytes);
            }
        }
    }
    for wanted in cx.default_global::<Kept>().over() {
        let read = window.get_asset::<Logged>(&wanted, cx);
        cx.remove_asset::<Logged>(&wanted);
        if let Some(Ok(read)) = read {
            cx.drop_image(read.image, Some(window));
        }
    }
    let kept = cx.default_global::<Kept>();
    kept.frame += 1;
    kept.waiting = false;
}

impl Kept {
    /// What it takes now.
    fn total(&self) -> usize {
        self.pictures.values().filter_map(|it| it.bytes).sum()
    }

    /// Takes out what must go for the rest to fit the bound, or for everything out of sight to be gone.
    fn over(&mut self) -> Vec<Wanted> {
        let mut over = self.total().saturating_sub(self.bound);
        if over == 0 {
            return Vec::new();
        }
        let old = self
            .pictures
            .iter()
            .filter(|(_, it)| it.drawn < self.frame && it.bytes.is_some_and(|bytes| bytes > 0));
        let mut old: Vec<(u64, usize, Wanted)> = old
            .map(|(wanted, it)| (it.drawn, it.bytes.unwrap_or(0), wanted.clone()))
            .collect();
        old.sort_by_key(|(drawn, ..)| *drawn);
        let mut gone = Vec::new();
        for (_, bytes, wanted) in old {
            if over == 0 {
                break;
            }
            over = over.saturating_sub(bytes);
            self.pictures.remove(&wanted);
            gone.push(wanted);
        }
        tracing::debug!(target: "bounty_board::pictures", "let go of {} pictures: {} bytes kept", gone.len(), self.total());
        gone
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::{BOUND, Kept};
    use gpui::App;

    /// Keeps at most `bytes` of pictures from now on.
    pub(crate) fn bound(bytes: usize, cx: &mut App) {
        assert_eq!(BOUND, 256 * 1024 * 1024);
        cx.default_global::<Kept>().bound = bytes;
    }

    /// How many pictures are kept, those still being read among them, and what the read ones take.
    pub(crate) fn kept(cx: &mut App) -> (usize, usize) {
        let kept = cx.default_global::<Kept>();
        (kept.pictures.len(), kept.total())
    }
}

#[cfg(test)]
mod tests {
    use super::{Read, Wanted, small};
    use gpui::{ObjectFit, RenderImage, Resource};
    use image::{Frame, Rgba, RgbaImage};
    use std::{path::Path, sync::Arc};

    fn wanted(most: (u32, u32), fit: &ObjectFit) -> Wanted {
        Wanted {
            resource: Resource::Path(Path::new("a.png").into()),
            most,
            covers: matches!(fit, ObjectFit::Cover),
        }
    }

    fn picture(size: (u32, u32), frames: usize) -> Arc<RenderImage> {
        let pixels = RgbaImage::from_pixel(size.0, size.1, Rgba([10, 20, 30, 255]));
        Arc::new(RenderImage::new(vec![Frame::new(pixels); frames]))
    }

    fn size(read: &Read) -> (i32, i32) {
        let size = read.image.size(0);
        (size.width.0, size.height.0)
    }

    #[test]
    fn unit_a_large_picture_is_kept_as_small_as_its_place_lets_it() {
        let read = small(
            picture((4000, 3000), 1),
            &wanted((2048, 256), &ObjectFit::Contain),
        );
        assert_eq!(size(&read), (342, 256), "whole in its place");
        assert_eq!(read.shape, Some(4000.0 / 3000.0), "its own shape");
        assert_eq!(read.image.as_bytes(0).unwrap()[..4], [10, 20, 30, 255]);
        let read = small(
            picture((4000, 3000), 1),
            &wanted((256, 256), &ObjectFit::Cover),
        );
        assert_eq!(size(&read), (342, 256), "it fills its place");
        let read = small(
            picture((4000, 1), 1),
            &wanted((256, 256), &ObjectFit::Contain),
        );
        assert_eq!(size(&read), (256, 1), "never nothing");
    }

    #[test]
    fn unit_a_small_picture_is_kept_as_it_is_and_only_its_first_frame() {
        let whole = picture((240, 240), 1);
        let read = small(Arc::clone(&whole), &wanted((256, 256), &ObjectFit::Contain));
        assert!(Arc::ptr_eq(&read.image, &whole));
        let read = small(
            picture((240, 240), 5),
            &wanted((256, 256), &ObjectFit::Contain),
        );
        assert_eq!((size(&read), read.image.frame_count()), ((240, 240), 1));
    }

    #[test]
    fn unit_a_picture_without_pixels_has_no_shape() {
        let read = small(picture((0, 0), 1), &wanted((256, 256), &ObjectFit::Contain));
        assert_eq!(read.shape, None);
    }
}
