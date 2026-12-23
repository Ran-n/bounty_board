/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:17.790789
+ Revised: 	2026/12/23 15:00:13.269805
*/

//! `tests/application/test_dispatch.py`: messages composed, logged, sent on every enabled channel side by side,
//! and each delivery recorded on the alerts it carried.

use super::meeting::Meeting;
use super::world::{World, channels};
use crate::alert::Alert;
use crate::batches::BatchDelivery;
use crate::dispatch::{
    DispatchError, DispatchSetup, Dispatcher, Outgoing, PictureFinder, PlayerDelivery, compose,
};
use crate::notify::{Notifier, NotifyError};
use crate::testing::FakeNotifier;
use crate::text::AlertText;
use bounty_board_core::log_capture::logs;
use bounty_board_core::store::StoreError;
use bounty_board_core::testing::{EVENTS_URL, REG_URL, page, regional};
use bounty_board_products::testing::product;
use std::sync::Arc;

fn text() -> AlertText<'static> {
    AlertText::shared()
}

fn new_product() -> Alert {
    text().new_product(&product())
}

fn channel(name: &str) -> Arc<FakeNotifier> {
    Arc::new(FakeNotifier::new(name))
}

fn dyns(notifiers: &[&Arc<FakeNotifier>]) -> Vec<Arc<dyn Notifier>> {
    notifiers
        .iter()
        .map(|n| Arc::clone(*n) as Arc<dyn Notifier>)
        .collect()
}

fn outcomes(result: &crate::DispatchResult) -> Vec<(String, bool)> {
    result
        .deliveries
        .iter()
        .map(|d| (d.channel.clone(), d.ok))
        .collect()
}

fn pairs(list: &[(&str, bool)]) -> Vec<(String, bool)> {
    list.iter().map(|(c, ok)| ((*c).to_owned(), *ok)).collect()
}

#[test]
fn test_compose_single_uses_its_link() {
    let r = regional();
    let message = compose(
        &[text().new_regional(&crate::Tournament::regional(1, &r))],
        EVENTS_URL,
    );
    assert!(message.title.starts_with("Bounty Board: NEW REGIONAL"));
    assert_eq!(message.link, "https://reg.test/1");
}

#[test]
fn test_compose_single_carries_its_picture() {
    assert_eq!(compose(&[new_product()], EVENTS_URL).image, product().image);
    assert_eq!(
        compose(&[new_product(), text().test()], EVENTS_URL).image,
        ""
    );
}

#[test]
fn test_compose_many_batches() {
    let message = compose(
        &[text().new_event(&page(REG_URL), None), text().test()],
        EVENTS_URL,
    );
    assert_eq!(message.title, "Bounty Board: 2 event updates");
    assert_eq!(message.headlines.len(), 2);
    assert!(message.body.ends_with(&format!("All events: {EVENTS_URL}")));
}

#[test]
fn unit_a_single_alert_without_a_link_points_at_every_event() {
    assert_eq!(compose(&[text().test()], EVENTS_URL).link, EVENTS_URL);
}

#[test]
fn test_dispatch_records_each_channel_result() {
    let world = World::new();
    let good = channel("toast");
    let bad = Arc::new(FakeNotifier::new("email").failing("smtp down"));
    let off = Arc::new(FakeNotifier::new("telegram").disabled());
    let dispatcher = world.plain_dispatcher(dyns(&[&good, &bad, &off]));
    let result = dispatcher
        .dispatch(vec![text().test(), text().test()])
        .unwrap();
    assert_eq!(result.notification_ids.len(), 2);
    assert_eq!(
        outcomes(&result),
        pairs(&[("toast", true), ("email", false)])
    );
    assert_eq!(result.failures()[0].error, "smtp down");
    assert_eq!((good.sent().len(), off.sent().len()), (1, 0));
    assert!(
        world
            .notifications()
            .iter()
            .all(|n| n.deliveries.len() == 2)
    );
}

#[test]
fn test_nothing_to_dispatch() {
    let world = World::new();
    let notifier = channel("fake");
    let result = world
        .plain_dispatcher(dyns(&[&notifier]))
        .dispatch(Vec::new())
        .unwrap();
    assert!(result.notification_ids.is_empty() && notifier.sent().is_empty());
}

#[test]
fn test_no_channel_enabled_still_logs() {
    let world = World::new();
    let off = Arc::new(FakeNotifier::new("fake").disabled());
    let (result, logged) = bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || {
        world
            .plain_dispatcher(dyns(&[&off]))
            .dispatch(vec![text().test()])
    });
    assert!(result.unwrap().deliveries.is_empty());
    assert_eq!(world.notifications().len(), 1);
    assert!(
        logged.contains("no notification channel is enabled"),
        "{logged}"
    );
}

#[test]
fn test_record_only() {
    let world = World::new();
    let notifier = channel("fake");
    let dispatcher = world.plain_dispatcher(dyns(&[&notifier]));
    assert!(dispatcher.record(&[]).unwrap().is_empty());
    assert_eq!(dispatcher.record(&[text().test()]).unwrap().len(), 1);
    assert!(notifier.sent().is_empty());
}

#[test]
fn test_a_per_alert_channel_gets_one_message_per_alert() {
    let world = World::new();
    let batched = channel("email");
    let chat = Arc::new(FakeNotifier::new("telegram").per_alert());
    let batch = vec![new_product(), text().test()];
    let result = world
        .plain_dispatcher(dyns(&[&batched, &chat]))
        .dispatch(batch.clone())
        .unwrap();
    assert_eq!(batched.sent().len(), 1);
    assert_eq!(batched.sent()[0].headlines.len(), 2);
    let each: Vec<Vec<String>> = chat.sent().into_iter().map(|m| m.headlines).collect();
    let expected: Vec<Vec<String>> = batch.iter().map(|a| vec![a.headline.clone()]).collect();
    assert_eq!(each, expected);
    assert_eq!(chat.sent()[0].image, product().image);
    assert_eq!(chat.sent()[0].link, product().link);
    let names: Vec<&str> = result
        .deliveries
        .iter()
        .map(|d| d.channel.as_str())
        .collect();
    assert_eq!(names, ["email", "telegram", "telegram"]);
    assert!(
        world
            .notifications()
            .iter()
            .all(|n| channels(n) == ["email", "telegram"])
    );
}

#[test]
fn test_a_failed_alert_message_is_recorded_on_that_alert_only() {
    let world = World::new();
    let batch = vec![text().test(), new_product()];
    let chat = Arc::new(FakeNotifier::new("telegram").per_alert());
    let bad = batch[0].headline.clone();
    chat.on_send(Arc::new(move |_, message| {
        if message.headlines == [bad.clone()] {
            Err(NotifyError("photo too big".to_owned()))
        } else {
            Ok(())
        }
    }));
    let result = world
        .plain_dispatcher(dyns(&[&chat]))
        .dispatch(batch.clone())
        .unwrap();
    let oks: Vec<bool> = result.deliveries.iter().map(|d| d.ok).collect();
    assert_eq!((oks.as_slice(), chat.sent().len()), (&[false, true][..], 1));
    let notifications = world.notifications();
    let by_title = |title: &str| -> Vec<bool> {
        let record = notifications.iter().find(|n| n.title == title).unwrap();
        record.deliveries.iter().map(|d| d.ok).collect()
    };
    assert_eq!(by_title(&batch[0].headline), [false]);
    assert_eq!(by_title(&batch[1].headline), [true]);
}

#[test]
fn test_channels_are_sent_to_side_by_side_and_reported_in_their_order() {
    let world = World::new();
    let (toast, email, chat) = (channel("toast"), channel("email"), channel("telegram"));
    let meeting = Meeting::new(3);
    for notifier in [&toast, &email, &chat] {
        notifier.on_send(meeting.hook());
    }
    let dispatcher = world.plain_dispatcher(dyns(&[&toast, &email, &chat]));
    let result = dispatcher.dispatch(vec![text().test()]).unwrap();
    assert_eq!(
        outcomes(&result),
        pairs(&[("toast", true), ("email", true), ("telegram", true)])
    );
}

#[test]
fn test_a_per_alert_channel_keeps_its_messages_in_order_while_others_send() {
    let world = World::new();
    let chat = Arc::new(FakeNotifier::new("telegram").per_alert());
    let email = channel("email");
    let (first, second) = (new_product(), text().test());
    let batch = vec![first.clone(), second.clone()];
    world
        .plain_dispatcher(dyns(&[&chat, &email]))
        .dispatch(batch)
        .unwrap();
    let each: Vec<Vec<String>> = chat.sent().into_iter().map(|m| m.headlines).collect();
    assert_eq!(each, [vec![first.headline], vec![second.headline]]);
}

#[test]
fn regression_a_notifier_bug_is_recorded_and_the_other_channels_deliveries_kept() {
    // Sent side by side, a channel's bug raised out of the dispatch: the other channels' messages went out but
    // were never recorded on their alerts.
    let world = World::new();
    let broken = channel("email");
    broken.on_send(Arc::new(|_, _| panic!("notifier bug")));
    let good = channel("toast");
    let dispatcher = world.plain_dispatcher(dyns(&[&broken, &good]));
    let (result, logged) = logs(|| dispatcher.dispatch(vec![text().test()]));
    let result = result.unwrap();
    assert_eq!(
        outcomes(&result),
        pairs(&[("email", false), ("toast", true)])
    );
    assert_eq!(
        result.failures()[0].error,
        "Something went wrong inside the app. The details are in the log."
    );
    assert_eq!(good.sent().len(), 1);
    assert_eq!(world.notifications()[0].deliveries.len(), 2);
    assert!(
        logged.contains("email delivery failed") && logged.contains("notifier bug"),
        "{logged}"
    );
}

/// Player alerts whose own bug escapes: not a delivery failure, a panic.
struct PlayersDown;

impl PlayerDelivery for PlayersDown {
    fn send(&self, _outgoing: &Outgoing<'_>) -> Vec<BatchDelivery> {
        panic!("players bug")
    }

    fn send_test(
        &self,
        _id: i64,
        _outgoing: &Outgoing<'_>,
    ) -> Result<Vec<BatchDelivery>, DispatchError> {
        panic!("players bug")
    }
}

#[test]
fn regression_a_failing_job_keeps_the_other_channels_deliveries() {
    // A job that raised made `dispatch` throw before the deliveries were recorded: messages already sent got no
    // row and the Alerts log showed nothing delivered.
    let world = World::new();
    let good = channel("toast");
    let dispatcher = world
        .plain_dispatcher(dyns(&[&good]))
        .with_players(Arc::new(PlayersDown));
    let (result, logged) = logs(|| dispatcher.dispatch(vec![text().test()]));
    assert_eq!(outcomes(&result.unwrap()), pairs(&[("toast", true)]));
    assert_eq!(good.sent().len(), 1);
    assert_eq!(channels(&world.notifications()[0]), ["toast"]);
    let lines: Vec<&str> = logged
        .lines()
        .filter(|l| l.contains("bounty_board::dispatch"))
        .collect();
    assert_eq!(lines.len(), 1, "{logged}");
    assert!(
        lines[0].contains("ERROR") && lines[0].contains("players bug"),
        "{logged}"
    );
}

#[test]
fn test_no_failing_job_changes_nothing() {
    let world = World::new();
    let dispatcher = world.plain_dispatcher(dyns(&[&channel("toast")]));
    let (result, logged) = logs(|| dispatcher.dispatch(vec![text().test()]));
    result.unwrap();
    assert!(!logged.contains("bounty_board::dispatch"), "{logged}");
}

#[test]
fn unit_a_store_that_fails_fails_the_dispatch() {
    let world = World::new();
    let failure = bounty_board_core::store::StoreError::Failed("locked".to_owned());
    world.uow.fail_with(Some(failure.clone()));
    let dispatcher = world.plain_dispatcher(dyns(&[&channel("toast")]));
    assert_eq!(
        dispatcher.dispatch(vec![text().test()]),
        Err(failure.clone())
    );
    assert_eq!(
        world.dispatcher.test_player(1),
        Err(DispatchError::Store(failure))
    );
}

#[test]
fn unit_a_test_without_player_channels_sends_nothing_but_is_logged() {
    let world = World::new();
    let dispatcher = world.plain_dispatcher(dyns(&[&channel("toast")]));
    let result = dispatcher.test_player(4).unwrap();
    assert!(result.deliveries.is_empty() && result.notification_ids.len() == 1);
    assert_eq!(DispatchError::UnknownPlayer(4).to_string(), "no player 4");
}

/// The alerts were recorded, so no later check found them again: nobody heard of them.
#[test]
fn regression_alerts_go_without_pictures_when_those_cant_be_looked_up() {
    struct NoPictures;
    impl PictureFinder for NoPictures {
        fn add(&self, _: Vec<Alert>) -> Result<Vec<Alert>, StoreError> {
            Err(StoreError::Failed("locked".to_owned()))
        }
    }
    let world = World::new();
    let toast = channel("toast");
    let setup = DispatchSetup {
        notifiers: dyns(&[&toast]),
        settings: world.settings.clone(),
        clock: Arc::new(world.clock.clone()),
        fallback_link: EVENTS_URL.to_owned(),
    };
    let dispatcher = Dispatcher::new(world.uow.clone(), setup).with_pictures(Arc::new(NoPictures));
    let result = dispatcher.dispatch(vec![new_product()]).unwrap();
    assert_eq!(outcomes(&result), pairs(&[("toast", true)]));
}
