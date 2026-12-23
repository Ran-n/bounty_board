/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:52:55.441281
+ Revised: 	2026/12/20 01:52:55.441281
*/

//! Which set of pictures a view shows enlarged in place, and which picture of it.

/// The one set of pictures enlarged, if any: `K` names the set (a prize, a product).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnlargedPicture<K> {
    open: Option<Open<K>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Open<K> {
    key: K,
    urls: Vec<String>,
    index: usize,
}

/// Which way to go round a set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Previous,
    Next,
}

/// Whether the view has to be drawn again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Yes,
    No,
}

impl<K> Default for EnlargedPicture<K> {
    fn default() -> Self {
        Self { open: None }
    }
}

impl<K: PartialEq> EnlargedPicture<K> {
    /// The set's pictures and the one enlarged, when `key` is the set enlarged.
    pub fn showing(&self, key: &K) -> Option<(&[String], usize)> {
        let open = self.open.as_ref().filter(|open| open.key == *key)?;
        Some((&open.urls, open.index))
    }

    /// Enlarge the picture at `index` of `urls`; the last one when there are fewer.
    pub fn open(&mut self, key: K, urls: Vec<String>, index: usize) {
        let index = index.min(urls.len().saturating_sub(1));
        self.open = (!urls.is_empty()).then_some(Open { key, urls, index });
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// Enlarge the next or previous picture, going round the set; nothing moves with a single picture.
    pub fn step(&mut self, turn: Turn) -> Moved {
        let Some(open) = self.open.as_mut().filter(|open| open.urls.len() > 1) else {
            return Moved::No;
        };
        let count = open.urls.len();
        open.index = match turn {
            Turn::Next => (open.index + 1) % count,
            Turn::Previous => (open.index + count - 1) % count,
        };
        Moved::Yes
    }
}
