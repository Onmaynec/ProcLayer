// SPDX-License-Identifier: GPL-3.0-only
use serde::{Deserialize, Serialize};
use std::io;

pub mod protocol;
#[cfg(windows)]
pub mod ipc;
#[cfg(windows)]
mod windows;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid_hint: u32,
    pub image_name_hint: String,
    pub thread_count_hint: u32,
    /// Windows FILETIME ticks as a decimal string; None means identity unavailable.
    pub creation_100ns: Option<String>,
}

pub fn list_processes() -> io::Result<Vec<ProcessEntry>> {
    #[cfg(windows)]
    { windows::list_processes() }
    #[cfg(not(windows))]
    { Err(io::Error::new(io::ErrorKind::Unsupported, "Windows is required")) }
}
