// SPDX-License-Identifier: GPL-3.0-only
//! Read-only experimental local transport. No elevation or process actions.
use crate::{protocol::{self, Request, Response}, windows::OwnedHandle};
use std::{ffi::c_void, io, mem, os::windows::io::AsRawHandle, ptr, time::Duration};
use tokio::{io::AsyncReadExt, net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions}, time::timeout};
use windows_sys::Win32::{
    Foundation::{LocalFree, HANDLE},
    Security::{
        Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW},
        GetTokenInformation, TokenUser, TOKEN_USER, TOKEN_QUERY, SECURITY_ATTRIBUTES,
    },
    System::{
        Threading::{GetCurrentProcess, OpenProcessToken},
        RemoteDesktop::ProcessIdToSessionId,
        Pipes::{GetNamedPipeClientSessionId, GetNamedPipeServerSessionId},
    },
};

const DEADLINE: Duration = Duration::from_secs(2);
struct LocalAlloc(*mut c_void);
impl Drop for LocalAlloc {
    fn drop(&mut self) { unsafe { LocalFree(self.0); } }
}

fn session() -> io::Result<u32> {
    let mut id = 0;
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut id) } == 0 {
        Err(io::Error::last_os_error())
    } else { Ok(id) }
}

fn user_sid() -> io::Result<String> {
    let mut raw: HANDLE = ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = OwnedHandle(raw);
    let mut needed = 0u32;
    unsafe { GetTokenInformation(token.0, TokenUser, ptr::null_mut(), 0, &mut needed); }
    if needed < mem::size_of::<TOKEN_USER>() as u32 || needed > 65536 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid token size"));
    }
    let mut data = vec![0usize; (needed as usize).div_ceil(mem::size_of::<usize>())];
    if unsafe { GetTokenInformation(token.0, TokenUser, data.as_mut_ptr().cast(), needed, &mut needed) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let user = unsafe { &*data.as_ptr().cast::<TOKEN_USER>() };
    let mut sid = ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let _allocation = LocalAlloc(sid.cast());
    let mut len = 0usize;
    while len < 184 && unsafe { *sid.add(len) } != 0 { len += 1; }
    if len == 184 { return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid SID")); }
    Ok(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(sid, len) }))
}

fn endpoint(id: u32, sid: &str) -> String {
    format!(r"\\.\pipe\ProcLayer.v1.{id}.{sid}")
}

fn create(path: &str, sid: &str) -> io::Result<NamedPipeServer> {
    // Explicit user-only DACL, with local-only transport and session check below.
    let sddl: Vec<u16> = format!("D:P(A;;GA;;;{sid})").encode_utf16().chain([0]).collect();
    let mut raw = ptr::null_mut();
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut raw, ptr::null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let desc = LocalAlloc(raw);
    let mut attrs = SECURITY_ATTRIBUTES {
        nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: desc.0,
        bInheritHandle: 0,
    };
    // SECURITY_ATTRIBUTES and descriptor remain valid for the synchronous creation call.
    unsafe {
        ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).max_instances(1)
            .create_with_security_attributes_raw(path, (&mut attrs as *mut SECURITY_ATTRIBUTES).cast())
    }
}

async fn handle(pipe: &mut NamedPipeServer) -> io::Result<()> {
    let bytes = protocol::read_frame(pipe).await?;
    let req: Request = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    let response = serde_json::to_vec(&protocol::dispatch(req)).map_err(io::Error::other)?;
    protocol::write_frame(pipe, &response).await?;
    // Allow client to consume the reply before disconnecting; total exchange is bounded.
    let mut ack = [0u8];
    pipe.read_exact(&mut ack).await?;
    if ack != [1] { return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid ack")); }
    Ok(())
}

pub async fn serve() -> io::Result<()> {
    let id = session()?;
    let sid = user_sid()?;
    let pipe = create(&endpoint(id, &sid), &sid)?;
    eprintln!("ProcLayer agent ready (session {id}); Ctrl+C to stop");
    serve_until(pipe, id, tokio::signal::ctrl_c()).await
}

// Keep the production connection loop identical in the isolated lifecycle test.
async fn serve_until(
    mut pipe: NamedPipeServer,
    id: u32,
    shutdown: impl std::future::Future<Output = io::Result<()>>,
) -> io::Result<()> {
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            result = pipe.connect() => result?,
            result = &mut shutdown => { result?; return Ok(()); }
        }
        let mut peer = u32::MAX;
        let valid = unsafe { GetNamedPipeClientSessionId(pipe.as_raw_handle().cast(), &mut peer) } != 0 && peer == id;
        if valid {
            tokio::select! {
                _ = timeout(DEADLINE, handle(&mut pipe)) => {},
                result = &mut shutdown => { result?; return Ok(()); }
            }
        }
        // Client may have closed its end before disconnect; still reset the server.
        if let Err(err) = pipe.disconnect() {
            // ERROR_PIPE_NOT_CONNECTED: the client already disconnected.
            if err.raw_os_error() != Some(233) { return Err(err); }
        }
    }
}

pub async fn request(method: &str) -> io::Result<Response> {
    let id = session()?;
    let path = endpoint(id, &user_sid()?);
    request_at(id, &path, method).await
}

async fn open_client(path: &str) -> io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    // SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION: never permit impersonation.
    timeout(DEADLINE, async {
        loop {
            match ClientOptions::new().security_qos_flags(0x0011_0000).open(path) {
                Ok(pipe) => break Ok(pipe),
                // ERROR_PIPE_BUSY: the previous connection may still be resetting.
                Err(err) if err.raw_os_error() == Some(231) => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Err(err) => break Err(err),
            }
        }
    }).await.map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "IPC connect deadline exceeded"))?
}

async fn request_at(id: u32, path: &str, method: &str) -> io::Result<Response> {
    let mut pipe = open_client(path).await?;
    let mut peer = u32::MAX;
    if unsafe { GetNamedPipeServerSessionId(pipe.as_raw_handle().cast(), &mut peer) } == 0 || peer != id {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "unexpected server session"));
    }
    timeout(DEADLINE, async {
        use tokio::io::AsyncWriteExt;
        let req = Request { protocol: protocol::VERSION, method: method.into() };
        let bytes = serde_json::to_vec(&req).map_err(io::Error::other)?;
        protocol::write_frame(&mut pipe, &bytes).await?;
        let response: Response = serde_json::from_slice(&protocol::read_frame(&mut pipe).await?).map_err(io::Error::other)?;
        pipe.write_all(&[1]).await?;
        if response.protocol != protocol::VERSION {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected protocol version"));
        }
        Ok(response)
    }).await.map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "IPC deadline exceeded"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[tokio::test]
    async fn isolated_pipe_lifecycle() {
        let id = session().unwrap();
        let sid = user_sid().unwrap();
        // Never bind the production endpoint in a unit test: a real agent may
        // already be running on the developer's machine.
        let path = format!("{}-test-{}", endpoint(id, &sid), std::process::id());

        for _ in 0..2 {
            assert!(request_at(id, &path, "status").await.is_err());
            let server = create(&path, &sid).unwrap();
            assert!(create(&path, &sid).is_err(), "second server acquired endpoint");
            let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
            let task = tokio::spawn(serve_until(server, id, async move {
                stop_rx.await.map_err(io::Error::other)
            }));

            for _ in 0..3 {
                let pong = request_at(id, &path, "ping").await.unwrap();
                assert!(pong.ok);
                assert_eq!(pong.protocol, protocol::VERSION);
                assert_eq!(pong.message, "pong");
                let status = request_at(id, &path, "status").await.unwrap();
                assert!(status.ok);
                assert_eq!(status.version, env!("CARGO_PKG_VERSION"));
                assert_eq!(status.message, "read-only agent");
            }
            let unsupported = request_at(id, &path, "unknown").await.unwrap();
            assert!(!unsupported.ok);

            // Keep a connected peer open with an incomplete frame. Shutdown
            // must not require receiving a complete request or an ACK.
            let mut stalled = open_client(&path).await.unwrap();
            stalled.write_all(&[1, 0]).await.unwrap();
            stop_tx.send(()).unwrap();
            timeout(Duration::from_secs(5), task).await.unwrap().unwrap().unwrap();
            drop(stalled);
            assert!(request_at(id, &path, "status").await.is_err());
        }
    }
}
