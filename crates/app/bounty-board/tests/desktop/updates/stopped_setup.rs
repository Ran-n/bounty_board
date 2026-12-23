/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 08:17:06.860474
+ Revised: 	2026/12/23 08:43:48.385649
*/

//! An installed copy's setup that stopped part-way: the next start says so in the header, naming the setup's log,
//! and the note it left goes. The message's looks are the header messages' own (the gallery's); its text names
//! this run's scratch folder, so it is checked as text, not as a picture.

use bounty_board_ui_shared::harness::App;

#[test]
fn test_a_setup_that_stopped_part_way_is_told_at_the_next_start() {
    let home = App::drawn(crate::app()).close_and_keep();
    let updates = home.path().join("updates");
    std::fs::create_dir_all(&updates).expect("the updates folder");
    std::fs::write(updates.join("setup.log"), "Error: the file is in use\n").expect("its log");
    let note = updates.join("setup-note.json");
    std::fs::write(&note, r#"{"version": "99.0.0", "from": "1.0.0"}"#).expect("the note");
    let app = App::start_in(home, crate::app());
    let log = updates.join("setup.log").display().to_string();
    let state = app.wait_for("the failure told", |state| {
        state.messages().iter().any(|(_, text)| text.contains(&log))
    });
    let told: Vec<_> = state
        .messages()
        .into_iter()
        .filter(|(_, text)| text.contains(&log))
        .collect();
    let [(_, text)] = told[..] else {
        panic!("told once: {told:?}")
    };
    assert!(
        text.starts_with("The update to 99.0.0 failed: the installer stopped before it finished."),
        "{text}"
    );
    assert!(!note.exists(), "told once: the note goes");
    app.wait_for_log("the setup of 99.0.0 stopped before it finished");
    let errors = app.errors();
    assert!(
        !errors.contains("[ERROR"),
        "only the warnings of the failure: {errors}"
    );
    app.close();
}
