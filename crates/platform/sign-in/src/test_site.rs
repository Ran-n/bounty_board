/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.700686
+ Revised: 	2026/12/16 03:56:14.591224
*/

//! A fake TCG+ site on 127.0.0.1, for the tests of the real windows (feature `test-support`): its front page signs
//! in by itself (it puts a token in local storage) and carries a OneTrust cookie banner stand-in; its clean page is a
//! few lines of script; its event page reports the token it was opened with, calls the fake API once and renews the
//! token, then closes the window with the title bar's button; and a shop page fills itself in after loading. Every
//! request is recorded (method, path, body).

use crate::child::site::Site;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};

/// The token the front page signs in with.
pub const SIGNED_IN: &str = "local-token";
/// The token the event page renews the session to.
pub const RENEWED: &str = "renewed-token";
/// What the shop page fills itself in with.
pub const PRICE: &str = "Price $40";

/// One request the site got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub body: String,
}

/// The fake site.
pub struct TestSite {
    port: u16,
    seen: Arc<Mutex<Vec<Request>>>,
}

impl TestSite {
    /// Starts the site on a free port; it serves until the test process ends.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port on 127.0.0.1");
        let port = listener.local_addr().expect("the site's address").port();
        let seen: Arc<Mutex<Vec<Request>>> = Arc::default();
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let log = Arc::clone(&log);
                std::thread::spawn(move || serve(stream, port, &log));
            }
        });
        Self { port, seen }
    }

    /// The site as the window's settings name it: everything on 127.0.0.1.
    pub fn site(&self) -> Site {
        Site {
            url: self.url("/"),
            host: format!("127.0.0.1:{}", self.port),
            clean_path: "/js/api_url.js".to_owned(),
            api_host: format!("127.0.0.1:{}/api", self.port),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// Every request so far.
    pub fn requests(&self) -> Vec<Request> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The bodies of the requests to `path`.
    pub fn bodies(&self, path: &str) -> Vec<String> {
        self.requests()
            .into_iter()
            .filter(|r| r.path == path)
            .map(|r| r.body)
            .collect()
    }
}

fn serve(stream: TcpStream, port: u16, log: &Mutex<Vec<Request>>) {
    let Ok(read_side) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(read_side);
    let Some(request) = read_request(&mut reader) else {
        return;
    };
    let path = request
        .path
        .split('?')
        .next()
        .unwrap_or_default()
        .to_owned();
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Request {
            path: path.clone(),
            ..request
        });
    let (kind, body) = page(&path, port);
    let head = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\ncache-control: no-store\r\naccess-control-allow-origin: *\r\nconnection: close\r\n\r\n",
        body.len()
    );
    let mut stream = stream;
    let _sent = stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body.as_bytes()));
}

fn read_request(reader: &mut impl BufRead) -> Option<Request> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split(' ');
    let (method, path) = (parts.next()?.to_owned(), parts.next()?.to_owned());
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 || header == "\r\n" {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    let body = String::from_utf8_lossy(&body).into_owned();
    Some(Request { method, path, body })
}

fn page(path: &str, port: u16) -> (&'static str, String) {
    match path {
        "/" => ("text/html", FRONT.replace("{token}", SIGNED_IN)),
        "/js/api_url.js" => (
            "application/javascript",
            "const API_URL = \"/api\";\n".to_owned(),
        ),
        "/event/5" => (
            "text/html",
            EVENT
                .replace("{renewed}", RENEWED)
                .replace("{port}", &port.to_string()),
        ),
        "/shop" => ("text/html", SHOP.replace("{price}", PRICE)),
        _ => ("application/json", "{\"ok\": true}".to_owned()),
    }
}

const FRONT: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>TCG+</title><script>
window.OneTrust = {
  IsAlertBoxClosed: () => window.bbBannerDown === true,
  RejectAll: () => { window.bbBannerDown = true; fetch("/banner-rejected", { method: "POST", body: "rejected" }); },
};
</script></head><body><p>TCG+ front page</p><script>
fetch("/kept-at-load", { method: "POST", body: String(localStorage.getItem("language")) });
localStorage.setItem("language", "en");
setTimeout(() => localStorage.setItem("userToken", "{token}"), 300);
</script></body></html>"#;

const EVENT: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Event 5</title></head>
<body><p>Event 5</p><script>
fetch("/seen-token", { method: "POST", body: String(localStorage.getItem("userToken")) });
setTimeout(() => {
  const call = new XMLHttpRequest();
  call.open("POST", "http://127.0.0.1:{port}/api/user/5/register?token=SECRET");
  call.onloadend = () => {
    localStorage.setItem("userToken", "{renewed}");
    setTimeout(() => window.ipc.postMessage("close"), 1500);
  };
  call.send("ANSWER-TO-QUESTIONNAIRE");
}, 1500);
</script></body></html>"#;

const SHOP: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Shop</title></head>
<body><main id="offers"></main><script>
setTimeout(() => { document.getElementById("offers").textContent = "{price}"; }, 100);
</script></body></html>"#;
