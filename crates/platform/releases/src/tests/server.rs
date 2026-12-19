/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:49:51.554322
+ Revised: 	2026/12/15 20:49:51.554322
*/

//! A local release server on 127.0.0.1: canned replies by path (each path's replies in turn, the last one
//! repeated), what each request asked, and how often each path was asked. Nothing leaves the computer.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

/// One reply.
#[derive(Clone, Debug)]
pub(crate) enum Reply {
    /// A status, headers and a body with its length.
    Answer {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    /// A body sent in chunks, its length never said.
    Chunked(Vec<u8>),
    /// A body shorter than the length it declares, then the connection closed.
    CutShort { declared: usize, body: Vec<u8> },
}

impl Reply {
    pub(crate) fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::status(200).body(body)
    }

    pub(crate) fn status(status: u16) -> Self {
        Self::Answer {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub(crate) fn body(mut self, bytes: impl AsRef<[u8]>) -> Self {
        if let Self::Answer { body, .. } = &mut self {
            *body = bytes.as_ref().to_vec();
        }
        self
    }

    pub(crate) fn header(mut self, name: &str, value: &str) -> Self {
        if let Self::Answer { headers, .. } = &mut self {
            headers.push((name.to_owned(), value.to_owned()));
        }
        self
    }

    /// A redirect to `location`.
    pub(crate) fn redirect(location: &str) -> Self {
        Self::status(302).header("location", location)
    }
}

#[derive(Default)]
struct Routes {
    replies: HashMap<String, Vec<Reply>>,
    asked: HashMap<String, usize>,
    heads: Vec<(String, String)>,
}

/// The server; it stops listening when dropped.
pub(crate) struct Server {
    address: SocketAddr,
    routes: Arc<Mutex<Routes>>,
    done: Arc<AtomicBool>,
}

impl Server {
    pub(crate) fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = listener.local_addr().expect("the server's address");
        let routes = Arc::new(Mutex::new(Routes::default()));
        let done = Arc::new(AtomicBool::new(false));
        let (serving, stopped) = (routes.clone(), done.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let routes = serving.clone();
                thread::spawn(move || serve(stream, &routes));
            }
        });
        Self {
            address,
            routes,
            done,
        }
    }

    /// Answers `path` with `replies`, one per request, the last one repeated.
    pub(crate) fn route(&self, path: &str, replies: Vec<Reply>) -> &Self {
        lock(&self.routes).replies.insert(path.to_owned(), replies);
        self
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// How often `path` was asked for.
    pub(crate) fn asked(&self, path: &str) -> usize {
        lock(&self.routes).asked.get(path).copied().unwrap_or(0)
    }

    /// Every request's path and header lines, in the order they came.
    pub(crate) fn heads(&self) -> Vec<(String, String)> {
        lock(&self.routes).heads.clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.done.store(true, Ordering::SeqCst);
        drop(TcpStream::connect(self.address));
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn serve(stream: TcpStream, routes: &Mutex<Routes>) {
    let mut reader = BufReader::new(stream.try_clone().expect("the connection"));
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let path = target.split('?').next().unwrap_or(target).to_owned();
    let mut head = String::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
            break;
        }
        head.push_str(&header);
    }
    let reply = {
        let mut routes = lock(routes);
        routes.heads.push((path.clone(), head));
        let count = routes.asked.entry(path.clone()).or_insert(0);
        *count += 1;
        let index = *count - 1;
        routes
            .replies
            .get(&path)
            .map(|replies| replies[index.min(replies.len() - 1)].clone())
            .unwrap_or_else(|| Reply::status(404))
    };
    write(stream, reply);
}

fn write(mut stream: TcpStream, reply: Reply) {
    let (head, body) = match reply {
        Reply::Answer {
            status,
            headers,
            body,
        } => {
            let mut head = format!(
                "HTTP/1.1 {status} Status\r\ncontent-length: {}\r\n",
                body.len()
            );
            for (name, value) in headers {
                head.push_str(&format!("{name}: {value}\r\n"));
            }
            (head, body)
        }
        Reply::Chunked(body) => {
            let mut chunked = Vec::new();
            for piece in body.chunks(1000) {
                chunked.extend_from_slice(format!("{:x}\r\n", piece.len()).as_bytes());
                chunked.extend_from_slice(piece);
                chunked.extend_from_slice(b"\r\n");
            }
            chunked.extend_from_slice(b"0\r\n\r\n");
            (
                "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n".to_owned(),
                chunked,
            )
        }
        Reply::CutShort { declared, body } => (
            format!("HTTP/1.1 200 OK\r\ncontent-length: {declared}\r\n"),
            body,
        ),
    };
    let head = format!("{head}connection: close\r\n\r\n");
    // A client that stopped reading (a cancelled download) closes the connection under the write: not an error.
    if stream.write_all(head.as_bytes()).is_ok() {
        drop(stream.write_all(&body));
    }
}
