use super::super::Sha;
use serde::{Serialize, Deserialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersion {
    pub commit: Sha,
    /// None: removed in this commit.
    pub sha: Option<Sha>,
    pub size: u64,
    pub time: u64,
    pub device_name: String,
}
