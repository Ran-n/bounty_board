/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:20:19.463229
+ Revised: 	2026/12/20 01:41:16.214854
*/

//! Who drives a run of the window.

/// Who drives this run: the UI test driver (`--test-driver`), or a person at the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    TestDriver,
    Person,
}

impl Runner {
    /// Whether the window takes the keyboard: a test driver's must not take it from whoever is at the machine.
    pub fn takes_focus(self) -> bool {
        self == Self::Person
    }
}
