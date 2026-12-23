/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:23.314815
+ Revised: 	2026/12/15 20:31:37.099776
*/

//! A local mail server for the email tests: implicit TLS with a certificate made for the run (signed by a root
//! made for the run too), then the SMTP conversation a test scripts, each command it got recorded.

use lettre::transport::smtp::client::Certificate;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair, KeyUsagePurpose};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The host the tests connect to (an address, so no name lookup tries IPv6 first).
pub(super) const HOST: &str = "127.0.0.1";

/// A root and a server certificate it signed for `names`.
pub(super) struct Certificates {
    pub(super) root: Certificate,
    config: Arc<ServerConfig>,
}

impl Certificates {
    pub(super) fn for_names(names: &[&str]) -> Self {
        let mut params = CertificateParams::new(Vec::<String>::new()).expect("root parameters");
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::DigitalSignature,
        ];
        let root = CertifiedIssuer::self_signed(params, KeyPair::generate().expect("a root key"))
            .expect("a root");
        let key = KeyPair::generate().expect("a server key");
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        let leaf = CertificateParams::new(names)
            .expect("server parameters")
            .signed_by(&key, &root)
            .expect("signed");
        let chain: Vec<CertificateDer<'static>> = vec![leaf.der().clone()];
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("TLS versions")
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .expect("the server's certificate");
        Self {
            root: Certificate::from_der(root.der().to_vec()).expect("the root for lettre"),
            config: Arc::new(config),
        }
    }
}

/// How the server answers each step: a reply line, or `None` to hang up instead.
#[derive(Clone)]
pub(super) struct Script {
    pub(super) greeting: Option<&'static str>,
    pub(super) login: Option<&'static str>,
    pub(super) sender: Option<&'static str>,
    pub(super) recipient: Option<&'static str>,
    pub(super) message: Option<&'static str>,
    pub(super) auth: &'static str,
    pub(super) goodbye: Option<&'static str>,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            greeting: Some("220 localhost ESMTP ready"),
            login: Some("235 2.7.0 Accepted"),
            sender: Some("250 2.1.0 OK"),
            recipient: Some("250 2.1.5 OK"),
            message: Some("250 2.0.0 OK queued"),
            auth: "AUTH PLAIN LOGIN",
            goodbye: Some("221 2.0.0 Bye"),
        }
    }
}

/// The connections served to their end, and a signal at each one's end.
type Served = Arc<(Mutex<usize>, Condvar)>;

pub(super) struct MailServer {
    address: SocketAddr,
    seen: Arc<Mutex<Vec<String>>>,
    served: Served,
}

impl MailServer {
    /// Serves one connection after another with `certificates` and `script`.
    pub(super) fn start(certificates: &Certificates, script: Script) -> Self {
        let listener = TcpListener::bind((HOST, 0)).expect("a free port");
        let address = listener.local_addr().expect("the server's address");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let served: Served = Arc::default();
        let (log, config, ends) = (
            Arc::clone(&seen),
            Arc::clone(&certificates.config),
            Arc::clone(&served),
        );
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, config, script) = (Arc::clone(&log), Arc::clone(&config), script.clone());
                let ends = Arc::clone(&ends);
                thread::spawn(move || {
                    serve(stream, config, &script, &log);
                    let (count, signal) = &*ends;
                    *count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
                    signal.notify_all();
                });
            }
        });
        Self {
            address,
            seen,
            served,
        }
    }

    pub(super) fn port(&self) -> u16 {
        self.address.port()
    }

    /// The commands the server got, `DATA`'s message as one entry, and `no handshake` for a connection whose TLS
    /// handshake failed.
    pub(super) fn seen(&self) -> Vec<String> {
        let (count, signal) = &*self.served;
        let count = count.lock().unwrap_or_else(PoisonError::into_inner);
        // the client may give up before the server has noted why: wait for its connection to end (5 s at most)
        let (count, _) = signal
            .wait_timeout_while(count, Duration::from_secs(5), |served| *served == 0)
            .unwrap_or_else(PoisonError::into_inner);
        drop(count);
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn serve(stream: TcpStream, config: Arc<ServerConfig>, script: &Script, log: &Mutex<Vec<String>>) {
    let note = |line: String| {
        log.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line)
    };
    let Ok(connection) = ServerConnection::new(config) else {
        return;
    };
    let mut tls = StreamOwned::new(connection, stream);
    while tls.conn.is_handshaking() {
        if tls.conn.complete_io(&mut tls.sock).is_err() {
            note("no handshake".to_owned());
            return;
        }
    }
    let Some(greeting) = script.greeting else {
        // silent: held open until the client gives up
        let _ = std::io::Read::read(&mut tls, &mut [0; 1]);
        return;
    };
    if reply(&mut tls, greeting).is_err() {
        return;
    }
    let mut reader = BufReader::new(tls);
    converse(&mut reader, script, &note);
}

type Tls = StreamOwned<ServerConnection, TcpStream>;

fn reply(tls: &mut Tls, line: &str) -> std::io::Result<()> {
    tls.write_all(format!("{line}\r\n").as_bytes())?;
    tls.flush()
}

/// Answers command after command until `QUIT`, a hang-up or a closed connection.
fn converse(reader: &mut BufReader<Tls>, script: &Script, note: &dyn Fn(String)) {
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let command = line.trim_end().to_owned();
        note(command.clone());
        let upper = command.to_uppercase();
        let answer = if upper.starts_with("EHLO") {
            Some(format!("250-localhost\r\n250 {}", script.auth))
        } else if upper.starts_with("AUTH") {
            script.login.map(str::to_owned)
        } else if upper.starts_with("MAIL") {
            script.sender.map(str::to_owned)
        } else if upper.starts_with("RCPT") {
            script.recipient.map(str::to_owned)
        } else if upper == "DATA" {
            data(reader, note).and(script.message).map(str::to_owned)
        } else if upper == "QUIT" {
            if let Some(goodbye) = script.goodbye {
                let _ = reply(reader.get_mut(), goodbye);
            }
            return;
        } else {
            Some("502 5.5.2 Unknown".to_owned())
        };
        let Some(answer) = answer else { return };
        if reply(reader.get_mut(), &answer).is_err() {
            return;
        }
    }
}

/// Reads the message after `DATA` up to its lone dot; `None` when the connection closed first.
fn data(reader: &mut BufReader<Tls>, note: &dyn Fn(String)) -> Option<()> {
    reply(reader.get_mut(), "354 Go ahead").ok()?;
    let mut message = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == ".\r\n" {
            note(message);
            return Some(());
        }
        message.push_str(&line);
    }
}
