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


// These lists are best-effort Toolhelp snapshots, not a live or atomic view.
// Never use a snapshot row as authorization for a process/thread operation.
pub fn inspect_advanced(pid: u32) -> io::Result<crate::intelligence::AdvancedInspection> {
    use crate::intelligence::{AdvancedInspection, ThreadHint, ModuleHint, priority_name};
    use windows_sys::Win32::{
        Foundation::{ERROR_BAD_LENGTH, WAIT_TIMEOUT},
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::{
            Diagnostics::ToolHelp::{Thread32First, Thread32Next, THREADENTRY32, TH32CS_SNAPTHREAD,
                Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32},
            Threading::{GetPriorityClass, GetProcessAffinityMask, OpenProcessToken,
                WaitForSingleObject},
        },
    };
    // SYNCHRONIZE enables a reliable liveness check on the original handle.
    // 0x00100000 is the documented standard SYNCHRONIZE access right.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | 0x0010_0000, 0, pid) };
    if raw.is_null() { return Err(io::Error::last_os_error()); }
    let p = OwnedHandle(raw);
    let (mut c, mut e, mut k, mut u): (FILETIME,FILETIME,FILETIME,FILETIME) = unsafe { mem::zeroed() };
    if unsafe { GetProcessTimes(p.0,&mut c,&mut e,&mut k,&mut u) } == 0 || filetime(c) == 0 {
        return Err(io::Error::other("process identity unavailable"));
    }
    let alive = || unsafe { WaitForSingleObject(p.0,0) == WAIT_TIMEOUT };
    if !alive() { return Err(io::Error::other("process exited")); }
    let priority_class = priority_name(unsafe { GetPriorityClass(p.0) });
    let (mut pm,mut sm) = (0usize,0usize);
    let affinity = unsafe { GetProcessAffinityMask(p.0,&mut pm,&mut sm) } != 0 && pm != 0 && sm != 0;
    let token_elevated = (|| {
        let mut token: HANDLE = std::ptr::null_mut();
        if unsafe { OpenProcessToken(p.0,TOKEN_QUERY,&mut token) } == 0 { return None; }
        let token = OwnedHandle(token);
        let mut data: TOKEN_ELEVATION = unsafe { mem::zeroed() };
        let mut returned = 0;
        let size = mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = unsafe { GetTokenInformation(token.0,TokenElevation,(&mut data as *mut TOKEN_ELEVATION).cast(),size,&mut returned) } != 0;
        (ok && returned >= size).then_some(data.TokenIsElevated != 0)
    })();

    let threads_snapshot = (|| -> io::Result<Vec<ThreadHint>> {
        let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD,0) };
        if raw == INVALID_HANDLE_VALUE { return Err(io::Error::last_os_error()); }
        let snap = OwnedHandle(raw);
        let mut row: THREADENTRY32 = unsafe { mem::zeroed() };
        row.dwSize = mem::size_of::<THREADENTRY32>() as u32;
        let mut ok = unsafe { Thread32First(snap.0,&mut row) };
        let mut result = Vec::new();
        loop {
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) { break; }
                return Err(err);
            }
            if row.dwSize >= mem::size_of::<THREADENTRY32>() as u32 && row.th32OwnerProcessID == pid {
                result.push(ThreadHint { tid: row.th32ThreadID, base_priority_hint: row.tpBasePri });
                if result.len() > 16384 { return Err(io::Error::other("thread snapshot limit")); }
            }
            row.dwSize = mem::size_of::<THREADENTRY32>() as u32;
            ok = unsafe { Thread32Next(snap.0,&mut row) };
        }
        result.sort_unstable_by_key(|r| r.tid);
        Ok(result)
    })().ok();

    let modules_snapshot = (|| -> io::Result<Vec<ModuleHint>> {
        if pid == 0 { return Err(io::Error::other("invalid module target")); }
        let mut raw = INVALID_HANDLE_VALUE;
        for _ in 0..3 {
            if !alive() { return Err(io::Error::other("process exited")); }
            raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32,pid) };
            if raw != INVALID_HANDLE_VALUE { break; }
            let err = io::Error::last_os_error();
            if err.raw_os_error() != Some(ERROR_BAD_LENGTH as i32) { return Err(err); }
        }
        if raw == INVALID_HANDLE_VALUE { return Err(io::Error::other("module snapshot unavailable")); }
        let snap = OwnedHandle(raw);
        let mut row: MODULEENTRY32W = unsafe { mem::zeroed() };
        row.dwSize = mem::size_of::<MODULEENTRY32W>() as u32;
        let mut ok = unsafe { Module32FirstW(snap.0,&mut row) };
        let mut result = Vec::new();
        let decode = |buf: &[u16]| String::from_utf16_lossy(&buf[..buf.iter().position(|&x| x == 0).unwrap_or(buf.len())]);
        loop {
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) { break; }
                return Err(err);
            }
            result.push(ModuleHint { name: decode(&row.szModule), path: decode(&row.szExePath), image_size_bytes: row.modBaseSize });
            if result.len() > 16384 { return Err(io::Error::other("module snapshot limit")); }
            row.dwSize = mem::size_of::<MODULEENTRY32W>() as u32;
            ok = unsafe { Module32NextW(snap.0,&mut row) };
        }
        Ok(result)
    })().ok();
    // Discard PID-based snapshots if the original process terminated during collection.
    if !alive() { return Err(io::Error::other("process exited during advanced inspection")); }
    let mut unavailable = Vec::new();
    if priority_class.is_none() { unavailable.push("priority_class"); }
    if !affinity { unavailable.push("affinity"); }
    if token_elevated.is_none() { unavailable.push("token_elevated"); }
    if threads_snapshot.is_none() { unavailable.push("threads_snapshot"); }
    if modules_snapshot.is_none() { unavailable.push("modules_snapshot"); }
    Ok(AdvancedInspection {
        pid, creation_100ns: filetime(c).to_string(), priority_class,
        process_affinity_mask_hex: affinity.then(|| format!("0x{pm:x}")),
        system_affinity_mask_hex: affinity.then(|| format!("0x{sm:x}")),
        token_elevated, threads_snapshot, modules_snapshot, unavailable,
    })
}

#[cfg(test)]
#[test]
fn advanced_self_has_priority_and_snapshots() {
    let a = inspect_advanced(std::process::id()).unwrap();
    assert!(!a.creation_100ns.is_empty());
    assert!(a.priority_class.is_some());
    assert!(a.threads_snapshot.as_ref().is_some_and(|x| !x.is_empty()));
    assert!(a.modules_snapshot.as_ref().is_some_and(|x| !x.is_empty()));
    assert!(a.token_elevated.is_some());
}
