/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.242570
+ Revised: 	2026/12/23 15:00:22.615624
*/

//! The route out against the proxy variables: [`Route::Direct`] ignores them, [`Route::Environment`] follows
//! them. Alone in its test binary, since it sets the process's environment; so it can't see the crate's own test
//! server (`testing`, built for unit tests and other crates' tests only) and keeps a small listener here.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use bounty_board_http::{Client, PROXY_VARIABLES, Route};

/// A listener that answers `ok` to every connection and reports each request line (a `CONNECT` is tunnelled to
/// the same answer).
fn listener() -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("its address").to_string();
    let (seen, told) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let line = answer(stream.expect("a connection"));
            if seen.send(line).is_err() {
                return;
            }
        }
    });
    (address, told)
}

fn answer(mut stream: TcpStream) -> String {
    let mut reader = BufReader::new(stream.try_clone().expect("the connection"));
    let line = read_head(&mut reader);
    if line.starts_with("CONNECT ") {
        stream
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .expect("the tunnel");
        read_head(&mut reader);
    }
    stream
        .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok")
        .expect("the answer");
    line
}

fn read_head(reader: &mut impl BufRead) -> String {
    let mut line = String::new();
    reader.read_line(&mut line).expect("the request line");
    let mut header = String::from("-");
    while header != "\r\n" && !header.is_empty() {
        header.clear();
        reader.read_line(&mut header).expect("a header");
    }
    line.trim_end().to_owned()
}

#[test]
fn unit_direct_ignores_the_proxy_variables_and_environment_follows_them() {
    let (site, site_seen) = listener();
    let (proxy, proxy_seen) = listener();
    // SAFETY: the only test in this binary; no other thread reads the environment while it changes.
    unsafe {
        std::env::set_var("ALL_PROXY", format!("http://{proxy}"));
        std::env::remove_var("NO_PROXY");
        std::env::remove_var("no_proxy");
    }
    let direct = Client::new(&Route::Direct).expect("a direct client");
    assert_eq!(
        direct.fetch_text(&format!("http://{site}/page")).unwrap(),
        "ok"
    );
    assert_eq!(site_seen.recv().unwrap(), "GET /page HTTP/1.1");
    assert_eq!(
        proxy_seen.try_recv(),
        Err(TryRecvError::Empty),
        "the proxy was used"
    );

    let proxied = Client::new(&Route::Environment).expect("a client on the proxy variables");
    assert_eq!(proxied.fetch_text("http://bounty.test/page").unwrap(), "ok");
    assert!(proxy_seen.recv().unwrap().contains("bounty.test"));

    // SAFETY: as above.
    unsafe {
        for name in PROXY_VARIABLES {
            std::env::remove_var(name);
        }
    }
    assert!(Client::new(&Route::Environment).is_ok(), "none set");
    let login = "user:secret";
    // SAFETY: as above.
    unsafe {
        std::env::set_var("HTTPS_PROXY", format!("http://{proxy}"));
        std::env::set_var("ALL_PROXY", format!("sock5h://{login}@127.0.0.1:9050"));
    }
    let refused = Client::new(&Route::Environment)
        .err()
        .expect("a mistyped proxy never means another one, or none")
        .to_string();
    assert!(
        refused.contains("ALL_PROXY") && !refused.contains("secret"),
        "{refused}"
    );
}
