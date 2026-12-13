// SPDX-License-Identifier: GPL-3.0-only
use std::{io::{self, Write}, process::ExitCode};

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("ProcLayer: {e}"); ExitCode::FAILURE }
    }
}

async fn run() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["menu"] { return menu().await; }
    run_command(args).await
}

async fn menu() -> io::Result<()> {
    loop {
        println!("\nProcLayer {} | Foundation\n1. Process summary\n2. Process list\n3. Core diagnostic\n4. Agent status\n5. Exit\n6. Process tree", env!("CARGO_PKG_VERSION"));
        print!("> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 { return Ok(()); }
        let words: &[&str] = match line.trim() {
            "1" => &["process", "summary"],
            "2" => &["process", "list"],
            "3" => &["doctor"],
            "4" => &["status"],
            "6" => &["process", "tree"],
            "5" | "q" | "exit" => return Ok(()),
            _ => { eprintln!("Unknown choice"); continue; }
        };
        if let Err(e) = run_command(words.iter().map(|s| s.to_string()).collect()).await {
            eprintln!("ProcLayer: {e}");
        }
    }
}

async fn run_command(mut args: Vec<String>) -> io::Result<()> {
    let json = args.iter().any(|v| v == "--json");
    args.retain(|v| v != "--json");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["version"] | ["--version"] => {
            if json { println!("{}", serde_json::json!({"version":env!("CARGO_PKG_VERSION")})); }
            else { println!("ProcLayer {}", env!("CARGO_PKG_VERSION")); }
        }
        ["process", "tree"] => {
            let rows = proclayer_core::intelligence::tree(&proclayer_core::list_processes()?);
            if json { println!("{}", serde_json::to_string_pretty(&rows).map_err(io::Error::other)?); }
            else {
                for row in rows {
                    println!("{}{} [{}] ({})", "  ".repeat(row.depth.min(48)), row.image_name_hint, row.pid, row.parent_evidence);
                }
            }
        }
        ["process", "find", query] => {
            let rows = proclayer_core::intelligence::search(proclayer_core::list_processes()?,query);
            if json { println!("{}", serde_json::to_string_pretty(&rows).map_err(io::Error::other)?); }
            else { for row in rows { println!("{:>7} {}", row.pid, row.image_name_hint); } }
        }
        ["process", "advanced", pid] => {
            let pid = pid.parse::<u32>().map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"invalid PID"))?;
            let result = proclayer_core::intelligence::inspect_advanced(pid)?;
            println!("{}", serde_json::to_string_pretty(&result).map_err(io::Error::other)?);
        }
        ["process", "inspect", pid] => {
            let pid = pid.parse::<u32>().map_err(|_| io::Error::new(io::ErrorKind::InvalidInput,"invalid PID"))?;
            let result = proclayer_core::intelligence::inspect(pid)?;
            // JSON also serves as a readable, explicit null-preserving report.
            println!("{}", serde_json::to_string_pretty(&result).map_err(io::Error::other)?);
        }
        ["process", "summary"] => {
            let rows = proclayer_core::list_processes()?;
            let s = proclayer_core::summarize(&rows);
            if json { println!("{}", serde_json::to_string_pretty(&s).map_err(io::Error::other)?); }
            else {
                println!("Processes: {} | Threads (snapshot): {} | Known creation times: {} | Unknown: {}",
                    s.processes, s.threads_hint, s.known_creation_times, s.unknown_creation_times);
            }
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
                if reply.version != env!("CARGO_PKG_VERSION") { return Err(io::Error::other("agent release mismatch")); }
            }
            #[cfg(not(windows))]
            return Err(io::Error::new(io::ErrorKind::Unsupported, "Windows is required"));
        }
        [] | ["help"] | ["--help"] | ["-h"] => {
            println!("ProcLayer {}\n  version [--json]\n  menu\n  doctor\n  process summary [--json]\n  process list [--json]\n  process tree [--json]\n  process find <name> [--json]\n  process inspect <pid> [--json]\n  process advanced <pid> [--json]\n  agent run\n  status [--json]\n  ping [--json]", env!("CARGO_PKG_VERSION"));
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "unknown command; use --help")),
    }
    Ok(())
}
