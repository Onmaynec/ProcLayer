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


pub fn inspect(pid: u32) -> io::Result<crate::intelligence::Inspection> {
    use crate::intelligence::{Inspection, cpu_percent};
    use std::{thread, time::{Duration, Instant}};
    use windows_sys::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetProcessHandleCount, GetProcessIoCounters, IO_COUNTERS, IsWow64Process2,
            QueryFullProcessImageNameW, PROCESS_VM_READ, GetExitCodeProcess},
    };
    // Same handle throughout the sample; never reopen a possibly reused PID.
    let mut raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid) };
    if raw.is_null() {
        raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    }
    if raw.is_null() { return Err(io::Error::last_os_error()); }
    let p = OwnedHandle(raw);
    let times = || -> Option<(u64,u64,u64)> {
        let (mut c, mut e, mut k, mut u): (FILETIME,FILETIME,FILETIME,FILETIME) = unsafe { mem::zeroed() };
        (unsafe { GetProcessTimes(p.0, &mut c,&mut e,&mut k,&mut u) } != 0)
            .then(|| (filetime(c),filetime(k),filetime(u)))
    };
    let (birth,k0,u0) = times().filter(|t| t.0 != 0).ok_or_else(|| io::Error::other("process identity unavailable"))?;
    let start = Instant::now();
    let mut path = vec![0u16;32768];
    let mut len = path.len() as u32;
    let image_path = (unsafe { QueryFullProcessImageNameW(p.0,0,path.as_mut_ptr(),&mut len) } != 0)
        .then(|| String::from_utf16_lossy(&path[..len as usize]));
    let (mut machine,mut native) = (0u16,0u16);
    let architecture = (unsafe { IsWow64Process2(p.0,&mut machine,&mut native) } != 0).then(|| {
        match if machine == 0 { native } else { machine } {
            0x014c => "x86".into(), 0x8664 => "x64".into(), 0xaa64 => "arm64".into(),
            other => format!("machine_0x{other:04x}"),
        }
    });
    let mut memory: PROCESS_MEMORY_COUNTERS_EX = unsafe { mem::zeroed() };
    memory.cb = mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let memory_ok = unsafe { GetProcessMemoryInfo(p.0, (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(), memory.cb) } != 0;
    let mut handles = 0;
    let handle_count = (unsafe { GetProcessHandleCount(p.0,&mut handles) } != 0).then_some(handles);
    let mut io: IO_COUNTERS = unsafe { mem::zeroed() };
    let io_ok = unsafe { GetProcessIoCounters(p.0,&mut io) } != 0;
    thread::sleep(Duration::from_millis(250));
    let end = times();
    let elapsed = start.elapsed().as_secs_f64();
    let mut exit = 0;
    let active = unsafe { GetExitCodeProcess(p.0,&mut exit) } != 0 && exit == 259;
    let cpu = end.filter(|t| t.0 == birth && active)
        .and_then(|(_,k,u)| cpu_percent(k0.checked_add(u0)?,k.checked_add(u)?,elapsed));
    let mut unavailable = Vec::new();
    if image_path.is_none() { unavailable.push("image_path"); }
    if architecture.is_none() { unavailable.push("architecture"); }
    if !memory_ok { unavailable.push("memory"); }
    if handle_count.is_none() { unavailable.push("handle_count"); }
    if !io_ok { unavailable.push("io_counters"); }
    if cpu.is_none() { unavailable.push("cpu_sample"); }
    if end.is_none() { unavailable.push("cpu_totals"); }
    Ok(Inspection {
        pid, creation_100ns: birth.to_string(), image_path, architecture,
        working_set_bytes: memory_ok.then_some(memory.WorkingSetSize as u64),
        private_bytes: memory_ok.then_some(memory.PrivateUsage as u64),
        handle_count, io_read_bytes: io_ok.then_some(io.ReadTransferCount),
        io_write_bytes: io_ok.then_some(io.WriteTransferCount),
        cpu_kernel_100ns: end.map(|t| t.1.to_string()),
        cpu_user_100ns: end.map(|t| t.2.to_string()),
        cpu_percent_one_logical_cpu: cpu, sample_elapsed_ms: cpu.map(|_| elapsed*1000.0),
        unavailable,
    })
}

#[cfg(test)]
#[test]
fn inspect_self_has_identity_and_memory() {
    let row = inspect(std::process::id()).unwrap();
    assert!(!row.creation_100ns.is_empty());
    assert!(row.working_set_bytes.unwrap_or(0) > 0);
    assert!(row.architecture.is_some());
}
