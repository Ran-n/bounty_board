/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 01:05:20.411067
+ Revised: 	2026/12/16 01:05:20.411067
*/

//! Why the mail server couldn't be reached, told apart as Python's exceptions told it in the log: the certificate
//! (`SSLCertVerificationError`), the secure connection (`SSLError`), the name lookup (`gaierror`), a refused
//! connection (`ConnectionRefusedError`), a refusing greeting (`SMTPConnectError` and its code) or another fault of
//! the connection (an `OSError`). The words shown are the same for all: the server couldn't be reached.

use std::fmt;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};

/// What kept the connection from being made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreachable {
    /// The server's certificate, or the name it is for, failed the check.
    Certificate,
    /// The secure connection failed otherwise.
    Tls,
    /// The server's name couldn't be looked up.
    Lookup,
    /// Nothing took the connection on that port.
    Refused,
    /// The server greeted with this refusal code.
    Greeting(u16),
    /// Another fault of the connection, by its kind.
    Io(io::ErrorKind),
    /// A greeting that wasn't SMTP.
    Other,
}

impl Unreachable {
    /// What a failed connection was, from `lettre`'s error.
    pub(super) fn of(error: &lettre::transport::smtp::Error, code: Option<u16>) -> Self {
        if let Some(code) = code {
            return Self::Greeting(code);
        }
        let source = std::error::Error::source(error);
        let fault = source.and_then(|source| source.downcast_ref::<io::Error>());
        let inner = fault
            .and_then(|fault| fault.get_ref())
            .map(|inner| inner as _)
            .or(source);
        match inner.and_then(|inner| inner.downcast_ref::<rustls::Error>()) {
            Some(rustls::Error::InvalidCertificate(_)) => return Self::Certificate,
            Some(_) => return Self::Tls,
            None if error.is_tls() => return Self::Tls,
            None => {}
        }
        match fault.map(io::Error::kind) {
            Some(io::ErrorKind::ConnectionRefused) => Self::Refused,
            Some(kind) => Self::Io(kind),
            None => Self::Other,
        }
    }
}

impl fmt::Display for Unreachable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Certificate => f.write_str("SSLCertVerificationError"),
            Self::Tls => f.write_str("SSLError"),
            Self::Lookup => f.write_str("gaierror"),
            Self::Refused => f.write_str("ConnectionRefusedError"),
            Self::Greeting(code) => write!(f, "SmtpConnectError {code}"),
            Self::Io(kind) => write!(f, "OSError {kind:?}"),
            Self::Other => f.write_str("SmtpConnectError"),
        }
    }
}

/// The addresses of `host`, looked up here so a failed lookup is told from a failed connection.
pub(super) fn addresses(host: &str, port: u16) -> Result<Vec<SocketAddr>, Unreachable> {
    let found: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|_| Unreachable::Lookup)?
        .collect();
    if found.is_empty() {
        return Err(Unreachable::Lookup);
    }
    Ok(found)
}
