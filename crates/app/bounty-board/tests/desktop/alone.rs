/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:30:49.771965
+ Revised: 	2026/12/22 02:54:16.668830
*/

//! A driven run keeps to its scratch folder: it never writes to the user's data, never reaches the network, never
//! runs on a folder it wasn't given, and several at once don't meet.

use super::app;
use bounty_board::demo::outside;
use bounty_board_core::SCRATCH_PC_ENV;
use bounty_board_ui_shared::harness::{App, Launch, Show, scratch};
use bounty_board_windows::ScratchPc;
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Output,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, NO_ERROR},
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
    },
    System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
};

const TABS: [&str; 8] = [
    "regionals",
    "stores",
    "events",
    "products",
    "map",
    "players",
    "alerts",
    "settings",
];

/// Every file under `folder`.
fn files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let entries = entries.map(|entry| entry.expect("an entry").path());
    entries
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

/// The remote addresses of every IPv4 TCP connection of the process `pid`, listening ones as 0.
fn connections(pid: u32) -> Vec<u32> {
    let mut size = 0_u32;
    loop {
        // Eight bytes each, so the table's rows are aligned.
        let mut table = vec![0_u64; (size as usize).div_ceil(8)];
        let to = table.as_mut_ptr().cast();
        // SAFETY: `size` is the buffer's length in bytes, which the call never writes past; AF_INET is 2.
        let answer =
            unsafe { GetExtendedTcpTable(to, &raw mut size, 0, 2, TCP_TABLE_OWNER_PID_ALL, 0) };
        if answer == ERROR_INSUFFICIENT_BUFFER {
            size += 4096; // it may grow before the next try
            continue;
        }
        assert_eq!(answer, NO_ERROR, "the TCP table");
        let first = table.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        // SAFETY: the call filled the buffer with this table: a count, then as many rows.
        let rows: &[MIB_TCPROW_OWNER_PID] = unsafe {
            let count = (*first).dwNumEntries as usize;
            std::slice::from_raw_parts((&raw const (*first).table).cast(), count)
        };
        let own = rows.iter().filter(|row| row.dwOwningPid == pid);
        return own.map(|row| row.dwRemoteAddr).collect();
    }
}

fn is_this_pc(address: u32) -> bool {
    address == 0 || address.to_ne_bytes()[0] == 127
}

/// The app with `user` for the folders Windows gives a user.
fn as_user(user: &Path) -> Launch {
    let folders = [
        ("LOCALAPPDATA", "local"),
        ("APPDATA", "roaming"),
        ("TEMP", "temp"),
    ];
    folders.iter().fold(app(), |launch, (name, folder)| {
        let folder = user.join(folder);
        std::fs::create_dir_all(&folder).expect("created");
        launch.environment(name, folder)
    })
}

/// Every tab opened and a check made; the addresses it was connected to meanwhile.
fn use_it_all(app: &App) -> BTreeSet<u32> {
    let mut remote = BTreeSet::new();
    for tab in TABS {
        app.show(Show {
            tab: Some(tab),
            ..Show::default()
        });
        remote.extend(connections(app.pid()));
    }
    app.click("check-now");
    app.wait_for("the check", |state| {
        state.page()["header"]["at_work"] == false
    });
    remote.extend(connections(app.pid()));
    remote
}

/// All a used app leaves is in its folder, and what it would have asked of the world is in its record.
#[test]
fn rendered_a_driven_run_writes_nothing_outside_its_folder_and_stays_off_the_network() {
    const PORTS: [&str; 6] = [
        "site",
        "store events",
        "geocoder",
        "credential store",
        "start at logon",
        "tray",
    ];
    let user = scratch();
    let app = App::drawn(as_user(user.path()));
    let remote = use_it_all(&app);
    assert!(
        remote.iter().all(|address| is_this_pc(*address)),
        "{remote:x?}"
    );
    let asked = outside::asked(app.home()).into_iter();
    let asked: BTreeSet<_> = asked.map(|(port, _)| port).collect();
    assert!(PORTS.iter().all(|port| asked.contains(*port)), "{asked:?}");
    for file in [
        "bounty_board.db",
        "settings.json",
        "logs",
        "product_pictures",
    ] {
        assert!(app.home().join(file).exists(), "{file}");
    }
    app.close();
    let left = files(user.path());
    assert!(left.is_empty(), "in the user's own folders: {left:?}");
}

fn mark_is_held(pid: u32) -> bool {
    let name = format!("BountyBoard.Running.test-{pid}");
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated name that outlives the call.
    let handle = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    if handle.is_null() {
        return false;
    }
    // SAFETY: the handle just opened.
    unsafe { CloseHandle(handle) };
    true
}

/// Three runs at once: each with its own folder, lock and mark, showing its own tab.
#[test]
fn rendered_runs_side_by_side_do_not_meet() {
    let apps: Vec<App> = std::thread::scope(|scope| {
        let starting: Vec<_> = (0..3).map(|_| scope.spawn(|| App::drawn(app()))).collect();
        let started = starting.into_iter().map(|app| app.join().expect("started"));
        started.collect()
    });
    for (app, tab) in apps.iter().zip(TABS) {
        app.click(&format!("tab-{tab}"));
        app.wait_for("its tab", |state| state.page()["tab"] == tab);
    }
    for (app, tab) in apps.iter().zip(TABS) {
        assert_eq!(app.state().page()["tab"], tab, "as it was left");
        assert!(mark_is_held(app.pid()));
    }
    let homes: BTreeSet<_> = apps.iter().map(|app| app.home().to_owned()).collect();
    assert_eq!(homes.len(), 3);
    apps.into_iter().for_each(App::close);
}

/// Run `launch` to its end, its user's folder `local` and its data folder `home`.
fn run(launch: Launch, local: &Path, home: &OsStr) -> Output {
    let spare = scratch();
    let mut command = launch.environment("LOCALAPPDATA", local).on(spare.path());
    command
        .env("BOUNTY_BOARD_HOME", home)
        .stderr(std::process::Stdio::piped());
    command.output().expect("it runs")
}

/// Refused before a file is made: a driven run without a folder of its own, on the user's, or inside it; and a person's
/// run with an option it doesn't know, as the Python app's command line refused it before anything was written.
#[test]
fn regression_a_run_that_could_touch_the_users_data_is_refused_before_it_does() {
    let user = scratch();
    let local = user.path();
    let users = local.join("bounty_board");
    let person = || {
        let pc = ScratchPc::new();
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_bounty-board"));
        command
            .arg("--nonsense")
            .env("LOCALAPPDATA", local)
            .env_remove("BOUNTY_BOARD_HOME")
            .env(SCRATCH_PC_ENV, pc.run())
            .stderr(std::process::Stdio::piped());
        // Were it to start after all, it would find no network.
        for proxy in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"] {
            command.env(proxy, "http://127.0.0.1:9");
        }
        command.output().expect("it runs")
    };
    for output in [
        run(app(), local, OsStr::new("")),
        run(app(), local, users.as_os_str()),
        run(
            app().argument("--nonsense"),
            local,
            users.join("inside").as_os_str(),
        ),
        person(),
    ] {
        assert_eq!(output.status.code(), Some(1));
        assert!(!output.stderr.is_empty(), "it says why");
        assert!(files(local).is_empty());
        assert!(!users.exists());
    }
}
