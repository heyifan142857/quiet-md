//! Local filesystem and object formats shared by history and conflict recovery.
pub mod engine;
pub mod cloud;
pub type Sha = String;

/// Why a remote call failed, sorted by what the person can do about it, so
/// the interface can say it in plain words instead of showing HTTP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No network, the host could not be found or reached, or it timed out.
    Offline(String),
    /// The sign-in is missing, expired or revoked, or lacks the permission.
    Auth(String),
    /// The repository or what was asked of it is not there (or is hidden from this sign-in).
    NotFound(String),
    /// The branch moved since the commit's parent: pull, merge, push again.
    Rejected,
    /// Too many requests; `reset` is when it lifts (Unix seconds), when known.
    RateLimited { reset: Option<u64> },
    /// The account's space or a size limit is used up (cloud sync): the
    /// message says which, for the interface to put in plain words.
    Quota(String),
    /// The service no longer speaks this app's protocol: update Quiet.
    Upgrade,
    /// The folder on this device could not be read or written.
    Local(String),
    /// An end-to-end encrypted folder this device can't open (no keys here yet, or no longer on the
    /// device list): unlock it (pair, or the recovery key). Not a sign-in problem; nothing to retry.
    Locked(String),
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Offline(m) => write!(f, "offline: {m}"),
            Error::Locked(m) => write!(f, "end-to-end encrypted, locked here: {m}"),
            Error::Auth(m) => write!(f, "not signed in or not allowed: {m}"),
            Error::NotFound(m) => write!(f, "not found: {m}"),
            Error::Rejected => write!(f, "the branch moved: pull first"),
            Error::RateLimited { reset: Some(t) } => write!(f, "rate limited until {t}"),
            Error::RateLimited { reset: None } => write!(f, "rate limited"),
            Error::Quota(m) => write!(f, "out of space: {m}"),
            Error::Upgrade => write!(f, "update Quiet to keep syncing"),
            Error::Local(m) => write!(f, "this device: {m}"),
            Error::Other(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

pub use crate::sync_base::blob_sha;

/// A path from the remote that is safe to write under the folder: relative,
/// no `.` / `..` / empty parts, nothing Windows can't name.
pub fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|p| {
            !p.is_empty() && p != "." && p != ".." && !p.ends_with(['.', ' '])
                && !p.chars().any(|c| matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
        })
}
