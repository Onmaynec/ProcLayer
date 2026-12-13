// SPDX-License-Identifier: GPL-3.0-only
use crate::ProcessEntry;
use std::{io, mem, time::{SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, FILETIME, ERROR_NO_MORE_FILES},
    System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        Threading::{OpenProcess, GetProcessTimes, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

pub(crate) struct OwnedHandle(pub HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0); }
    }
}

fn filetime(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

fn creation(pid: u32, started: u64) -> Option<String> {
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() { return None; }
    let process = OwnedHandle(raw);
    let (mut c, mut e, mut k, mut u): (FILETIME, FILETIME, FILETIME, FILETIME) =
        unsafe { mem::zeroed() };
    if unsafe { GetProcessTimes(process.0, &mut c, &mut e, &mut k, &mut u) } == 0 {
        return None;
    }
    let ticks = filetime(c);
    // Conservative: a process born after collection began may be a reused PID.
    (ticks != 0 && ticks <= started).then(|| ticks.to_string())
}

pub fn list_processes() -> io::Result<Vec<ProcessEntry>> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    let started = 116_444_736_000_000_000u64
        .saturating_add(u64::try_from(elapsed.as_nanos() / 100).unwrap_or(u64::MAX));
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE { return Err(io::Error::last_os_error()); }
    let snapshot = OwnedHandle(raw);
    let mut item: PROCESSENTRY32W = unsafe { mem::zeroed() };
    item.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snapshot.0, &mut item) };
    let mut result = Vec::new();
    loop {
        if ok == 0 {
            let err = io::Error::last_os_error();
            if err.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) { break; }
            return Err(err);
        }
        let end = item.szExeFile.iter().position(|&c| c == 0).unwrap_or(item.szExeFile.len());
        result.push(ProcessEntry {
            pid: item.th32ProcessID,
            parent_pid_hint: item.th32ParentProcessID,
            image_name_hint: String::from_utf16_lossy(&item.szExeFile[..end]),
            thread_count_hint: item.cntThreads,
            creation_100ns: creation(item.th32ProcessID, started),
        });
        ok = unsafe { Process32NextW(snapshot.0, &mut item) };
    }
    result.sort_unstable_by_key(|p| p.pid);
    Ok(result)
}

#[cfg(test)]
mod tests {
    #[test]
    fn snapshot_contains_current_process() {
        let rows = super::list_processes().unwrap();
        let current = rows.iter().find(|p| p.pid == std::process::id()).unwrap();
        assert!(current.creation_100ns.is_some());
        assert!(!current.image_name_hint.is_empty());
    }
}
