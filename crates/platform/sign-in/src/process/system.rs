/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.227923
+ Revised: 	2026/12/22 12:14:02.475889
*/

//! The window's child process as Windows runs it: no console, its pipes, and a job that ends it and everything it
//! started (the browser engine's own processes) when the app lets go of it, the app's end included.

use super::{Spawner, WindowChild};
use crate::TARGET;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// `CREATE_NO_WINDOW`: a development build of the app is a console program, and no console may open for a window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// How long the browser engine's processes get to close by themselves once the window's process ended: they write
/// the profile (the cleared session) on the way out.
pub const ENGINE_WAIT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

/// Starts windows with [`Command`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSpawner;

impl Spawner for SystemSpawner {
    fn spawn(&self, command: &[String], log: File) -> io::Result<Box<dyn WindowChild>> {
        started(command_of(command, log)?)
    }
}

/// `command` (the program, then its arguments) as the window's process is started: its pipes, its log, no console.
pub(crate) fn command_of(command: &[String], log: File) -> io::Result<Command> {
    let Some((program, args)) = command.split_first() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "no program to start",
        ));
    };
    let mut start = Command::new(program);
    start
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut start, CREATE_NO_WINDOW);
    Ok(start)
}

/// `start` running, in a job of its own.
pub(crate) fn started(mut start: Command) -> io::Result<Box<dyn WindowChild>> {
    let mut child = start.spawn()?;
    // the settings go in only once the child is in the job, so nothing it starts escapes it
    let job = job::Job::holding(&child).inspect_err(|_| ended_outside_job(child.kill()))?;
    Ok(Box::new(SystemChild { child, job }))
}

/// How ending a window that could not be put in its job went (`kill`); a failure is logged.
pub(crate) fn ended_outside_job(kill: io::Result<()>) {
    if let Err(kill) = kill {
        tracing::error!(target: TARGET, "could not end a window outside its job: {kill}");
    }
}

/// A Windows call's answer: `Err` with the system's last error when it failed (`0`).
#[cfg(windows)]
pub(crate) fn succeeded(answer: i32) -> std::io::Result<()> {
    if answer == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// A running window.
pub struct SystemChild {
    child: Child,
    job: job::Job,
}

impl WindowChild for SystemChild {
    fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
        let input: Box<dyn Write + Send> = Box::new(self.child.stdin.take()?);
        Some(input)
    }

    fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
        let output: Box<dyn Read + Send> = Box::new(self.child.stdout.take()?);
        Some(output)
    }

    fn poll(&mut self) -> io::Result<Option<i32>> {
        Ok(self
            .child
            .try_wait()?
            .map(|status| status.code().unwrap_or(-1)))
    }

    fn wait_for(&mut self, timeout: Duration) -> io::Result<Option<i32>> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(code) = self.poll()? {
                return Ok(Some(code));
            }
            if Instant::now() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(POLL);
        }
    }

    fn kill(&mut self) -> io::Result<()> {
        self.job.end()?;
        match self.child.kill() {
            Err(error) if error.kind() != io::ErrorKind::InvalidInput => Err(error),
            _ => Ok(()),
        }
    }
}

impl Drop for SystemChild {
    fn drop(&mut self) {
        // the engine's processes write the profile as they close: they get a moment before the job ends them
        let deadline = Instant::now() + ENGINE_WAIT;
        while self.job.running() > 0 && Instant::now() < deadline {
            std::thread::sleep(POLL);
        }
        if let Err(error) = self.job.end() {
            tracing::error!(target: TARGET, "could not end the window's leftover processes: {error}");
        }
    }
}

#[cfg(windows)]
mod job {
    //! A Windows job object that ends its processes when its last handle closes.

    use super::succeeded;
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };

    /// The job a window's process runs in.
    pub(super) struct Job(HANDLE);

    // SAFETY: a job handle may be used and closed from any thread.
    unsafe impl Send for Job {}

    impl Job {
        /// A new job holding `child`, ending everything in it when dropped.
        pub(super) fn holding(child: &Child) -> io::Result<Self> {
            // SAFETY: no name and no security attributes: an unnamed job of this process.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
            // SAFETY: the job handle is open and `limits` is the structure the class names, `size` bytes long.
            let set = unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size,
                )
            };
            succeeded(set)?;
            // SAFETY: both handles are open; the child's is valid while `child` lives.
            succeeded(unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) })?;
            Ok(job)
        }

        /// How many processes are still in the job.
        pub(super) fn running(&self) -> u32 {
            let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // a size that can't be said makes the query fail: no process counted, as when it fails
            let size = u32::try_from(size_of_val(&info)).unwrap_or(0);
            // SAFETY: the job handle is open and `info` is the structure the class names, `size` bytes long.
            let read = unsafe {
                QueryInformationJobObject(
                    self.0,
                    JobObjectBasicAccountingInformation,
                    (&raw mut info).cast(),
                    size,
                    std::ptr::null_mut(),
                )
            };
            if read == 0 { 0 } else { info.ActiveProcesses }
        }

        /// Ends every process in the job.
        pub(super) fn end(&self) -> io::Result<()> {
            // SAFETY: the job handle is open.
            succeeded(unsafe { TerminateJobObject(self.0, 1) })
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is open and closed only here; closing it ends what is left in the job.
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(not(windows))]
mod job {
    //! No job objects off Windows: the window's process is ended on its own.

    use std::io;
    use std::process::Child;

    pub(super) struct Job;

    impl Job {
        pub(super) fn holding(_child: &Child) -> io::Result<Self> {
            Ok(Self)
        }

        pub(super) fn running(&self) -> u32 {
            0
        }

        pub(super) fn end(&self) -> io::Result<()> {
            Ok(())
        }
    }
}
