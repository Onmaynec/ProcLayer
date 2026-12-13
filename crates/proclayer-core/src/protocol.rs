// SPDX-License-Identifier: GPL-3.0-only
use serde::{Deserialize, Serialize};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const VERSION: u32 = 1;
pub const MAX_FRAME: usize = 4096;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub protocol: u32,
    pub method: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Response {
    pub protocol: u32,
    pub ok: bool,
    pub version: String,
    pub message: String,
}

pub fn dispatch(req: Request) -> Response {
    let (ok, message) = if req.protocol != VERSION {
        (false, "unsupported protocol")
    } else {
        match req.method.as_str() {
            "ping" => (true, "pong"),
            "status" => (true, "read-only agent"),
            _ => (false, "unsupported method"),
        }
    };
    Response { protocol: VERSION, ok, version: env!("CARGO_PKG_VERSION").into(), message: message.into() }
}

pub async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> io::Result<Vec<u8>> {
    let mut header = [0; 4];
    r.read_exact(&mut header).await?;
    let size = u32::from_le_bytes(header) as usize;
    if size == 0 || size > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid frame size"));
    }
    let mut body = vec![0; size];
    r.read_exact(&mut body).await?;
    Ok(body)
}

pub async fn write_frame<W: AsyncWrite + Unpin>(w: &mut W, body: &[u8]) -> io::Result<()> {
    if body.is_empty() || body.len() > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid frame size"));
    }
    w.write_all(&(body.len() as u32).to_le_bytes()).await?;
    w.write_all(body).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unknown_method_and_version() {
        assert!(!dispatch(Request { protocol: 1, method: "terminate".into() }).ok);
        assert!(!dispatch(Request { protocol: 2, method: "ping".into() }).ok);
        assert!(dispatch(Request { protocol: 1, method: "ping".into() }).ok);
    }
    #[test]
    fn native_status_wire_contract() {
        let reply = dispatch(Request { protocol: 1, method: "status".into() });
        assert_eq!(serde_json::to_string(&reply).unwrap(), concat!(
            "{\"protocol\":1,\"ok\":true,\"version\":\"",
            env!("CARGO_PKG_VERSION"), "\",\"message\":\"read-only agent\"}"));
    }
    #[tokio::test]
    async fn frame_roundtrip() {
        let (mut a, mut b) = tokio::io::duplex(64);
        write_frame(&mut a, b"hello").await.unwrap();
        assert_eq!(read_frame(&mut b).await.unwrap(), b"hello");
    }
    #[tokio::test]
    async fn oversized_frame_rejected_before_allocating() {
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&((MAX_FRAME + 1) as u32).to_le_bytes()).await.unwrap();
        assert_eq!(read_frame(&mut b).await.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
    #[tokio::test]
    async fn truncated_frame_rejected() {
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&10u32.to_le_bytes()).await.unwrap();
        a.write_all(b"x").await.unwrap();
        drop(a);
        assert!(read_frame(&mut b).await.is_err());
    }
}
