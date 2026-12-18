//! The local history reader.
use anyhow::Result;
use std::collections::{BTreeMap, HashMap};

/// One point of the source's history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    /// Milliseconds since 1970.
    pub time_ms: u64,
    /// Who wrote it (你, Claude Code …), or empty: the device then.
    pub author: String,
    pub device: String,
    pub device_name: String,
    pub message: String,
}

/// Where a history comes from: the cloud's log (`remote::cloud`), and later
/// the local history (history-and-sync.md §5).
pub trait Source {
    /// Every commit, oldest first.
    fn commits(&self) -> Result<Vec<Commit>>;
    /// `commit`'s files: path → blob id; an empty folder as its path with a trailing `/`.
    fn files(&self, commit: &str) -> Result<BTreeMap<String, String>>;
    /// Contents by blob id; an id missing from the answer is gone from the source.
    fn blobs(&self, shas: &[String]) -> Result<HashMap<String, Vec<u8>>>;
}
