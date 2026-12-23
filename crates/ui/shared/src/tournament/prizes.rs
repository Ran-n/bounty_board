/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:40.992784
+ Revised: 	2026/12/21 06:14:57.124643
*/

//! A tournament's prize table: champion first, each prize with its pictures, then any pictures left over.

use crate::{
    controls::{Button, SelectableText, Tile, panel, part},
    icons::Icon,
    pictures::{Picture, Stage},
    style::{SMALL, column, row},
};
use bounty_board_check::RegionalView;
use bounty_board_core::{
    enlarged::{EnlargedPicture, Turn},
    pictures::ImageSource,
};
use bounty_board_events::prizes::{PrizePicture, PrizeTier, pictures_for, unmatched};
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::Browsers;
use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, px,
};
use std::{collections::HashMap, rc::Rc, sync::Arc};

const THUMB_HEIGHT: f32 = 84.0;
const TIER_WIDTH: f32 = 96.0;

/// Which set of pictures is enlarged: the tournament's, and the place of the prize in what its table shows.
pub type PrizeKey = (i64, String);

/// What is asked of the enlarged picture, for the view that keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrizeAct {
    Enlarge {
        key: PrizeKey,
        urls: Vec<String>,
        at: usize,
    },
    Close,
    Step(Turn),
}

impl PrizeAct {
    /// Do it to `enlarged`.
    pub fn apply(self, enlarged: &mut EnlargedPicture<PrizeKey>) {
        match self {
            Self::Enlarge { key, urls, at } => enlarged.open(key, urls, at),
            Self::Close => enlarged.close(),
            Self::Step(turn) => {
                enlarged.step(turn);
            }
        }
    }
}

/// Opens (or hides) the tournament's prize table.
pub fn prizes_button(
    id: impl Into<SharedString>,
    shown: impl Into<crate::controls::Availability>,
) -> Button {
    let words = if shown.into().is_enabled() {
        "card.hide_prizes"
    } else {
        "card.prizes"
    };
    Button::new(id, t(words))
        .quiet()
        .icon(Icon::EmojiEventsOutlined)
}

type Act = Rc<dyn Fn(PrizeAct, &mut Window, &mut App)>;
/// What to show for a picture's address: its saved copy, or the address itself. It may look on disk, so it is called
/// on the worker that reads the tournaments ([`prize_images`]), never while drawing.
pub type ImageOf = Arc<dyn Fn(&str) -> ImageSource + Send + Sync>;
/// What each prize picture's address is drawn from, as found when the tournaments were read.
pub type PrizeImages = HashMap<String, ImageSource>;

/// Where the prize pictures of `views` are drawn from now; on the worker that reads them, as `image` looks on disk.
/// Every tournament's, open table or not: a table opened later shows its saved copies at once.
pub fn prize_images(image: &ImageOf, views: &[RegionalView]) -> PrizeImages {
    let pictures = views.iter().flat_map(|view| &view.prize_pictures);
    let urls = pictures.flat_map(|picture| &picture.urls);
    let urls = urls.filter(|url| !url.is_empty());
    urls.map(|url| (url.clone(), image(url))).collect()
}

/// What `url` is drawn from in `images`: its address when it was not read with the tournaments.
fn drawn_from(images: &PrizeImages, url: &str) -> ImageSource {
    images
        .get(url)
        .cloned()
        .unwrap_or_else(|| ImageSource::Url(url.to_owned()))
}

/// The open prize table of the tournament `id`. Its parts are called `prizes-<id>-…`.
#[derive(IntoElement)]
pub struct PrizeTablePanel {
    id: i64,
    table: Vec<PrizeTier>,
    gallery: Vec<PrizePicture>,
    enlarged: EnlargedPicture<PrizeKey>,
    images: Arc<PrizeImages>,
    browsers: Arc<Browsers>,
    act: Act,
}

impl PrizeTablePanel {
    /// `images` says what to show for a picture's address (its address, when it has none), and `act` is told what is
    /// asked of the enlarged one.
    pub fn new(
        id: i64,
        (table, gallery): (&[PrizeTier], &[PrizePicture]),
        (images, browsers): (&Arc<PrizeImages>, &Arc<Browsers>),
        (enlarged, act): (
            &EnlargedPicture<PrizeKey>,
            impl Fn(PrizeAct, &mut Window, &mut App) + 'static,
        ),
    ) -> Self {
        Self {
            id,
            table: table.to_vec(),
            gallery: gallery.to_vec(),
            enlarged: enlarged.clone(),
            images: Arc::clone(images),
            browsers: Arc::clone(browsers),
            act: Rc::new(act),
        }
    }

    /// The name of the set of pictures called `name`.
    fn set(&self, name: &str) -> SharedString {
        format!("prizes-{}-{name}", self.id).into()
    }

    fn tier(&self, at: usize, tier: &PrizeTier) -> Div {
        let label = div()
            .flex_none()
            .w(px(TIER_WIDTH))
            .font_weight(FontWeight::SEMIBOLD)
            .child(tier.label.clone());
        let items = tier.items.iter().enumerate();
        let items = items.map(|(item_at, item)| self.item(&format!("{at}-{item_at}"), item));
        let items = column().flex_1().min_w_0().gap(px(4.0)).children(items);
        div().flex().items_start().gap_2().child(label).child(items)
    }

    fn item(&self, name: &str, item: &str) -> Div {
        let words = SelectableText::new(self.set(&format!("{name}-words")), item.to_owned());
        let pictures = pictures_for(item, &self.gallery);
        column()
            .gap(px(2.0))
            .child(words)
            .children(self.pictures(name, item, pictures))
    }

    /// The pictures no prize of the table claimed.
    fn left_over(&self) -> Vec<Div> {
        let extra = unmatched(&self.table, &self.gallery);
        if extra.is_empty() {
            return Vec::new();
        }
        let title = div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(t("prizes.more_pictures"));
        let picture = |(at, picture): (usize, &PrizePicture)| {
            let name = format!("more-{at}");
            column()
                .gap(px(2.0))
                .child(div().child(picture.caption.clone()))
                .children(self.pictures(&name, &picture.caption, &picture.urls))
        };
        let pictures = extra.iter().enumerate().map(picture);
        std::iter::once(title).chain(pictures).collect()
    }

    /// The set's pictures as thumbnails; when one of them is enlarged, it is shown big above them.
    fn pictures(&self, name: &str, caption: &str, urls: &[String]) -> Vec<AnyElement> {
        if urls.is_empty() {
            return Vec::new();
        }
        let label = t_with("picture.prize_of", &[("name", &caption)]);
        let key = (self.id, name.to_owned());
        let thumbnail = |(at, url): (usize, &String)| {
            let id = self.set(&format!("{name}-picture-{at}"));
            let small = Picture::new(
                part(&id, "image"),
                &drawn_from(&self.images, url),
                label.clone(),
            )
            .tall(THUMB_HEIGHT)
            .labelled_outside();
            let act = Rc::clone(&self.act);
            let (key, urls) = (key.clone(), urls.to_vec());
            Tile::new(id, small)
                .plain()
                .tooltip(t("prizes.view_bigger"))
                .on_click(move |_, window, cx| {
                    let (key, urls) = (key.clone(), urls.clone());
                    act(PrizeAct::Enlarge { key, urls, at }, window, cx);
                })
        };
        let thumbnails = urls.iter().enumerate().map(thumbnail);
        let thumbnails = row().flex_wrap().gap(px(6.0)).children(thumbnails);
        let big = self.enlarged.showing(&key).map(|showing| {
            let (close, step) = (Rc::clone(&self.act), Rc::clone(&self.act));
            let image = |url: &str| drawn_from(&self.images, url);
            let id = self.set(&format!("{name}-stage"));
            Stage::new((id, label.clone()), showing, image, &self.browsers)
                .on_close(move |window, cx| close(PrizeAct::Close, window, cx))
                .on_step(move |turn, window, cx| step(PrizeAct::Step(turn), window, cx))
                .into_any_element()
        });
        let thumbnails = Some(thumbnails.into_any_element());
        big.into_iter().chain(thumbnails).collect()
    }
}

impl RenderOnce for PrizeTablePanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let drawn = panel(cx).mt(px(4.0)).gap(px(6.0)).text_size(px(SMALL));
        if self.table.is_empty() {
            return drawn.child(t("prizes.none"));
        }
        // the champion's prizes are the page's last
        let tiers = self.table.iter().enumerate().rev();
        let tiers = tiers.map(|(at, tier)| self.tier(at, tier));
        drawn.children(tiers).children(self.left_over())
    }
}
