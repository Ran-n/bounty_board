/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.333641
+ Revised: 	2026/12/20 02:48:23.272172
*/

//! Asking the window over its stdin and stdout (`driver::commands` answers).

use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    io::{BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin},
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

/// How long the window gets to answer: it is asked before it has opened too.
const ANSWER_WAIT: Duration = Duration::from_secs(60);

pub(super) struct Protocol {
    input: RefCell<Option<ChildStdin>>,
    answers: Receiver<Value>,
    last: Cell<u64>,
}

impl Protocol {
    pub(super) fn over(child: &mut Child) -> Self {
        let output = child.stdout.take().expect("stdout is piped");
        Self {
            input: RefCell::new(child.stdin.take()),
            answers: answers(output),
            last: Cell::new(0),
        }
    }

    /// Send `request` and wait for its answer.
    pub(super) fn ask(&self, request: &Value) -> Result<Value, String> {
        let id = self.last.get() + 1;
        self.last.set(id);
        let mut request = request.clone();
        request["id"] = id.into();
        let mut input = self.input.borrow_mut();
        let input = input.as_mut().ok_or("its input is closed")?;
        writeln!(input, "{request}").map_err(|error| format!("the window is gone: {error}"))?;
        let answer = self.answers.recv_timeout(ANSWER_WAIT);
        let mut answer = answer.map_err(|error| format!("no answer to {request}: {error}"))?;
        if answer["id"] != id {
            return Err(format!("{answer} is no answer to {request}"));
        }
        match answer.get("error") {
            Some(error) => Err(format!("{request}: {error}")),
            None => Ok(answer["ok"].take()),
        }
    }

    /// Close the window's stdin.
    pub(super) fn close(&self) {
        self.input.take();
    }
}

/// The `@@{…}` answers in `output`, read on a thread so the app never blocks on a full pipe. Anything else printed
/// is skipped; a test binary prints `test … ` before the first answer, on the same line.
fn answers(output: impl Read + Send + 'static) -> Receiver<Value> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let answer = line.split_once("@@").map(|(_, json)| json);
            if let Some(Ok(answer)) = answer.map(serde_json::from_str)
                && sender.send(answer).is_err()
            {
                return;
            }
        }
    });
    receiver
}

#[cfg(test)]
mod tests {
    use super::answers;
    use std::io::Cursor;

    #[test]
    fn unit_answers_are_found_among_what_else_is_printed() {
        let printed =
            "running 1 test\ntest probe::page ... @@{\"id\":1}\nnoise\n@@broken\n@@{\"id\":2}\n";
        let ids: Vec<_> = answers(Cursor::new(printed)).iter().collect();
        assert_eq!(
            ids,
            [serde_json::json!({"id": 1}), serde_json::json!({"id": 2})]
        );
    }
}
