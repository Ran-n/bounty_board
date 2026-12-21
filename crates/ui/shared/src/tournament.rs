/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:38.361322
+ Revised: 	2026/12/21 06:14:57.048661
*/

//! A tournament's card, the parts the Tournaments tab and the Map tab's side panel share: its badges, the buttons of its
//! panels, and the panels themselves: the prize table with its pictures, and the strip of saved players, to mark who is
//! going and copy details while registering. Which panels are open, and the going choices being written, are the tab's
//! [`TournamentPanels`].

mod badges;
mod panels;
mod players;
mod prizes;

pub use badges::{countdown_badge, distance_badge, event_page_button, price_badge};
pub use panels::{GoingData, PanelServices, Panels, PanelsChange, TournamentPanels};
pub use players::{PlayerStrip, going_button, going_line};
pub use prizes::{
    ImageOf, PrizeAct, PrizeImages, PrizeKey, PrizeTablePanel, prize_images, prizes_button,
};
