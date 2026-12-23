/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 12:54:42.302692
+ Revised: 	2026/12/20 13:05:19.211932
*/

//! What is at a picture's address, for one that has no saved copy yet. gpui asks its HTTP client for it, and has none
//! of its own: this one asks the model's port, on threads of its own and a few at a time.

use bounty_board_core::pictures::{DOWNLOADS_AT_ONCE, PictureReader};
use gpui::{
    App,
    http_client::{
        AsyncBody, HttpClient, Request, Response, Result, Url, anyhow, http::HeaderValue,
    },
};
use std::{pin::Pin, sync::Arc, thread};

const TARGET: &str = "bounty_board::pictures";

type Answer = Pin<Box<dyn Future<Output = Result<Response<AsyncBody>>> + Send>>;

/// From now on a [`Picture`](super::Picture) without a saved copy shows what `reader` reads at its address. Until it
/// is called, and for an address that can't be read, the mark of a missing picture is shown. What was read, or that it
/// couldn't be, holds until the app ends; the copy a later check saves is shown all the same, being another source.
pub fn read_with(reader: Arc<dyn PictureReader>, cx: &mut App) {
    cx.set_http_client(Arc::new(Addresses {
        reader,
        turns: Turns::new(DOWNLOADS_AT_ONCE),
    }));
}

struct Addresses {
    reader: Arc<dyn PictureReader>,
    turns: Turns,
}

impl Addresses {
    fn ask(&self, url: String) -> Answer {
        let (reader, turns) = (Arc::clone(&self.reader), self.turns.clone());
        Box::pin(async move {
            let turn = turns.take().await;
            let (tell, answer) = async_channel::bounded(1);
            let read = move || {
                let picture = reader.read(&url);
                drop(turn);
                if tell.try_send(picture).is_err() {
                    tracing::debug!(target: TARGET, "nobody waits for a picture any more");
                }
            };
            let started = thread::Builder::new()
                .name("bounty-board-picture".to_owned())
                .spawn(read);
            if let Err(error) = started {
                tracing::error!(target: TARGET, "a picture can't be read: {error}");
                return Err(error.into());
            }
            // No answer: the reader panicked, which is logged as every panic is.
            let picture = answer
                .recv()
                .await
                .map_err(|_| anyhow!("the reader failed"))?;
            Ok(Response::new(AsyncBody::from(picture?)))
        })
    }
}

impl HttpClient for Addresses {
    fn type_name(&self) -> &'static str {
        "bounty_board::Addresses"
    }

    fn user_agent(&self) -> Option<&HeaderValue> {
        None // the port's own
    }

    fn proxy(&self) -> Option<&Url> {
        None // the port's own
    }

    /// gpui only ever asks for pictures.
    fn send(&self, request: Request<AsyncBody>) -> Answer {
        self.ask(request.uri().to_string())
    }

    /// The address as it was listed, which `send` would first make a `Uri` of.
    fn get(&self, url: &str, _: AsyncBody, _: bool) -> Answer {
        self.ask(url.to_owned())
    }
}

/// Lets so many through at once; the rest wait without a thread each.
#[derive(Clone)]
struct Turns {
    give: async_channel::Sender<()>,
    taken: async_channel::Receiver<()>,
}

impl Turns {
    fn new(at_once: usize) -> Self {
        let (give, taken) = async_channel::bounded(at_once);
        let turns = Self { give, taken };
        for _ in 0..at_once {
            turns.give_back();
        }
        turns
    }

    async fn take(&self) -> Turn {
        // Never closed: both ends are held here.
        let _ = self.taken.recv().await;
        Turn(self.clone())
    }

    fn give_back(&self) {
        // Never full: only what was taken is given back.
        let _ = self.give.try_send(());
    }
}

/// Given back when dropped, after a panic too.
struct Turn(Turns);

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.give_back();
    }
}
