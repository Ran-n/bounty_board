/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.614523
+ Revised: 	2026/12/23 15:00:22.472995
*/

//! The client: one agent (connections, the proxy, the identity), the retries of reads, and the page fetch the
//! official site's and TCG+'s readers share (the Python app's `adapters/official_site/client.py`).

use std::{ffi::OsStr, fmt, sync::Arc, time::Duration};

use ureq::{RequestExt, http::header};

use crate::{
    ATTEMPTS, Error, Reason, Request, Response, Stopper, Stream, TARGET, TRANSIENT_STATUSES,
    Timeouts, USER_AGENT,
    answer::Answered,
    browser::PROXY_VARIABLES,
    redirect,
    request::Prepared,
    retry::{is_transient, pause_before, retry_after},
    safe::{one_line, safe_url},
};

/// The most redirects a request that follows them goes through (httpx's limit); one more fails it.
pub const MAX_REDIRECTS: u32 = 20;

/// How long each step of a page fetch may take.
pub const PAGE_TIMEOUT: Duration = Duration::from_secs(30);

/// How the app reaches the internet. Its `Debug` shows a proxy's address without its password.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum Route {
    /// Straight out, whatever the proxy variables say.
    Direct,
    /// Through the proxy `ALL_PROXY`, `HTTPS_PROXY` or `HTTP_PROXY` names (`NO_PROXY` honoured), as httpx reads
    /// them; straight out when none is set. The default, as in the Python app.
    #[default]
    Environment,
    /// Through this proxy: `socks5h://host:port` (the proxy resolves names), `socks5://`, `http://`, with
    /// `user:password@` when it asks for them.
    Proxy(String),
}

impl fmt::Debug for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Direct => f.write_str("Direct"),
            Self::Environment => f.write_str("Environment"),
            Self::Proxy(address) => f.debug_tuple("Proxy").field(&safe_url(address)).finish(),
        }
    }
}

type Pause = Arc<dyn Fn(Duration) + Send + Sync>;

/// The proxy the variables name, none when none is set. The first one set must hold a proxy address, or it is an error,
/// as httpx's was: ureq passes over it, to the next variable or straight out, which would show the user's own address to
/// every site without a word.
fn environment_proxy() -> Result<Option<ureq::Proxy>, Error> {
    let set = PROXY_VARIABLES.iter().find_map(|name| {
        let value = std::env::var_os(name).filter(|value| !value.is_empty())?;
        Some((name, value))
    });
    let usable = |value: &OsStr| value.to_str().is_some_and(|v| ureq::Proxy::new(v).is_ok());
    match set {
        Some((name, value)) if !usable(&value) => Err(Error::new(
            "",
            Reason::Transport(format!("{name} holds no proxy address the app can use")),
        )),
        _ => Ok(ureq::Proxy::try_from_env()),
    }
}

/// The app's one HTTP client. Clones share the connections and the [`Stopper`].
#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    stopper: Stopper,
    pause: Pause,
}

impl Client {
    /// A client on `route`; an `Err` when the proxy address, its own or the variables', can't be used.
    pub fn new(route: &Route) -> Result<Self, Error> {
        let proxy = match route {
            Route::Direct => None,
            Route::Environment => environment_proxy()?,
            Route::Proxy(address) => Some(
                ureq::Proxy::new(address)
                    .map_err(|error| Error::new(address, Reason::Transport(one_line(&error))))?,
            ),
        };
        let agent = ureq::Agent::config_builder()
            .proxy(proxy)
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            .build()
            .new_agent();
        let stopper = Stopper::default();
        let waiting = stopper.clone();
        let pause: Pause = Arc::new(move |pause| {
            waiting.wait(pause);
        });
        Ok(Self {
            agent,
            stopper,
            pause,
        })
    }

    /// The same client with another way to wait between tries (tests record the waits instead).
    pub fn with_pause(mut self, pause: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        self.pause = Arc::new(pause);
        self
    }

    /// The stop the shutdown calls; it reaches every clone of this client.
    pub fn stopper(&self) -> &Stopper {
        &self.stopper
    }

    /// Sends `request` and reads the answer whole, trying a read again as the module says. Any status is an
    /// answer; `Err` only when none came (or its body was over the limit).
    pub fn send(&self, request: &Request) -> Result<Response, Error> {
        let prepared = request.prepare()?;
        self.with_retries(request, || {
            Response::read(self.run(request, &prepared)?, request.limit)
        })
    }

    /// As [`Client::send`], but the body is left for the caller to read (a download). A try that is repeated is
    /// dropped unread, which closes its connection.
    pub fn open(&self, request: &Request) -> Result<Stream, Error> {
        let prepared = request.prepare()?;
        self.with_retries(request, || {
            Ok(Stream::new(self.run(request, &prepared)?, request.limit))
        })
    }

    /// A page's text, read as the official site and TCG+ are: the app's identity, redirects followed, any final
    /// answer outside 2xx as an error, as httpx's `raise_for_status` ([`Error::is_missing`] tells a 404 apart). The address is logged without its query, which
    /// can hold the user's position.
    pub fn fetch_text(&self, url: &str) -> Result<String, Error> {
        let request = Request::get(url)
            .header("user-agent", USER_AGENT)
            .timeouts(Timeouts::all(PAGE_TIMEOUT))
            .follow_redirects();
        match self.send(&request).and_then(Response::error_unless_success) {
            Ok(page) => {
                let size = page.bytes().len();
                tracing::debug!(target: TARGET, "fetched {} ({size} bytes)", safe_url(url));
                Ok(page.text())
            }
            Err(error) => {
                tracing::warn!(target: TARGET, "fetching {} failed: {}", error.url(), error.reason());
                Err(error)
            }
        }
    }

    /// One try: the request, and each redirect after it when it follows them (as [`crate::redirect`] says),
    /// each hop sent on its own so that a 3xx with nowhere to go comes back as the answer.
    fn run(
        &self,
        request: &Request,
        prepared: &Prepared,
    ) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        let mut hop = prepared.clone();
        let mut followed = 0;
        loop {
            let answer = self.hop(request.timeouts, &hop)?;
            let location = answer
                .headers()
                .get(header::LOCATION)
                .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned());
            let next = request
                .follow_redirects
                .then(|| redirect::next(&hop, answer.status().as_u16(), location.as_deref()))
                .transpose()?
                .flatten();
            let Some(next) = next else {
                return Ok(answer);
            };
            if followed == MAX_REDIRECTS {
                return Err(ureq::Error::TooManyRedirects);
            }
            followed += 1;
            hop = next;
        }
    }

    /// One hop: the answer as it comes, a 3xx included.
    fn hop(
        &self,
        timeouts: Timeouts,
        hop: &Prepared,
    ) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
        hop.build()
            .with_agent(&self.agent)
            .configure()
            .timeout_connect(Some(timeouts.connect))
            .timeout_per_read(Some(timeouts.read))
            .timeout_per_write(Some(timeouts.write))
            .max_redirects(0)
            .max_redirects_will_error(false)
            .build()
            .run()
    }

    /// `once` up to [`ATTEMPTS`] times for a read, once for a write or a request sent [`Request::once`]; the last try's answer or error is what
    /// comes back, as if there had been no retries.
    fn with_retries<T: Answered>(
        &self,
        request: &Request,
        once: impl Fn() -> Result<T, ureq::Error>,
    ) -> Result<T, Error> {
        let attempts = if request.method.is_read() && !request.once {
            ATTEMPTS
        } else {
            1
        };
        let shown = safe_url(request.url());
        let mut attempt = 1;
        loop {
            let outcome = once();
            let last = attempt == attempts;
            let (what, asked) = match &outcome {
                Err(error) if !last && is_transient(error) => {
                    (format!("{shown}: {}", one_line(error)), None)
                }
                Ok(answer) if !last && TRANSIENT_STATUSES.contains(&answer.status()) => {
                    let asked = (answer.status() == 429)
                        .then(|| retry_after(answer.header("retry-after")))
                        .flatten();
                    (format!("{shown}: HTTP {}", answer.status()), asked)
                }
                _ => return outcome.map_err(|error| failed(request, &error)),
            };
            if !self.wait(attempt, asked, &what) {
                return outcome.map_err(|error| failed(request, &error));
            }
            attempt += 1;
        }
    }

    /// Waits before the next try; `false` when the app is shutting down (before or during the wait).
    fn wait(&self, attempt: u32, asked: Option<Duration>, what: &str) -> bool {
        if self.stopper.is_stopped() {
            tracing::info!(target: TARGET, "{what}; not trying again, the app is shutting down");
            return false;
        }
        let pause = pause_before(attempt, asked);
        tracing::info!(
            target: TARGET,
            "{what}; trying again in {:.1} s (attempt {} of {ATTEMPTS})",
            pause.as_secs_f64(),
            attempt + 1
        );
        (self.pause)(pause);
        !self.stopper.is_stopped()
    }
}

fn failed(request: &Request, error: &ureq::Error) -> Error {
    Error::new(request.url(), Reason::Transport(one_line(error)))
}
