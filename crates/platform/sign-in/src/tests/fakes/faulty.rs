/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 03:01:28.998915
+ Revised: 	2026/12/16 03:56:14.190814
*/

//! A window's child process whose steps fail as a test tells it (no output, an input only when given one, one
//! step refused), and a spawner of them that can refuse too.

use crate::process::{Spawner, WindowChild};
use std::fs::File;
use std::io::{self, Read, Write};
use std::time::Duration;

/// The step a [`Faulty`] child fails.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Poll,
    Wait,
    Kill,
}

/// A child with no output, an input only when it has one, and one step that fails.
#[derive(Default)]
pub(crate) struct Faulty {
    pub(crate) input: Option<()>,
    pub(crate) fails: Option<Step>,
}

impl Faulty {
    pub(crate) fn failing(step: Step) -> Self {
        Self {
            input: None,
            fails: Some(step),
        }
    }

    fn step(&self, step: Step, refusal: &str) -> io::Result<()> {
        if self.fails == Some(step) {
            Err(io::Error::other(refusal.to_owned()))
        } else {
            Ok(())
        }
    }
}

impl WindowChild for Faulty {
    fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
        self.input
            .map(|()| Box::new(io::sink()) as Box<dyn Write + Send>)
    }

    fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }

    fn poll(&mut self) -> io::Result<Option<i32>> {
        self.step(Step::Poll, "poll refused")?;
        Ok(None)
    }

    fn wait_for(&mut self, _: Duration) -> io::Result<Option<i32>> {
        self.step(Step::Wait, "wait refused")?;
        Ok(None)
    }

    fn kill(&mut self) -> io::Result<()> {
        self.step(Step::Kill, "kill refused")
    }
}

/// Starts [`Faulty`] children made by `make`, or fails with `refused`.
pub(crate) struct FaultySpawner {
    pub(crate) make: fn() -> Faulty,
    pub(crate) refused: bool,
}

impl Spawner for FaultySpawner {
    fn spawn(&self, _: &[String], _: File) -> io::Result<Box<dyn WindowChild>> {
        if self.refused {
            return Err(io::Error::other("no such program"));
        }
        Ok(Box::new((self.make)()))
    }
}

pub(crate) fn spawner(make: fn() -> Faulty) -> FaultySpawner {
    FaultySpawner {
        make,
        refused: false,
    }
}
