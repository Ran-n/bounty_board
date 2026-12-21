/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.154614
+ Revised: 	2026/12/20 16:18:47.370243
*/

//! A player's TCG+ account: who is signed in, signing out, and deleting the player.

use super::{
    desk::{BUG, Desk, bad},
    guarded::Trouble,
    world::World,
};
use bounty_board_core::log_capture::{logs, logs_at};
use bounty_board_settings::{SecretVault, ports::tcg_plus_token};
use gpui::TestAppContext;
use serde_json::json;

pub const REFUSED: &str = "TCG+ didn't accept this token.";
pub const OFFLINE: &str =
    "Sign-in failed: Couldn't reach TCG+. Check the internet connection and try again in a while.";
const VAULT: &str =
    "Windows Credential Manager couldn't be read or written. The details are in the log.";
const NOT_SAVED: &str =
    "Couldn't save it in Windows Credential Manager. The details are in the log.";

/// Two players, ran and ana, neither signed in.
pub fn listed() -> (World, i64, i64) {
    let world = World::new();
    let [ran, ana] = ["ran", "ana"].map(|name| world.player(&[("username", name)]));
    (world, ran, ana)
}

/// Both signed in.
fn both() -> (World, i64, i64) {
    let (world, ran, ana) = listed();
    world.sign_in(ran, "token-1");
    world.sign_in(ana, "token-2");
    (world, ran, ana)
}

#[gpui::test]
fn test_each_player_card_has_its_own_tcg_plus_row(cx: &mut TestAppContext) {
    let (world, ran, ana) = listed();
    world.sign_in(ana, "token-2");
    let mut desk = Desk::open(world, cx);
    assert_eq!(desk.account(ran)["state"], "signed-out");
    let ana = desk.account(ana);
    let said = [&ana["state"], &ana["pill"]];
    assert_eq!(said, ["signed-in", "TCG+ · Signed in as Ana"]);
}

#[gpui::test]
fn test_sign_out_one_player(cx: &mut TestAppContext) {
    let (world, ran, ana) = both();
    let mut desk = Desk::open(world, cx);
    desk.act(|tab, cx| tab.sign_out(ran, cx));
    assert_eq!(desk.account(ran)["signing_out"], true);
    desk.rest();
    assert_eq!(desk.account(ran)["state"], "signed-out");
    assert_eq!(desk.account(ana)["pill"], "TCG+ · Signed in as Ana");
    let accounts = desk.world.data.model.accounts().expect("the accounts");
    assert_eq!(accounts.into_keys().collect::<Vec<_>>(), [ana]);
}

#[gpui::test]
fn test_sign_out_with_the_vault_locked_says_so(cx: &mut TestAppContext) {
    let (world, ran, _) = both();
    let mut desk = Desk::open(world, cx);
    desk.world.data.fail("sign_out", Some(Trouble::Vault));
    desk.done(|tab, cx| tab.sign_out(ran, cx));
    assert_eq!(desk.told(), [bad(NOT_SAVED)]);
    let ran = desk.account(ran);
    assert_eq!(
        json!([ran["state"], ran["signing_out"]]),
        json!(["signed-in", false])
    );
}

#[gpui::test]
fn test_deleting_a_player_signs_them_out(cx: &mut TestAppContext) {
    let (world, ran, ana) = both();
    let mut desk = Desk::open(world, cx);
    desk.act(|tab, cx| tab.ask_to_delete(Some(ran), cx));
    desk.act(|tab, cx| tab.delete(ran, cx));
    assert_eq!(desk.account(ran)["state"], "deleting");
    desk.rest();
    let token = desk.world.vault.get(&tcg_plus_token(ran));
    assert_eq!(token.as_deref(), Ok(""));
    let accounts = desk.world.data.model.accounts().expect("the accounts");
    assert!(!accounts.contains_key(&ran));
    let left = desk.said()["cards"].as_array().map(Vec::len);
    assert_eq!((left, desk.world.players().len()), (Some(1), 1));
    assert_eq!(desk.card(ana)["id"], ana);
}

#[gpui::test]
fn test_delete_keeps_the_player_when_the_vault_fails(cx: &mut TestAppContext) {
    let (world, ran, _) = both();
    let mut desk = Desk::open(world, cx);
    desk.world.data.fail("sign_out", Some(Trouble::Vault));
    desk.act(|tab, cx| tab.ask_to_delete(Some(ran), cx));
    desk.done(|tab, cx| tab.delete(ran, cx));
    assert_eq!(desk.told(), [bad(NOT_SAVED)]);
    assert_eq!(desk.world.players().len(), 2);
    assert_eq!(desk.account(ran)["state"], "asking", "to try again or keep");
}

/// The session was forgotten and the database then failed: the log, which the message sends the user to, had no error.
#[gpui::test]
fn regression_a_delete_the_database_refuses_is_logged_as_an_error_and_keeps_the_player(
    cx: &mut TestAppContext,
) {
    let (world, ran, _) = both();
    let mut desk = Desk::open(world, cx);
    for (call, trouble) in [
        ("sign_out", Trouble::Database),
        ("delete_player", Trouble::Database),
        ("delete_player", Trouble::Bug),
    ] {
        desk.world.data.fail(call, Some(trouble));
        desk.act(|tab, cx| tab.ask_to_delete(Some(ran), cx));
        let ((), log) = logs(|| desk.done(|tab, cx| tab.delete(ran, cx)));
        let why = match trouble {
            Trouble::Bug => "delete_player has a bug",
            _ => "database is locked",
        };
        let mut lines = log.lines();
        let said = lines.any(|line| line.contains("ERROR") && line.contains(why));
        assert!(said, "{call}, {trouble:?}: {log}");
        assert_eq!(desk.told(), [bad(BUG)]);
        assert_eq!(desk.world.players().len(), 2);
        assert_eq!(desk.account(ran)["state"], "asking", "to try again or keep");
        desk.world.data.fail(call, None);
    }
    desk.done(|tab, cx| tab.delete(ran, cx));
    assert_eq!(desk.world.players().len(), 1);
}

/// A locked vault is foreseen: a warning says it.
#[gpui::test]
fn unit_a_delete_the_vault_refuses_is_no_error_to_the_log(cx: &mut TestAppContext) {
    let (world, ran, _) = both();
    let mut desk = Desk::open(world, cx);
    desk.world.data.fail("sign_out", Some(Trouble::Vault));
    let delete = || desk.done(|tab, cx| tab.delete(ran, cx));
    let ((), log) = logs_at(tracing::Level::WARN, delete);
    let failed = log.lines().find(|line| line.contains("player-delete"));
    assert!(failed.is_some_and(|line| line.contains("WARN")), "{log}");
}

#[gpui::test]
fn test_players_tab_with_the_vault_locked_says_so(cx: &mut TestAppContext) {
    let (world, ran, _) = both();
    world.data.fail("accounts", Some(Trouble::Vault));
    let (mut desk, log) = logs(|| Desk::open(world, cx));
    assert_eq!(desk.told(), [bad(VAULT)]);
    assert!(log.contains("TCG+ sessions unreadable"), "{log}");
    assert_eq!(desk.account(ran)["state"], "signed-out");
}

#[gpui::test]
fn test_the_players_tab_reports_a_locked_vault_once_per_failure(cx: &mut TestAppContext) {
    let (world, _, _) = both();
    let mut desk = Desk::open(world, cx);
    let mut told = |trouble| {
        desk.world.data.fail("accounts", trouble);
        let ((), log) = logs_at(tracing::Level::WARN, || desk.refresh());
        log.matches(&format!("shown to user: {VAULT}")).count()
    };
    assert_eq!([(); 2].map(|()| told(Some(Trouble::Vault))), [1, 0]);
    assert_eq!(told(None), 0);
    assert_eq!(told(Some(Trouble::Vault)), 1);
}
