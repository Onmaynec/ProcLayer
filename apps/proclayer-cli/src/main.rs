// SPDX-License-Identifier: GPL-3.0-only
use std::{io, process::ExitCode};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("ProcLayer: {e}"); ExitCode::FAILURE }
    }
}

async fn run() -> io::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|v| v == "--json");
    args.retain(|v| v != "--json");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["version"] | ["--version"] => {
            if json { println!("{}", serde_json::json!({"version":env!("CARGO_PKG_VERSION")})); }
            else { println!("ProcLayer {}", env!("CARGO_PKG_VERSION")); }
        }
        ["process", "list"] => {
            let processes = proclayer_core::list_processes()?;
            if json { println!("{}", serde_json::to_string_pretty(&processes).map_err(io::Error::other)?); }
            else {
                println!("{:>7} {:>7} {:>7} {:>20}  IMAGE (snapshot)", "PID", "PPID*", "THREADS", "CREATION FILETIME");
                for p in processes {
                    println!("{:>7} {:>7} {:>7} {:>20}  {}", p.pid, p.parent_pid_hint, p.thread_count_hint, p.creation_100ns.as_deref().unwrap_or("unavailable"), p.image_name_hint);
                }
                println!("* Parent PID is a snapshot hint, not a verified parent identity.");
            }
        }
        ["doctor"] => {
            let result = proclayer_core::list_processes();
            let report = serde_json::json!({
                "version":env!("CARGO_PKG_VERSION"), "os":std::env::consts::OS,
                "arch":std::env::consts::ARCH, "process_snapshot_ok":result.is_ok(),
                "process_count":result.as_ref().ok().map(Vec::len),
                "error":result.as_ref().err().map(ToString::to_string),
                "native_bridge":"not verified", "privileged_actions":false
            });
            println!("{}", serde_json::to_string_pretty(&report).map_err(io::Error::other)?);
            result?;
        }
        ["agent", "run"] => {
            #[cfg(windows)]
            proclayer_core::ipc::serve().await?;
            #[cfg(not(windows))]
            return Err(io::Error::new(io::ErrorKind::Unsupported, "Windows is required"));
        }
        ["status"] | ["ping"] => {
            #[cfg(windows)]
            {
                let reply = proclayer_core::ipc::request(words[0]).await?;
                if json { println!("{}", serde_json::to_string_pretty(&reply).map_err(io::Error::other)?); }
                else { println!("Agent {}: {}", reply.version, reply.message); }
                if !reply.ok { return Err(io::Error::other(reply.message)); }
            }
            #[cfg(not(windows))]
            return Err(io::Error::new(io::ErrorKind::Unsupported, "Windows is required"));
        }
        [] | ["help"] | ["--help"] | ["-h"] => {
            println!("ProcLayer {}\n  version [--json]\n  doctor\n  process list [--json]\n  agent run\n  status [--json]\n  ping [--json]", env!("CARGO_PKG_VERSION"));
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown command; use --help")),
    }
    Ok(())
}
