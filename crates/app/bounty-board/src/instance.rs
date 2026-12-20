/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:01.973206
+ Revised: 	2026/12/20 11:52:10.155114
*/

//! One running copy per user, by the Python app's own protocol, so a 0.x copy and this one also keep to one
//! between them: the first copy holds a lock on `instance.lock` and listens on a loopback port it writes to
//! `instance.port`; a second launch finds the lock taken, sends `show\n` to that port, and ends.

use std::{
    fs::{File, OpenOptions, TryLockError},
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

pub const SHOW: &[u8] = b"show\n";
/// How long a connection may take to say something: a silent one must not block the next launch's request,
/// nor the clean-up at exit.
const READ_TIMEOUT: Duration = Duration::from_secs(3);
const TARGET: &str = "bounty_board::instance";

/// The lock of the one running copy, held until [`Instance::release`].
pub struct Instance {
    lock: Option<File>,
    port_path: PathBuf,
    port: Option<u16>,
    listening: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}

/// Take the lock at `lock_path`; `None` when another copy holds it.
pub fn acquire(lock_path: &std::path::Path, port_path: PathBuf) -> io::Result<Option<Instance>> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(lock_path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Instance {
            lock: Some(file),
            port_path,
            port: None,
            listening: None,
        })),
        Err(TryLockError::WouldBlock) => {
            tracing::info!(target: TARGET, "another instance is already running");
            Ok(None)
        }
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Ask the running copy, at the port it wrote to `port_path`, to show its window.
pub fn ask_existing_to_show(port_path: &std::path::Path) -> bool {
    let sent = std::fs::read_to_string(port_path)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            text.trim()
                .parse::<u16>()
                .map_err(|error| error.to_string())
        })
        .and_then(|port| {
            let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
            let mut stream = TcpStream::connect_timeout(&address, READ_TIMEOUT)
                .map_err(|error| error.to_string())?;
            stream.write_all(SHOW).map_err(|error| error.to_string())
        });
    if let Err(error) = &sent {
        tracing::warn!(target: TARGET, %error, "could not reach the running instance");
    }
    sent.is_ok()
}

impl Instance {
    /// Listen for second launches; each one calls `on_show`.
    pub fn listen(&mut self, on_show: impl Fn() + Send + 'static) -> io::Result<()> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        std::fs::write(&self.port_path, port.to_string())?;
        self.port = Some(port);
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let thread = std::thread::Builder::new()
            .name("bounty-board-ipc".into())
            .spawn(move || serve(&listener, &stop, &on_show))?;
        self.listening = Some((stopping, thread));
        Ok(())
    }

    /// Stop listening, forget the port, and let the lock go; once.
    pub fn release(&mut self) {
        if self.lock.is_none() {
            return;
        }
        if let Some((stopping, thread)) = self.listening.take() {
            stopping.store(true, Ordering::SeqCst);
            if let Some(port) = self.port {
                // Wakes the listener so it sees it is stopping.
                let _ = TcpStream::connect_timeout(
                    &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
                    READ_TIMEOUT,
                );
            }
            if thread.join().is_err() {
                tracing::error!(target: TARGET, "the second-launch listener ended in a panic");
            }
        }
        self.forget_port(); // before the lock goes: the next instance can only write its own after that
        if let Some(file) = self.lock.take()
            && let Err(error) = file.unlock()
        {
            tracing::warn!(target: TARGET, %error, "the instance lock could not be released");
        }
        tracing::debug!(target: TARGET, "instance lock released");
    }

    /// Delete the port file if it is still the one this copy wrote.
    fn forget_port(&mut self) {
        let Some(port) = self.port.take() else { return };
        match std::fs::read_to_string(&self.port_path) {
            Ok(text) if text == port.to_string() => {
                if let Err(error) = std::fs::remove_file(&self.port_path) {
                    tracing::warn!(target: TARGET, %error, "could not remove the port file");
                }
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => tracing::warn!(target: TARGET, %error, "could not read the port file"),
        }
    }
}

/// A start that fails half-way leaves no port file behind.
impl Drop for Instance {
    fn drop(&mut self) {
        self.release();
    }
}

fn serve(listener: &TcpListener, stopping: &AtomicBool, on_show: &dyn Fn()) {
    for connection in listener.incoming() {
        if stopping.load(Ordering::SeqCst) {
            return;
        }
        let message = connection.and_then(|mut stream| {
            stream.set_read_timeout(Some(READ_TIMEOUT))?;
            let mut buffer = [0u8; 16];
            let read = stream.read(&mut buffer)?;
            Ok(buffer[..read].to_vec())
        });
        match message {
            Ok(bytes) if bytes == SHOW => {
                tracing::info!(target: TARGET, "second launch: showing the window");
                // One failed show must not end the listener.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(on_show)).is_err() {
                    tracing::error!(target: TARGET, "showing the window for a second launch failed");
                }
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(target: TARGET, %error, "instance message lost"),
        }
    }
}

#[cfg(test)]
mod tests;
