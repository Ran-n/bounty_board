/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 20:18:13.435721
+ Revised: 	2026/12/23 18:39:12.261770
*/

//! The dialog itself, on Windows: made, shown, kept up to date and closed on the driving thread.

use super::{Command, FLAGS, follow};
use std::{io, sync::atomic::AtomicBool, sync::mpsc};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Shell::{CLSID_ProgressDialog, IProgressDialog},
    },
    core::{HSTRING, IUnknown},
};

/// On the driving thread: the dialog shown (`started` told whether it was), then kept up to date.
pub(super) fn drive(
    title: &str,
    started: &mpsc::Sender<io::Result<()>>,
    heard: &mpsc::Receiver<Command>,
    pressed: &AtomicBool,
) {
    drive_opened(|| opened(title), started, heard, pressed);
}

/// [`drive`] with the dialog `open` makes: the tests' is made by Windows too, and never put on the screen.
pub(crate) fn drive_opened(
    open: impl Fn() -> windows::core::Result<IProgressDialog>,
    started: &mpsc::Sender<io::Result<()>>,
    heard: &mpsc::Receiver<Command>,
    pressed: &AtomicBool,
) {
    // SAFETY: this thread's own apartment, left below once the dialog is gone.
    let joined = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if let Err(error) = joined.ok() {
        let _gone = started.send(Err(io::Error::other(error)));
        return;
    }
    match open() {
        Ok(dialog) => {
            let _told = started.send(Ok(()));
            let mut act = |command: &Command| put(&dialog, command);
            // SAFETY: the dialog lives until the end of this arm, on the thread that made it.
            follow(heard, pressed, &mut act, &|| unsafe {
                dialog.HasUserCancelled().as_bool()
            });
            // SAFETY: as above.
            if let Err(error) = unsafe { dialog.StopProgressDialog() } {
                tracing::warn!(target: "bounty_board::startup", %error, "the progress dialog didn't close");
            }
        }
        Err(error) => {
            let _gone = started.send(Err(io::Error::other(error)));
        }
    }
    // SAFETY: pairs the CoInitializeEx above, every COM object of this thread released.
    unsafe { CoUninitialize() };
}

fn opened(title: &str) -> windows::core::Result<IProgressDialog> {
    let dialog = made(title)?;
    // SAFETY: no owner window, no modeless parent.
    unsafe { dialog.StartProgressDialog(None, None::<&IUnknown>, FLAGS, None)? };
    Ok(dialog)
}

/// The dialog titled `title`, not shown yet.
pub(crate) fn made(title: &str) -> windows::core::Result<IProgressDialog> {
    // SAFETY: the shell's own in-process class, on this thread's apartment.
    let dialog: IProgressDialog =
        unsafe { CoCreateInstance(&CLSID_ProgressDialog, None, CLSCTX_INPROC_SERVER)? };
    // SAFETY: the string lives for the call.
    unsafe { dialog.SetTitle(&HSTRING::from(title))? };
    Ok(dialog)
}

fn put(dialog: &IProgressDialog, command: &Command) {
    let Command::Line { text, done, total } = command else {
        return;
    };
    // SAFETY: the string lives for the call.
    let shown = unsafe { dialog.SetLine(1, &HSTRING::from(text.as_str()), false, None) };
    let moved = if *total > 0 {
        // SAFETY: plain numbers.
        unsafe { dialog.SetProgress64(*done, *total) }
    } else {
        Ok(())
    };
    if let Err(error) = shown.and(moved) {
        tracing::warn!(target: "bounty_board::startup", %error, "the progress dialog couldn't be updated");
    }
}
