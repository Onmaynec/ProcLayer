// SPDX-License-Identifier: GPL-3.0-only
use crate::ProcessEntry;
use serde::Serialize;
use std::{collections::{BTreeMap, BTreeSet}, io};

#[derive(Debug, Serialize)]
pub struct TreeRow {
    pub pid: u32,
    pub parent_pid_hint: u32,
    pub depth: usize,
    pub image_name_hint: String,
    pub parent_evidence: &'static str,
}

// A snapshot cannot prove ancestry: parent PID may have been reused.
pub fn tree(rows: &[ProcessEntry]) -> Vec<TreeRow> {
    let by_pid: BTreeMap<_, _> = rows.iter().map(|p| (p.pid, p)).collect();
    let mut children: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut roots = Vec::new();
    for (&pid, p) in &by_pid {
        let parent = by_pid.get(&p.parent_pid_hint);
        let chronological = parent.is_some_and(|q| {
            let time = |r: &ProcessEntry| r.creation_100ns.as_deref().and_then(|v| v.parse::<u64>().ok());
            matches!((time(q), time(p)), (Some(a), Some(b)) if a < b)
        });
        if pid != 0 && p.parent_pid_hint != 0 && pid != p.parent_pid_hint && chronological {
            children.entry(p.parent_pid_hint).or_default().push(pid);
        } else {
            roots.push(pid);
        }
    }
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for root in roots.into_iter().chain(by_pid.keys().copied()) {
        let mut stack = vec![(root, 0usize)];
        while let Some((pid, depth)) = stack.pop() {
            if !seen.insert(pid) { continue; }
            let p = by_pid[&pid];
            result.push(TreeRow {
                pid, parent_pid_hint: p.parent_pid_hint, depth,
                image_name_hint: p.image_name_hint.clone(),
                parent_evidence: if depth == 0 { "unlinked" } else { "chronological_hint" },
            });
            if let Some(kids) = children.get(&pid) {
                stack.extend(kids.iter().rev().map(|&id| (id, depth + 1)));
            }
        }
    }
    result
}

pub fn search(rows: Vec<ProcessEntry>, query: &str) -> Vec<ProcessEntry> {
    let needle = query.to_lowercase();
    rows.into_iter().filter(|p| p.image_name_hint.to_lowercase().contains(&needle)).collect()
}

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub pid: u32,
    pub creation_100ns: String,
    pub image_path: Option<String>,
    pub architecture: Option<String>,
    pub working_set_bytes: Option<u64>,
    pub private_bytes: Option<u64>,
    pub handle_count: Option<u32>,
    pub io_read_bytes: Option<u64>,
    pub io_write_bytes: Option<u64>,
    pub cpu_kernel_100ns: Option<String>,
    pub cpu_user_100ns: Option<String>,
    /// Approximate usage in units of one logical CPU; may exceed 100%.
    pub cpu_percent_one_logical_cpu: Option<f64>,
    pub sample_elapsed_ms: Option<f64>,
    pub unavailable: Vec<&'static str>,
}

pub fn inspect(pid: u32) -> io::Result<Inspection> {
    #[cfg(windows)]
    { crate::windows::inspect(pid) }
    #[cfg(not(windows))]
    { let _ = pid; Err(io::Error::new(io::ErrorKind::Unsupported, "Windows is required")) }
}

pub(crate) fn cpu_percent(before: u64, after: u64, elapsed: f64) -> Option<f64> {
    if !elapsed.is_finite() || elapsed <= 0.0 { return None; }
    Some(after.checked_sub(before)? as f64 / 10_000_000.0 / elapsed * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(pid: u32, parent: u32, time: Option<&str>) -> ProcessEntry {
        ProcessEntry { pid, parent_pid_hint: parent, image_name_hint: format!("P{pid}.EXE"),
            thread_count_hint: 1, creation_100ns: time.map(str::to_owned) }
    }
    #[test]
    fn tree_links_only_older_parent_hints() {
        let rows = [row(3, 2, Some("30")), row(2, 1, Some("20")), row(1, 0, Some("10")),
                    row(4, 3, Some("5")), row(5, 6, None), row(6, 5, None)];
        let result = tree(&rows);
        assert_eq!(result.len(), rows.len());
        assert_eq!(result.iter().find(|r| r.pid == 3).unwrap().depth, 2);
        for id in [4, 5, 6] {
            assert_eq!(result.iter().find(|r| r.pid == id).unwrap().depth, 0);
        }
    }
    #[test]
    fn search_is_case_insensitive() {
        assert_eq!(search(vec![row(10,0,None),row(11,0,None)], "p10.exe").len(), 1);
    }
    #[test]
    fn cpu_units_and_counter_reset() {
        assert_eq!(cpu_percent(0, 5_000_000, 0.25), Some(200.0));
        assert_eq!(cpu_percent(10, 9, 1.0), None);
        assert_eq!(cpu_percent(0, 10, 0.0), None);
    }
}

#[derive(Debug, Serialize)]
pub struct ThreadHint {
    pub tid: u32,
    pub base_priority_hint: i32,
}
#[derive(Debug, Serialize)]
pub struct ModuleHint {
    pub name: String,
    pub path: String,
    pub image_size_bytes: u32,
}
#[derive(Debug, Serialize)]
pub struct AdvancedInspection {
    pub pid: u32,
    pub creation_100ns: String,
    pub priority_class: Option<&'static str>,
    pub process_affinity_mask_hex: Option<String>,
    pub system_affinity_mask_hex: Option<String>,
    pub token_elevated: Option<bool>,
    pub threads_snapshot: Option<Vec<ThreadHint>>,
    pub modules_snapshot: Option<Vec<ModuleHint>>,
    pub unavailable: Vec<&'static str>,
}
pub fn inspect_advanced(pid: u32) -> io::Result<AdvancedInspection> {
    #[cfg(windows)]
    { crate::windows::inspect_advanced(pid) }
    #[cfg(not(windows))]
    { let _ = pid; Err(io::Error::new(io::ErrorKind::Unsupported, "Windows is required")) }
}

pub(crate) fn priority_name(value: u32) -> Option<&'static str> {
    match value {
        0x40 => Some("idle"), 0x4000 => Some("below_normal"), 0x20 => Some("normal"),
        0x8000 => Some("above_normal"), 0x80 => Some("high"), 0x100 => Some("realtime"),
        _ => None,
    }
}
#[cfg(test)]
#[test]
fn priority_mapping_preserves_unknown() {
    assert_eq!(priority_name(0x20), Some("normal"));
    assert_eq!(priority_name(0x100), Some("realtime"));
    assert_eq!(priority_name(0), None);
    assert_eq!(priority_name(999), None);
}
