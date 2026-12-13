// SPDX-License-Identifier: GPL-3.0-only
use serde::{Deserialize, Serialize};
use std::io;

pub mod protocol;
pub mod intelligence;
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

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ProcessSummary {
    pub processes: usize,
    pub threads_hint: u64,
    pub known_creation_times: usize,
    pub unknown_creation_times: usize,
}

pub fn summarize(rows: &[ProcessEntry]) -> ProcessSummary {
    let known = rows.iter().filter(|p| p.creation_100ns.is_some()).count();
    ProcessSummary {
        processes: rows.len(),
        threads_hint: rows.iter().map(|p| u64::from(p.thread_count_hint)).sum(),
        known_creation_times: known,
        unknown_creation_times: rows.len() - known,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summary_does_not_invent_identity() {
        let row = |pid, threads, creation| ProcessEntry {
            pid, parent_pid_hint: 0, image_name_hint: String::new(),
            thread_count_hint: threads, creation_100ns: creation,
        };
        let rows = [row(1, 3, Some("123".into())), row(2, 7, None)];
        assert_eq!(summarize(&rows), ProcessSummary {
            processes: 2, threads_hint: 10, known_creation_times: 1, unknown_creation_times: 1,
        });
        assert_eq!(summarize(&[]).processes, 0);
    }
}
