/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:08:00.840697
+ Revised: 	2026/12/20 01:08:00.840697
*/

//! What the server was asked.

/// One request as the server read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// The request's method (`GET`, `POST`, …).
    pub method: String,
    /// The path and query, as sent: `/api/user/event/list?game_title_id=4&…`.
    pub target: String,
    /// The host it was for, without its port (through a proxy, the one behind it).
    pub host: String,
    /// The header lines, as sent.
    pub head: String,
    pub body: Vec<u8>,
}

impl Seen {
    /// The request line: `GET /page HTTP/1.1`.
    pub fn line(&self) -> String {
        format!("{} {} HTTP/1.1", self.method, self.target)
    }

    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or_default()
    }

    /// The value of query parameter `name`, decoded.
    pub fn param(&self, name: &str) -> Option<String> {
        let (_, query) = self.target.split_once('?')?;
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    }

    /// The value of a header (any case), as sent.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    /// The body as text.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The body read as JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).expect("a JSON body")
    }
}
