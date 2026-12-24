/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 14:16:33.558795
+ Revised: 	2026/12/24 19:21:24.975916
*/

//! The app's own [`World`]: the real data folder, log, lock, mark, use cases, tray and window.

pub mod catch_up;
mod hold;
pub mod newer;
pub mod pc;

use super::{Handed, Wires, World};
#[cfg(feature = "test-driver")]
use crate::demo;
use crate::shutdown::Shutdown;
use crate::{
    composition::{self, BuildError, Reach, RealError, Services, Updater},
    console, crash_hooks,
    failure::{self, Failure},
    instance::{self, Instance},
    logging,
    options::{Options, Start},
    paths::{DataFolder, Places},
    run_header, window,
};
use bounty_board_ui_workspace::{Hooks, LaunchOptions, Opening, Runner, Tray};
use bounty_board_windows::packaged::WAIT_PID_ENV;
use newer::{Progress, Question};
use std::{ffi::OsString, fmt::Display, io, sync::Arc};

const TARGET: &str = "bounty_board::startup";

/// The app's world for a run with `options`.
pub struct Real {
    options: Options,
    updated_from: Option<String>,
    /// What `BOUNTY_BOARD_WAIT_PID` held when it wasn't a process id, said once the log is open.
    not_a_pid: Option<String>,
    /// Why libraries may still load from the working folder, said once the log is open.
    search: Option<io::Error>,
    /// Where the data folder is looked for: `None` is this run's ([`Places::of_this_run`]), others only in the tests.
    places: Option<Places>,
    data: Option<DataFolder>,
    asked: Option<logging::Asked>,
    instance: Option<Instance>,
    mark: Option<pc::Mark>,
    services: Option<Services>,
    /// How a person's run reaches what is outside the app: `None` is the system's ([`composition::open`]), a reach of
    /// this computer only in the tests.
    reach: Option<Reach>,
    /// Whether the use cases were built, so the language the settings name is spoken: a failed start is then told in
    /// it, not the system's (Python's `configured`). It stays so once the window took the use cases.
    configured: bool,
    /// Whether anything reads the error output, and the box shown when nothing does.
    reading: failure::Reading,
    error_box: Box<dyn failure::ErrorBox>,
    /// Where a new version is offered when the data is a newer version's ([`newer`]).
    question: Box<dyn Question>,
    /// Where that version's download shows how far it is.
    progress: Box<dyn Progress>,
    /// What finds and installs a new version for that offer: `None` is the one on the reach, others only in the tests.
    updater: Option<Updater>,
    /// The quit path, once the start listens on it: an update offered before the window ends the run through it.
    quit: Option<async_channel::Sender<&'static str>>,
    /// The shutdown, once the start listens: it stops that update's download when the console closes or the user signs
    /// out.
    shutdown: Option<Arc<Shutdown>>,
}

impl Real {
    pub fn new(options: Options, handed: &Handed, search: io::Result<()>) -> Self {
        Self {
            options,
            updated_from: handed.updated_from.clone(),
            not_a_pid: handed.not_a_pid.clone(),
            search: search.err(),
            places: None,
            data: None,
            asked: None,
            instance: None,
            mark: None,
            services: None,
            reach: None,
            configured: false,
            reading: failure::error_output_is_read(),
            error_box: Box::new(failure::WindowsBox),
            question: Box::new(newer::WindowsQuestion),
            progress: Box::new(newer::WindowsProgress),
            updater: None,
            quit: None,
            shutdown: None,
        }
    }

    /// The same, told in `error_box` as if nothing read the error output (tests).
    pub fn telling(self, error_box: Box<dyn failure::ErrorBox>) -> Self {
        Self {
            reading: failure::Reading::Unread,
            error_box,
            ..self
        }
    }

    /// The same, on `data` as if its log were open (tests).
    pub fn on(self, data: DataFolder) -> Self {
        Self {
            data: Some(data),
            ..self
        }
    }

    /// The same, offering a new version for data a newer version wrote with `updater`, asking in `question`, showing
    /// the download in `progress`, and quitting through `quit` as if it listened (tests).
    #[cfg(test)]
    pub fn updating(
        self,
        updater: Updater,
        (question, progress): (Box<dyn Question>, Box<dyn Progress>),
        quit: async_channel::Sender<&'static str>,
    ) -> Self {
        Self {
            updater: Some(updater),
            question,
            progress,
            quit: Some(quit),
            ..self
        }
    }

    /// The same, its data folder looked for in `places` (tests).
    #[cfg(test)]
    pub fn looking_in(self, places: Places) -> Self {
        Self {
            places: Some(places),
            ..self
        }
    }

    /// The same, a person's use cases reaching out as `reach` says (tests).
    #[cfg(test)]
    pub fn reaching(self, reach: Reach) -> Self {
        Self {
            reach: Some(reach),
            ..self
        }
    }

    /// The use cases [`World::build`] built, until the window takes them (tests).
    #[cfg(test)]
    pub fn built(&self) -> Option<&Services> {
        self.services.as_ref()
    }

    /// The same, its steps added to `shutdown` as if it listened (tests).
    #[cfg(test)]
    pub fn shutting_down_with(self, shutdown: Arc<Shutdown>) -> Self {
        Self {
            shutdown: Some(shutdown),
            ..self
        }
    }

    /// The same, as if its use cases had been built (tests).
    #[cfg(test)]
    pub fn configured(self) -> Self {
        Self {
            configured: true,
            ..self
        }
    }

    fn data(&self) -> Result<&DataFolder, Failure> {
        self.data
            .as_ref()
            .ok_or_else(|| Failure::start("Bounty Board has no data folder"))
    }

    /// The app's use cases: on the demo world for the UI tests, and on the real one for a person; `None` when the run
    /// ends for an update before them.
    fn services(&self, data: &DataFolder) -> Result<Option<Services>, Failure> {
        match self.options.runner {
            Runner::Person => match self.open_persons(data) {
                Ok(services) => Ok(Some(services)),
                Err(RealError::Build(error)) => self.unbuilt(data, &error),
                Err(other) => Err(cannot_start(&other)),
            },
            #[cfg(feature = "test-driver")]
            Runner::TestDriver => {
                let twists = demo::Twist::asked_for().map_err(Failure::start)?;
                demo::open(data, &twists)
                    .map(Some)
                    .map_err(|error| cannot_start(&error))
            }
            #[cfg(not(feature = "test-driver"))]
            Runner::TestDriver => Err(Failure::start(format!(
                "No demo world for {}.",
                data.root().display()
            ))),
        }
    }

    /// A start without a data folder or a log, for `reason`, told the person in the system's language: `error` is why
    /// the folder can't be used (Python says a log that can't be opened as the data folder too).
    pub(super) fn unusable(&self, reason: String, error: &dyn Display) -> Failure {
        if self.options.runner == Runner::Person {
            pc::speak_the_systems(&pc::system_tag());
        }
        Failure {
            reason,
            told: Some(bounty_board_i18n::t_with(
                "startup.no_data_folder",
                &[("reason", error)],
            )),
        }
    }

    /// The reach the start's steps use: the one the tests gave, else the system's (off Windows, none).
    #[cfg(windows)]
    fn reach(&self) -> Option<Reach> {
        Some(self.reach.clone().unwrap_or_else(Reach::system))
    }

    /// The reach the start's steps use: the one the tests gave (off Windows there is no system's).
    #[cfg(not(windows))]
    fn reach(&self) -> Option<Reach> {
        self.reach.clone()
    }

    /// A person's use cases on `data`, on the system's reach unless the tests gave another.
    fn open_persons(&self, data: &DataFolder) -> Result<Services, RealError> {
        match &self.reach {
            Some(reach) => composition::open_on(data, reach),
            None => composition::open(data),
        }
    }

    /// How the window opens: in sight, or in the tray when started `--minimized` or by a 0.x logon entry.
    pub fn launch(&self) -> LaunchOptions {
        LaunchOptions {
            runner: self.options.runner,
            opening: match self.options.start {
                Start::Shown => Opening::Shown,
                Start::Minimized => Opening::InTray,
            },
        }
    }
}

impl World for Real {
    fn open_log(&mut self) -> Result<(), Failure> {
        let places = self.places.clone().unwrap_or_else(Places::of_this_run);
        let data = DataFolder::locate_in(self.options.runner, &places).map_err(|error| {
            let reason =
                format!("Bounty Board can't start: its data folder can't be used ({error})");
            self.unusable(reason, &error)
        })?;
        let asked = logging::init(&data.logs()).map_err(|error| {
            self.unusable(
                format!("Bounty Board couldn't open its log: {error}"),
                &error,
            )
        })?;
        self.data = Some(data);
        self.asked = Some(asked);
        Ok(())
    }

    fn install_crash_hooks(&mut self) {
        crash_hooks::install();
    }

    fn write_header(&mut self) {
        if let (Some(data), Some(asked)) = (&self.data, &self.asked) {
            run_header::log_run_header(data.root(), asked);
        }
        if let Some(value) = &self.not_a_pid {
            tracing::warn!(target: TARGET, "{WAIT_PID_ENV} is not a process id: {value:?}: not waiting for the version an update replaced");
        }
        if let Some(error) = &self.search {
            tracing::warn!(target: TARGET, %error, "library search not restricted");
        }
    }

    fn web_window(&mut self, mode: &'static str) -> i32 {
        pc::web_window(mode)
    }

    fn replace(&mut self, arguments: &[OsString]) -> u8 {
        pc::replace(arguments)
    }

    fn reopen(&mut self, arguments: &[OsString]) -> u8 {
        pc::reopen(arguments)
    }

    fn wait_for_old(&mut self, pid: u32) {
        pc::wait_for_old(pid);
    }

    fn take_lock(&mut self) -> Result<bool, Failure> {
        let data = self.data()?;
        let lock =
            instance::acquire(&data.instance_lock(), data.instance_port()).map_err(|error| {
                Failure::start(format!(
                    "Bounty Board couldn't take its instance lock: {error}"
                ))
            })?;
        let taken = lock.is_some();
        self.instance = lock;
        Ok(taken)
    }

    fn show_existing(&mut self) {
        if let Some(data) = &self.data {
            instance::ask_existing_to_show(&data.instance_port());
        }
    }

    fn hold_mark(&mut self) {
        self.mark = Some(pc::Mark::hold(self.options.runner));
    }

    fn listen(&mut self, wires: &Wires) {
        self.quit = Some(wires.quit_sender.clone());
        self.shutdown = Some(wires.shutdown.clone());
        console::watch(wires.quit_sender.clone(), wires.shutdown.clone());
        if let Some(instance) = &mut self.instance {
            hold::listen(instance, wires.show_sender.clone());
        }
    }

    fn build(&mut self) -> Result<(), Failure> {
        let services = self.services(self.data()?)?;
        self.services = services.filter(|services| {
            self.options.runner != Runner::Person
                || !catch_up::caught_up(services, self.options.start, self.quit.as_ref())
        });
        self.configured = self.services.is_some();
        Ok(())
    }

    fn settle(&mut self) {
        if self.options.runner != Runner::Person {
            return;
        }
        if let Some(reach) = self.reach() {
            pc::settle(&reach);
        }
    }

    fn hold(&mut self, wires: &Wires) -> Tray {
        let Some(services) = &self.services else {
            return Tray::None;
        };
        let mut held = hold::Held {
            services,
            instance: self.instance.take(),
            mark: self.mark.take(),
        };
        super::hold_in_order(&mut held, wires)
    }

    fn start(&mut self) -> Result<(), Failure> {
        let services = self
            .services
            .as_ref()
            .ok_or_else(|| Failure::start("Bounty Board has nothing to start"))?;
        composition::start(services).map_err(|error| cannot_start(&error))?;
        if self.options.runner == Runner::Person {
            catch_up::keep_own_setup(
                &services.updates,
                &services.installs,
                services.settings.as_ref(),
            );
        }
        Ok(())
    }

    fn window(&mut self, wires: Wires, tray: Tray) -> Result<(), Failure> {
        let services = self
            .services
            .take()
            .ok_or_else(|| Failure::start("Bounty Board has no window to open"))?;
        let stop_with = wires.shutdown.clone();
        let hooks = Hooks {
            stop: Arc::new(move |reason| stop_with.run(reason, super::SHUTDOWN_WAIT)),
            quit_requests: wires.quit_requests,
            show_requests: wires.show_requests,
            quit_sender: wires.quit_sender,
        };
        let wiring = window::Wiring {
            tray,
            appearance: self.options.appearance,
            runner: self.options.runner,
            quit: hooks.quit_sender.clone(),
            updated_from: self.updated_from.take(),
        };
        let setup = window::setup(&services, wiring);
        #[cfg(feature = "test-driver")]
        if self.options.runner == Runner::TestDriver {
            let twists = demo::Twist::asked_for().unwrap_or_default();
            demo::late_window(&twists, &hooks.quit_requests);
        }
        bounty_board_ui_workspace::run(self.launch(), setup, hooks).map_err(|error| {
            Failure::start(format!("Bounty Board couldn't open its window: {error}"))
        })
    }

    fn release(&mut self) {
        if let Some(mut instance) = self.instance.take() {
            instance.release();
        }
        if let Some(mark) = self.mark.take() {
            mark.release();
        }
    }

    fn tell(&mut self, failure: &Failure) {
        let Failure { reason, told } = failure;
        tracing::error!(target: TARGET, "{reason}");
        let told = match &self.data {
            Some(data) => {
                if !self.configured && self.options.runner == Runner::Person {
                    pc::speak_the_systems(&pc::system_tag());
                }
                Some(
                    told.clone()
                        .unwrap_or_else(|| super::start_failed(&data.logs())),
                )
            }
            None => told.clone(),
        };
        failure::report_to(reason, told.as_deref(), self.reading, &*self.error_box);
    }
}

fn cannot_start(error: &dyn Display) -> Failure {
    Failure::start(format!("Bounty Board couldn't start: {error}"))
}

/// A build that failed, with what to tell the person when it is theirs to fix (a database of another version), in the
/// language of the system's locale `system_tag`: the settings may not have been read.
pub fn build_failed(error: &BuildError, system_tag: &str) -> Failure {
    let told = if let BuildError::Database(error) = error {
        pc::speak_the_systems(system_tag);
        error.user_message()
    } else {
        None
    };
    Failure {
        reason: format!("Bounty Board couldn't start: {error}"),
        told,
    }
}
