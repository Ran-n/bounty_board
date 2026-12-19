/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:23.153440
+ Revised: 	2026/12/16 03:56:13.945489
*/

//! The browser engine of the window's process: WebView2 through `wry`, in a window of the app's own made with the
//! Windows API (gpui has no web view, and `tao`'s event loop isn't needed for one window). The engine lives on the
//! thread that runs the window's message loop; the work runs on a thread of its own and reaches the engine through
//! [`Proxy`], which posts each step to that loop and waits for its answer.

pub(crate) mod proxy;
pub(crate) mod window;

pub use proxy::Proxy;

use crate::TARGET;
use crate::child::view::{Engine, EngineError, Flags, WindowSpec, Work};
use bounty_board_entries::Area;
use proxy::Host;
use std::sync::mpsc;
use std::time::Duration;
use wry::{ProxyConfig, ProxyEndpoint, WebContext, WebViewBuilder};

/// How long the app's work may take to end once its window is gone.
const WORK_WAIT: Duration = Duration::from_secs(10);
/// The address every request off this computer goes to when the window is local only: nothing listens there, so
/// they fail.
const NOWHERE: (&str, &str) = ("127.0.0.1", "9");

/// WebView2 through `wry`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WryEngine;

impl Engine for WryEngine {
    fn screens(&self) -> Vec<Area> {
        window::screens()
    }

    fn start(&self, spec: &WindowSpec, flags: &Flags, work: Work) -> Result<(), EngineError> {
        window::aware_of_dpi();
        let parent = window::Parent::create(spec, flags)?;
        let (tasks, queue) = mpsc::channel();
        let mut context = WebContext::new(Some(spec.storage.clone()));
        let mount = Mount {
            parent: &parent,
            context: &mut context,
            tasks: &tasks,
        };
        let webview = build(spec, flags, mount).map_err(|error| {
            parent.destroy();
            EngineError::new("WebView2", error)
        })?;
        proxy::install(Host {
            webview,
            queue,
            flags: flags.clone(),
        });
        parent.show(spec.showing);
        let view = Proxy::new(parent.hwnd(), tasks);
        let (done, ended) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("bounty-board-window-work".to_owned())
            .spawn(move || {
                work(&view);
                // the window's thread may have stopped waiting already: nothing listens then
                let _heard = done.send(());
            })
            .map_err(|error| EngineError::new("OSError", error))?;
        window::run_messages();
        flags.gone();
        proxy::uninstall();
        drop(context);
        // a work that panicked never says it ended: its channel just closes
        if ended.recv_timeout(WORK_WAIT) == Err(mpsc::RecvTimeoutError::Timeout) {
            tracing::error!(target: TARGET, "the window's work did not end within {} s of its window", WORK_WAIT.as_secs());
        } else if worker.join().is_err() {
            tracing::error!(target: TARGET, "the window's work ended with a panic");
        }
        Ok(())
    }
}

/// Where a web view goes: its window, its profile, and the queue of steps for the window's thread.
struct Mount<'a> {
    parent: &'a window::Parent,
    context: &'a mut WebContext,
    tasks: &'a mpsc::Sender<proxy::Task>,
}

/// The web view in its window: its profile, first page, colour, messages from the page and, when local only, a
/// proxy that refuses every request off this computer.
fn build(spec: &WindowSpec, flags: &Flags, mount: Mount<'_>) -> wry::Result<wry::WebView> {
    let Mount {
        parent,
        context,
        tasks,
    } = mount;
    let mut builder = WebViewBuilder::new_with_web_context(context)
        .with_ipc_handler(window::ipc_handler(parent.hwnd(), flags.clone()))
        .with_visible(true);
    if let Some(colour) = window::rgba(&spec.background) {
        builder = builder.with_background_color(colour);
    }
    if let Some(script) = spec.on_load.clone() {
        let (tasks, hwnd) = (tasks.clone(), parent.hwnd());
        builder = builder.with_on_page_load_handler(move |event, _url| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                let script = script.clone();
                proxy::post(hwnd, &tasks, Box::new(move |host| host.run_script(&script)));
            }
        });
    }
    if spec.local_only {
        builder = builder.with_proxy_config(ProxyConfig::Http(ProxyEndpoint {
            host: NOWHERE.0.to_owned(),
            port: NOWHERE.1.to_owned(),
        }));
    }
    builder = match (&spec.url, &spec.html) {
        (Some(url), _) => builder.with_url(url),
        (None, Some(html)) => builder.with_html(html),
        (None, None) => builder,
    };
    builder.build(parent)
}
