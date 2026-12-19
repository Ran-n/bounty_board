/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:19.031318
+ Revised: 	2026/12/15 20:24:19.031318
*/

//! `NotificationSetup`: the channels' secrets, the Telegram chat lookup and the tests, on the fakes.

use super::world::World;
use crate::notify::{ChatFinder, NotifyError};
use crate::setup::NotificationSetup;
use bounty_board_settings::SecretVault;
use bounty_board_settings::testing::FakeVault;
use std::sync::Arc;

struct Finder(Result<String, NotifyError>);

impl ChatFinder for Finder {
    fn find_chat_id(&self) -> Result<String, NotifyError> {
        self.0.clone()
    }
}

fn setup(
    world: &World,
    vault: Arc<FakeVault>,
    found: Result<String, NotifyError>,
) -> NotificationSetup<super::world::Uow> {
    NotificationSetup::new(world.dispatcher.clone(), vault, Arc::new(Finder(found)))
}

#[test]
fn unit_the_secrets_are_saved_and_read_back() {
    let world = World::new();
    let vault = Arc::new(FakeVault::default());
    let setup = setup(&world, vault.clone(), Ok("42".to_owned()));
    assert_eq!(
        (
            setup.smtp_password().unwrap(),
            setup.telegram_token().unwrap()
        ),
        (String::new(), String::new())
    );
    setup.save_smtp_password("pw").unwrap();
    setup.save_telegram_token("tok").unwrap();
    assert_eq!(
        (
            setup.smtp_password().unwrap(),
            setup.telegram_token().unwrap()
        ),
        ("pw".to_owned(), "tok".to_owned())
    );
    assert_eq!(
        vault
            .get(bounty_board_settings::ports::TELEGRAM_TOKEN)
            .unwrap(),
        "tok"
    );
}

#[test]
fn unit_the_chat_lookup_is_the_finders() {
    let world = World::new();
    let found = setup(&world, Arc::new(FakeVault::default()), Ok("42".to_owned()));
    assert_eq!(found.find_telegram_chat(), Ok("42".to_owned()));
    let failed = setup(
        &world,
        Arc::new(FakeVault::default()),
        Err(NotifyError("offline".to_owned())),
    );
    assert_eq!(
        failed.find_telegram_chat(),
        Err(NotifyError("offline".to_owned()))
    );
}

#[test]
fn unit_a_test_goes_to_the_main_channels_and_a_player_test_to_the_player() {
    let world = World::new();
    let setup = setup(&world, Arc::new(FakeVault::default()), Ok(String::new()));
    let result = setup.send_test().unwrap();
    assert_eq!(result.notification_ids.len(), 1);
    assert_eq!(world.notifier.sent().len(), 1);
    assert_eq!(
        setup.send_player_test(77),
        Err(crate::DispatchError::UnknownPlayer(77))
    );
}
