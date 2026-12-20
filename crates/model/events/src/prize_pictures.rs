/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:19:01.876868
+ Revised: 	2026/12/20 01:11:16.010513
*/

//! Use case: keep a local copy of every prize picture (see [`SavedPictures`]).

use crate::ports::Prizes;
use bounty_board_core::pictures::{ImageSource, PictureFiles, SavedPictures, WantedPictures};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use std::sync::Arc;

/// The prize pictures of every tournament page.
pub struct PrizePictures<F> {
    uow: F,
    saved: SavedPictures,
}

impl<F> PrizePictures<F>
where
    F: UnitOfWorkFactory,
    F::Work: Prizes,
{
    pub fn new(uow: F, files: Arc<dyn PictureFiles>) -> Self {
        Self {
            uow,
            saved: SavedPictures::new(files, "prize"),
        }
    }

    /// The same pictures, downloaded at most `count` at a time ([`SavedPictures::with_downloads_at_once`]).
    #[must_use]
    pub fn with_downloads_at_once(mut self, count: usize) -> Self {
        self.saved = self.saved.with_downloads_at_once(count);
        self
    }

    /// Downloads every prize picture without a local copy, until `stop` is set; returns how many were saved.
    pub fn fill_missing(&self, stop: &StopSignal) -> Result<usize, StoreError> {
        self.saved.fill_missing(self, stop)
    }

    pub fn has(&self, url: &str) -> bool {
        self.saved.has(url)
    }

    /// What to show for `url`: the saved copy when there is one, else the URL itself.
    pub fn image(&self, url: &str) -> ImageSource {
        self.saved.image(url)
    }
}

impl<F> WantedPictures for PrizePictures<F>
where
    F: UnitOfWorkFactory,
    F::Work: Prizes,
{
    fn wanted(&self) -> Result<Vec<String>, StoreError> {
        let mut work = self.uow.begin()?;
        let galleries = work.prizes().pictures()?;
        work.commit()?;
        Ok(galleries
            .into_values()
            .flatten()
            .flat_map(|picture| picture.urls)
            .collect())
    }
}
