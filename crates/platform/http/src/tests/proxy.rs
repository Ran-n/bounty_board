/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:53.038544
+ Revised: 	2026/12/20 01:11:39.505604
*/

//! The route out through a proxy: fake SOCKS5 and HTTP proxies on 127.0.0.1 that answer for any site.

use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::mpsc::{self, Receiver},
    thread,
};

use crate::testing::{Reply, Server, read_request, write_reply};
use crate::{Client, Route};

/// A proxy that serves one connection with `serve` and reports what the client asked it for.
fn proxy(serve: fn(TcpStream) -> String) -> (SocketAddr, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("the proxy's address");
    let (asked, told) = mpsc::channel();
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the client's connection");
        asked.send(serve(stream)).expect("the test listens");
    });
    (address, told)
}

fn read_bytes(stream: &mut TcpStream, count: usize) -> Vec<u8> {
    let mut bytes = vec![0; count];
    stream.read_exact(&mut bytes).expect("the client's bytes");
    bytes
}

/// SOCKS5 without authentication: the target as the client gave it (a name, or an IPv4 address), then the
/// site's answer on the same connection.
fn socks5(mut stream: TcpStream) -> String {
    let greeting = read_bytes(&mut stream, 2);
    read_bytes(&mut stream, usize::from(greeting[1]));
    stream.write_all(&[5, 0]).expect("no authentication");
    let request = read_bytes(&mut stream, 4);
    let host = match request[3] {
        3 => {
            let length = read_bytes(&mut stream, 1)[0];
            String::from_utf8(read_bytes(&mut stream, usize::from(length))).expect("a name")
        }
        _ => format!("{:?}", read_bytes(&mut stream, 4)),
    };
    let port = read_bytes(&mut stream, 2);
    stream
        .write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        .expect("the connection is made");
    site(stream);
    format!("{host}:{}", u16::from_be_bytes([port[0], port[1]]))
}

/// The site at the end of the tunnel: reads one request, answers `ok`.
fn site(mut stream: TcpStream) {
    let asked = read_request(&mut stream).expect("the request");
    assert!(asked.is_some(), "the connection closed first");
    write_reply(&mut stream, &Reply::ok("ok")).expect("the answer");
}

#[test]
fn unit_a_socks5h_proxy_is_given_the_name_not_an_address() {
    let (address, asked) = proxy(socks5);
    let client = Client::new(&Route::Proxy(format!("socks5h://{address}"))).unwrap();
    assert_eq!(client.fetch_text("http://bounty.test/page").unwrap(), "ok");
    assert_eq!(
        asked.recv().unwrap(),
        "bounty.test:80",
        "the proxy resolves the name"
    );
}

#[test]
fn unit_an_http_proxy_carries_the_request() {
    let proxy = Server::scripted(vec![Reply::ok("ok")]);
    let client = Client::new(&Route::Proxy(proxy.origin())).unwrap();
    assert_eq!(client.fetch_text("http://bounty.test/page").unwrap(), "ok");
    assert_eq!(proxy.requests()[0].host, "bounty.test");
}

#[test]
fn unit_a_proxy_address_that_cannot_be_read_is_refused_without_its_password() {
    let Err(error) = Client::new(&Route::Proxy("ftp://user:secret@proxy.test:1".into())) else {
        panic!("an ftp proxy was accepted");
    };
    assert!(error.to_string().contains("InvalidProxyUrl"), "{error}");
    assert!(!error.to_string().contains("secret"), "{error}");
}

#[test]
fn unit_the_default_route_follows_the_proxy_variables_as_the_python_app() {
    assert_eq!(Route::default(), Route::Environment);
}
