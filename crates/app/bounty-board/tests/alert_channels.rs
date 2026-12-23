/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 20:56:27.400667
+ Revised: 	2026/12/21 20:56:27.400667
*/

//! Every alert kind of the model delivered on every channel the app has (docs/parity.md, "Alerts on every
//! channel"): Windows' toasts, e-mail and Telegram, each through the app's own notifier and the app's dispatcher, on
//! stand-ins that keep what they were handed instead of reaching Windows, a mail server or the Bot API. A test per
//! kind and channel, named after both, so the parity sign-off can name each.

#[path = "alert_channels/kinds.rs"]
mod kinds;
#[path = "alert_channels/world.rs"]
mod world;

#[path = "alert_channels/email.rs"]
mod email;
#[path = "alert_channels/telegram.rs"]
mod telegram;
#[path = "alert_channels/windows.rs"]
mod windows;

use bounty_board_alerts::{Alert, AlertKind};
use kinds::alert_of;
use world::{PHOTO, World};

/// The channel a test looks at.
#[derive(Debug, Clone, Copy)]
enum Channel {
    Windows,
    Email,
    Telegram,
}

/// The link a message about `alert` opens: its own, or the events list when it has none.
fn link_of(alert: &Alert) -> String {
    if alert.link.is_empty() {
        "https://site.test/events/".to_owned()
    } else {
        alert.link.clone()
    }
}

/// An alert of `kind` sent through every channel reached `channel` with its words and link.
fn delivered(kind: AlertKind, channel: Channel) {
    let alert = alert_of(kind);
    assert_eq!(alert.kind, kind);
    assert!(
        !alert.headline.is_empty() && !alert.detail.is_empty(),
        "{alert:?}"
    );
    let world = World::new();
    world.send(alert.clone());
    match channel {
        Channel::Windows => on_windows(&world, &alert),
        Channel::Email => by_email(&world, &alert),
        Channel::Telegram => on_telegram(&world, &alert),
    }
}

/// `text` escaped as the toast's XML carries it.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

fn on_windows(world: &World, alert: &Alert) {
    let [toast]: [String; 1] = world.toasts().try_into().expect("one toast");
    assert!(toast.contains(&xml(&alert.headline)), "{toast}");
    assert!(
        toast.contains(&format!(r#"launch="{}""#, xml(&link_of(alert)))),
        "{toast}"
    );
}

fn by_email(world: &World, alert: &Alert) {
    let [letter]: [Vec<u8>; 1] = world.letters().try_into().expect("one letter");
    let (head, body) = email::read(&letter);
    assert!(head.contains("Subject: "), "{head}");
    assert!(head.contains("To: you@mail.test"), "{head}");
    assert!(body.contains(&alert.detail), "{body}");
    assert!(body.contains(&link_of(alert)), "{body}");
}

fn on_telegram(world: &World, alert: &Alert) {
    let words = format!("{}\n\n{}", alert.headline, alert.detail);
    if alert.image.is_empty() {
        assert!(world.telegram("sendPhoto").is_empty(), "no picture to send");
        let [call] = world
            .telegram("sendMessage")
            .try_into()
            .expect("one message");
        let text = call.json()["text"].as_str().unwrap_or_default().to_owned();
        assert!(
            text.contains(&words) && text.contains(&link_of(alert)),
            "{text}"
        );
        assert_eq!(call.json()["chat_id"], "42");
        return;
    }
    let [photo] = world.telegram("sendPhoto").try_into().expect("one photo");
    let sent = photo.text();
    assert!(
        sent.contains(&words),
        "the alert is the picture's caption: {sent}"
    );
    assert!(
        photo.body.windows(PHOTO.len()).any(|bytes| bytes == PHOTO),
        "the saved picture"
    );
    assert!(
        world.telegram("sendMessage").is_empty(),
        "the caption held it all"
    );
}
