/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.139737
+ Revised: 	2026/12/16 01:05:20.003065
*/

//! The SMTP conversation with a local mail server over implicit TLS: the certificate and name checked, each step's
//! refusal told apart, nothing the server said logged.

use super::email_settings;
use super::mail_server::{Certificates, HOST, MailServer, Script};
use crate::email::{
    EmailNotifier, Letter, LettreServer, Login, MailServer as _, Server, SmtpFailure, Unreachable,
    smtp,
};
use bounty_board_alerts::{Notifier, NotifyError, PersonalNotifier};
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::Settings;
use bounty_board_settings::ports::SMTP_PASSWORD;
use std::sync::Arc;
use std::time::Duration;

/// Settings pointing at the local server on `port`.
fn local(port: u16) -> Settings {
    let mut s = email_settings();
    s.email.smtp_host = HOST.to_owned();
    s.email.smtp_port = i64::from(port);
    s
}

fn notifier(server: LettreServer) -> EmailNotifier {
    EmailNotifier::new(
        super::vault_with(SMTP_PASSWORD, "app-pass"),
        Arc::new(server),
    )
}

/// A server with its own certificate for the local address, scripted by `script`, and a notifier trusting it.
fn scripted(script: Script) -> (MailServer, EmailNotifier) {
    let certificates = Certificates::for_names(&[HOST]);
    let server = MailServer::start(&certificates, script);
    (server, notifier(LettreServer::trusting(certificates.root)))
}

/// What sending `MSG` to `ana@x.test` through `script` failed with, and what was logged.
fn failing(script: Script) -> (String, String, Vec<String>) {
    let (server, email) = scripted(script);
    let (sent, logged) = logs_at(tracing::Level::TRACE, || {
        email.send_to("ana@x.test", &super::msg(), &local(server.port()))
    });
    let NotifyError(shown) = sent.unwrap_err();
    (shown, logged, server.seen())
}

#[test]
fn unit_a_mail_goes_through_the_whole_conversation() {
    let (server, email) = scripted(Script::default());
    email.send(&super::msg(), &local(server.port())).unwrap();
    let seen = server.seen();
    assert!(seen[0].starts_with("EHLO"), "{seen:?}");
    let login = seen[1].strip_prefix("AUTH PLAIN ").unwrap();
    use base64::Engine;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(login)
        .unwrap();
    assert_eq!(decoded, b"\0me@x.test\0app-pass");
    assert_eq!(
        seen[2..4],
        [
            "MAIL FROM:<me@x.test>".to_owned(),
            "RCPT TO:<you@x.test>".to_owned()
        ]
    );
    assert_eq!(seen[4], "DATA");
    assert!(
        seen[5].contains("Subject: Bounty Board: 2 updates") && seen[5].contains("full body"),
        "{}",
        seen[5]
    );
    assert_eq!(seen[6], "QUIT");
}

#[test]
fn test_email_smtp_failure_is_notify_error() {
    let script = Script {
        login: Some("535 5.7.8 Username and Password not accepted for me@x.test"),
        ..Script::default()
    };
    let (shown, logged, _) = failing(script);
    assert!(
        shown.contains("didn't accept the address and password"),
        "{shown}"
    );
    assert!(
        !shown.contains("x.test") && !shown.contains("535"),
        "{shown}"
    ); // the error is logged
    assert!(logged.contains("SmtpAuthenticationError 535"), "{logged}");
}

#[test]
fn regression_email_refusal_log_keeps_the_addresses_out() {
    // The log used to carry the SMTP exception in full, which quotes the players' addresses.
    let refused = "550 5.1.1 <ana@x.test>: no such user";
    let cases = [
        (
            Script {
                recipient: Some(refused),
                ..Script::default()
            },
            "SmtpRecipientsRefused 550",
        ),
        (
            Script {
                sender: Some(refused),
                ..Script::default()
            },
            "SmtpSenderRefused 550",
        ),
    ];
    for (script, kind) in cases {
        let (shown, logged, _) = failing(script);
        assert!(shown.contains("refused an email address"), "{shown}");
        assert!(
            logged.contains(kind) && !logged.contains("ana@x.test"),
            "{logged}"
        );
    }
}

#[test]
fn unit_each_step_of_the_conversation_names_its_failure() {
    let cases = [
        (
            Script {
                greeting: Some("421 4.3.2 busy"),
                ..Script::default()
            },
            SmtpFailure::Connect(Unreachable::Greeting(421)),
        ),
        (
            Script {
                sender: None,
                ..Script::default()
            },
            SmtpFailure::Disconnected,
        ),
        (
            Script {
                message: Some("554 5.7.1 spam"),
                ..Script::default()
            },
            SmtpFailure::DataRefused(Some(554)),
        ),
        (
            Script {
                auth: "AUTH XOAUTH2",
                ..Script::default()
            },
            SmtpFailure::Refused(None),
        ),
    ];
    for (script, failure) in cases {
        let (shown, logged, _) = failing(script);
        assert_eq!(shown, bounty_board_i18n::t(failure.key()));
        assert!(
            logged.contains(&format!("email delivery failed: {failure}")),
            "{failure:?}: {logged}"
        );
    }
}

#[test]
fn unit_a_server_that_never_answers_is_a_timeout() {
    let certificates = Certificates::for_names(&[HOST]);
    let server = MailServer::start(
        &certificates,
        Script {
            greeting: None,
            ..Script::default()
        },
    );
    let client = LettreServer::trusting(certificates.root);
    let target = Server {
        host: HOST,
        port: server.port(),
        timeout: Duration::from_millis(300), // the wait it is handed, not one of its own
    };
    let login = Login {
        user: "me@x.test",
        password: "app-pass",
    };
    let letter = Letter {
        from: "me@x.test",
        to: "you@x.test",
        bytes: b"Subject: x\r\n\r\nbody\r\n",
    };
    let started = std::time::Instant::now();
    assert_eq!(
        client.deliver(&target, &login, &letter),
        Err(SmtpFailure::Timeout)
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(SmtpFailure::Timeout.to_string(), "TimeoutError");
}

#[test]
fn unit_a_goodbye_that_fails_still_counts_the_mail_as_sent() {
    let (server, email) = scripted(Script {
        goodbye: None,
        ..Script::default()
    });
    let (sent, logged) = logs_at(tracing::Level::WARN, || {
        email.send(&super::msg(), &local(server.port()))
    });
    sent.unwrap();
    assert!(
        logged.contains("saying goodbye to the mail server failed"),
        "{logged}"
    );
}

#[test]
fn regression_email_connection_verifies_the_servers_certificate_and_name() {
    // SMTP_SSL without a context checked neither certificate nor host name: a man in the middle read the login.
    let other = Certificates::for_names(&[HOST]);
    let trusted = Certificates::for_names(&[HOST]);
    let wrong_name = Certificates::for_names(&["mail.test"]);
    let cases = [
        (&trusted, LettreServer::trusting(other.root.clone())), // signed by a root nobody trusts
        (&wrong_name, LettreServer::trusting(wrong_name.root.clone())), // for another name
    ];
    for (certificates, client) in cases {
        let server = MailServer::start(certificates, Script::default());
        let (sent, logged) = logs_at(tracing::Level::ERROR, || {
            notifier(client).send(&super::msg(), &local(server.port()))
        });
        let NotifyError(shown) = sent.unwrap_err();
        assert!(shown.contains("Couldn't reach the mail server"), "{shown}");
        assert!(
            logged.contains("email delivery failed: SSLCertVerificationError"),
            "{logged}"
        );
        assert_eq!(server.seen(), ["no handshake"]); // never the login
    }
}

#[test]
fn test_email_default_factory_is_smtp_ssl_taking_a_context() {
    // The app's own server speaks TLS from the first byte and checks the certificate against the system's.
    let certificates = Certificates::for_names(&[HOST]);
    let server = MailServer::start(&certificates, Script::default());
    let email = EmailNotifier::smtp(super::vault_with(SMTP_PASSWORD, "app-pass"));
    let (sent, logged) = logs_at(tracing::Level::ERROR, || {
        email.send(&super::msg(), &local(server.port()))
    });
    let NotifyError(shown) = sent.unwrap_err();
    assert!(shown.contains("Couldn't reach the mail server"), "{shown}");
    assert!(
        logged.contains("email delivery failed: SSLCertVerificationError"),
        "{logged}"
    ); // the run's own root is in no system store
    assert_eq!(server.seen(), ["no handshake"]);
    assert!(email.is_enabled(&email_settings()));
}

#[test]
fn regression_an_address_lettre_would_refuse_reaches_the_server() {
    let (server, email) = scripted(Script::default());
    email
        .send_to("a.b@c..d", &super::msg(), &local(server.port()))
        .unwrap();
    let seen = server.seen();
    assert_eq!(seen[3], "RCPT TO:<a.b@c..d>");
    assert!(seen[5].contains("To: a.b@c..d"), "{}", seen[5]);
}

#[test]
fn unit_a_line_break_in_an_envelope_address_never_reaches_the_server() {
    let certificates = Certificates::for_names(&[HOST]);
    let client = LettreServer::trusting(certificates.root.clone());
    let cases = [
        (
            "me@x.test\r\nRSET",
            "you@x.test",
            SmtpFailure::SenderRefused(None),
        ),
        (
            "me@x.test",
            "you@x.test\nRSET",
            SmtpFailure::RecipientRefused(None),
        ),
    ];
    for (from, to, refused) in cases {
        let server = MailServer::start(&certificates, Script::default());
        let target = Server {
            host: HOST,
            port: server.port(),
            timeout: smtp::TIMEOUT,
        };
        let login = Login {
            user: "me@x.test",
            password: "app-pass",
        };
        let letter = Letter {
            from,
            to,
            bytes: b"Subject: x\r\n\r\nbody\r\n",
        };
        let (sent, logged) = logs_at(tracing::Level::ERROR, || {
            client.deliver(&target, &login, &letter)
        });
        assert_eq!(sent, Err(refused));
        assert!(logged.contains("a line break in the address"), "{logged}");
        assert!(!logged.contains("x.test"), "{logged}");
        assert!(!server.seen().iter().any(|line| line.contains("RSET")));
    }
}

/// What delivering to `host:port` failed with, and what the log said.
fn unreachable_at(host: &str, port: u16) -> (Result<(), SmtpFailure>, String) {
    let certificates = Certificates::for_names(&[HOST]);
    let client = LettreServer::trusting(certificates.root);
    let target = Server {
        host,
        port,
        timeout: Duration::from_secs(10),
    };
    let login = Login {
        user: "me@x.test",
        password: "app-pass",
    };
    let letter = Letter {
        from: "me@x.test",
        to: "you@x.test",
        bytes: b"Subject: x\r\n\r\nbody\r\n",
    };
    logs_at(tracing::Level::TRACE, || {
        client.deliver(&target, &login, &letter)
    })
}

/// A plain TCP server on the local address that hands each connection to `answer`.
fn bare_server(answer: fn(std::net::TcpStream)) -> u16 {
    let listener = std::net::TcpListener::bind((HOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            answer(stream);
        }
    });
    port
}

#[test]
fn unit_each_way_of_not_reaching_the_server_is_told_apart_in_the_log() {
    // Python's log named the exception: SSLCertVerificationError, SSLError, gaierror, ConnectionRefusedError,
    // SMTPConnectError 421 or another OSError; the words shown are the same for all
    let closed = std::net::TcpListener::bind((HOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let not_tls = bare_server(|mut stream| {
        use std::io::Write as _;
        let _ = stream.write_all(b"220 plain text, no TLS\r\n");
        std::thread::sleep(Duration::from_millis(500));
    });
    let hangs_up = bare_server(drop);
    let cases = [
        (
            (HOST, closed),
            Unreachable::Refused,
            "ConnectionRefusedError",
        ),
        (("bad\0host", 25), Unreachable::Lookup, "gaierror"),
        ((HOST, not_tls), Unreachable::Tls, "SSLError"),
    ];
    for ((host, port), why, name) in cases {
        let (sent, _) = unreachable_at(host, port);
        assert_eq!(sent, Err(SmtpFailure::Connect(why)), "{name}");
        let failure = SmtpFailure::Connect(why);
        assert_eq!(failure.to_string(), name);
        assert_eq!(failure.key(), "notify.email.unreachable");
    }
    // a hang-up in the handshake: its kind is the system's (an unexpected end, or an aborted or reset connection)
    let (sent, _) = unreachable_at(HOST, hangs_up);
    let Err(SmtpFailure::Connect(Unreachable::Io(kind))) = sent else {
        panic!("{sent:?}");
    };
    let failure = SmtpFailure::Connect(Unreachable::Io(kind));
    assert_eq!(failure.to_string(), format!("OSError {kind:?}"));
}

#[test]
fn unit_a_connection_failure_is_logged_as_python_named_it() {
    let (shown, logged, _) = failing(Script {
        greeting: Some("hello"),
        ..Script::default()
    });
    assert_eq!(shown, bounty_board_i18n::t("notify.email.unreachable"));
    assert!(
        logged.contains("email delivery failed: SmtpConnectError"),
        "{logged}"
    );
    assert_eq!(
        SmtpFailure::Connect(Unreachable::Certificate).to_string(),
        "SSLCertVerificationError"
    );
    assert_eq!(
        SmtpFailure::Connect(Unreachable::Greeting(421)).to_string(),
        "SmtpConnectError 421"
    );
    assert_eq!(
        SmtpFailure::Connect(Unreachable::Other).to_string(),
        "SmtpConnectError"
    );
}
