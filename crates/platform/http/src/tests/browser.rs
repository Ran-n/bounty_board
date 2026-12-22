/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 11:44:53.251576
+ Revised: 	2026/12/22 13:21:51.862969
*/

//! `BrowserRoute`: the web windows' way out from the proxy variables, the client's order and `NO_PROXY` kept.

use super::logs::logged;
use crate::{BrowserProxy, BrowserRoute};

/// The variables `pairs` set, and none else.
fn reading(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    move |name| {
        pairs
            .iter()
            .find(|(set, _)| set == name)
            .map(|(_, value)| value.clone())
    }
}

fn route(pairs: &[(&str, &str)]) -> BrowserRoute {
    BrowserRoute::from_variables(reading(pairs))
}

fn proxy(server: &str, host: &str) -> BrowserProxy {
    BrowserProxy {
        server: server.to_owned(),
        host: host.to_owned(),
        bypass: Vec::new(),
        names_on_proxy: false,
    }
}

#[test]
fn unit_no_proxy_variable_keeps_the_systems_proxy() {
    assert_eq!(route(&[]), BrowserRoute::System);
    assert_eq!(route(&[("NO_PROXY", "example.com")]), BrowserRoute::System);
    assert!(BrowserRoute::System.switches().is_empty());
}

#[test]
fn unit_the_variables_are_read_in_the_clients_order() {
    let all = [
        ("HTTP_PROXY", "http://plain.test:3128"),
        ("HTTPS_PROXY", "http://secure.test:8080"),
        ("ALL_PROXY", "socks5://all.test:1080"),
    ];
    assert_eq!(
        route(&all),
        BrowserRoute::Proxy(proxy("socks5://all.test:1080", "all.test"))
    );
    assert_eq!(
        route(&all[..2]),
        BrowserRoute::Proxy(proxy("http://secure.test:8080", "secure.test"))
    );
    assert_eq!(
        route(&[("http_proxy", "127.0.0.1:3128")]),
        BrowserRoute::Proxy(proxy("http://127.0.0.1:3128", "127.0.0.1")),
        "no scheme is http, as for the client"
    );
}

#[test]
fn unit_a_variable_that_is_no_proxy_address_is_passed_over_and_logged() {
    let (found, logged) = logged(|| {
        route(&[
            ("ALL_PROXY", "fakeproto://nowhere.test"),
            ("HTTPS_PROXY", "https://secure.test:8443"),
        ])
    });
    assert_eq!(
        found,
        BrowserRoute::Proxy(proxy("https://secure.test:8443", "secure.test"))
    );
    assert!(logged.contains("ALL_PROXY is no proxy address"), "{logged}");
}

#[test]
fn unit_switches_of_a_proxy_keep_webrtc_on_it_and_pass_no_proxy_as_the_bypass_list() {
    let found = route(&[
        ("HTTPS_PROXY", "http://10.0.0.2:3128"),
        (
            "NO_PROXY",
            " Intranet.test, .corp.test,*shop.test,192.168.,10.1.*,,bad host",
        ),
    ]);
    assert_eq!(
        found.switches(),
        [
            "--proxy-server=http://10.0.0.2:3128",
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
            "--proxy-bypass-list=intranet.test;*.corp.test;*shop.test;192.168.*;10.1.*",
        ]
    );
}

#[test]
fn unit_no_proxy_star_goes_straight_out() {
    let found = route(&[("ALL_PROXY", "http://p.test:1"), ("no_proxy", "a.test, *")]);
    assert_eq!(found, BrowserRoute::Direct);
    assert_eq!(found.switches(), ["--no-proxy-server"]);
}

#[test]
fn unit_socks5h_leaves_every_name_to_the_proxy_but_its_own_and_the_bypassed_ones() {
    let found = route(&[
        ("ALL_PROXY", "socks5h://tor.test:9050"),
        ("NO_PROXY", ".lan"),
    ]);
    assert_eq!(
        found.switches(),
        [
            "--proxy-server=socks5://tor.test:9050",
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
            "--proxy-bypass-list=*.lan",
            "--host-resolver-rules=\"MAP * ~NOTFOUND , EXCLUDE tor.test , EXCLUDE localhost , EXCLUDE *.lan\"",
        ]
    );
    let socks5 = route(&[("ALL_PROXY", "socks5://tor.test:9050")]);
    assert_eq!(
        socks5,
        BrowserRoute::Proxy(proxy("socks5://tor.test:9050", "tor.test"))
    );
    assert_eq!(
        route(&[("ALL_PROXY", "socks4a://s.test:1080")]),
        BrowserRoute::Proxy(proxy("socks4://s.test:1080", "s.test"))
    );
}

#[test]
fn unit_a_proxys_password_is_left_out_and_never_logged() {
    let (found, logged) = logged(|| route(&[("HTTPS_PROXY", "http://me:pw@p.test:8080")]));
    assert_eq!(
        found,
        BrowserRoute::Proxy(proxy("http://p.test:8080", "p.test"))
    );
    assert!(
        !logged.contains(":pw@") && !logged.contains("me:"),
        "{logged}"
    );
    assert!(
        logged.contains("takes a password the web windows can't give it"),
        "{logged}"
    );
    assert!(
        logged.contains("web windows go through http://p.test:8080 (HTTPS_PROXY)"),
        "{logged}"
    );
}

#[test]
fn unit_an_ipv6_proxy_is_written_in_brackets() {
    let found = route(&[("ALL_PROXY", "http://[::1]:3128")]);
    let BrowserRoute::Proxy(proxy) = found else {
        panic!("{found:?}");
    };
    assert_eq!(proxy.server, "http://[::1]:3128");
}
