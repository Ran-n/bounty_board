/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.029541
+ Revised: 	2026/12/20 02:48:22.963381
*/

//! The driver's reader thread: one JSON request per line of stdin. It blocks on stdin, so an idle driven window
//! costs nothing; a closed stdin ends it and quits the window, so a test that dies leaves no app behind.

use super::{TARGET, commands::Request};
use std::io::{self, BufRead, Write};

const READER_THREAD: &str = "bounty-board-ui-driver";

/// Read requests into `requests` until stdin closes or the window is gone.
pub(super) fn start(requests: async_channel::Sender<Request>) -> io::Result<()> {
    std::thread::Builder::new()
        .name(READER_THREAD.into())
        .spawn(move || read(&requests))
        .map(drop)
}

fn read(requests: &async_channel::Sender<Request>) {
    for line in io::stdin().lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                tracing::warn!(target: TARGET, %error, "the driver's input could not be read; it stops");
                return;
            }
        };
        if forward(&line, requests) == Next::Stop {
            return;
        }
    }
}

/// Whether the reader goes on after a line.
#[derive(Debug, PartialEq)]
enum Next {
    Continue,
    Stop,
}

fn forward(line: &str, requests: &async_channel::Sender<Request>) -> Next {
    match serde_json::from_str::<Request>(line) {
        Ok(request) if requests.is_closed() => {
            super::commands::refuse(request.id(), "the window is gone");
            Next::Stop
        }
        Ok(request) => match requests.send_blocking(request) {
            Ok(()) => Next::Continue,
            Err(_) => Next::Stop, // it closed this moment; the test hears its process end
        },
        Err(error) => {
            super::commands::refuse(0, &format!("not a driver request: {error}"));
            Next::Continue
        }
    }
}

/// Answer the tests with one `@@{…}` line on stdout.
pub(super) fn reply(value: &serde_json::Value) {
    let mut output = io::stdout().lock();
    if let Err(error) = writeln!(output, "@@{value}").and_then(|()| output.flush()) {
        tracing::warn!(target: TARGET, %error, "the driver's output closed");
    }
}

#[cfg(test)]
mod tests {
    use super::{Next, forward};

    #[test]
    fn unit_a_request_goes_to_the_window_and_the_reader_stops_once_it_is_gone() {
        let (sender, receiver) = async_channel::unbounded();
        let line = r#"{"id": 7, "command": "key", "keys": "ctrl-a"}"#;
        assert_eq!(forward(line, &sender), Next::Continue);
        assert_eq!(receiver.try_recv().map(|request| request.id()), Ok(7));
        assert_eq!(forward("{}", &sender), Next::Continue, "refused, not fatal");
        drop(receiver);
        assert_eq!(forward(line, &sender), Next::Stop);
    }
}
