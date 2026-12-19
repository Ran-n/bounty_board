/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:43.486138
+ Revised: 	2026/12/15 15:55:33.556464
*/

//! A credential store as python-keyring sees one (`KeyringBackend`): a password per service and user name.

use std::{any::Any, fmt};

/// Why a store refused: the kind of failure and what it said (never the secret).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendError {
    pub kind: String,
    pub detail: String,
}

impl BackendError {
    pub fn new(kind: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for BackendError {}

/// Why a password couldn't be deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteError {
    /// There was none to delete.
    NotStored,
    Failed(BackendError),
}

impl From<BackendError> for DeleteError {
    fn from(error: BackendError) -> Self {
        Self::Failed(error)
    }
}

/// A credential store (`Any`, so a test can tell which one it was given).
pub trait KeyringBackend: Any + Send + Sync {
    /// The password stored for `username` of `service`, if any.
    fn get_password(&self, service: &str, username: &str) -> Result<Option<String>, BackendError>;

    fn set_password(
        &self,
        service: &str,
        username: &str,
        password: &str,
    ) -> Result<(), BackendError>;

    fn delete_password(&self, service: &str, username: &str) -> Result<(), DeleteError>;
}
