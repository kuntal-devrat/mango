//! Lightweight HTTP 1.1 request parser and response formatter.

use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;

/// Reads one HTTP/1.1 request from `stream`.
///
/// Returns `Ok(None)` when the peer closed the connection or sent a request
/// that cannot be framed, so the caller can answer with a 400 instead of
/// dropping the socket silently (which surfaces in clients as
/// "Remote end closed connection without response").
pub fn read_http(stream: &mut TcpStream) -> std::io::Result<Option<(String, Vec<u8>)>> {
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        let read = stream.read(&mut buffer)?;
        if read == 0 {
            return Ok(None);
        }
        data.extend_from_slice(&buffer[..read]);
        let Some(header_end) = data.windows(4).position(|window| window == b"\r\n\r\n") else {
            if data.len() > 1024 * 1024 {
                return Ok(None);
            }
            continue;
        };
        let header = String::from_utf8_lossy(&data[..header_end]).to_string();
        let content_length = header
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
        if content_length > MAX_BODY_BYTES {
            return Ok(None);
        }
        let total = header_end + 4 + content_length;
        while data.len() < total {
            let read = stream.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..read]);
        }
        let body = data[header_end + 4..total.min(data.len())].to_vec();
        return Ok(Some((header, body)));
    }
}

pub fn respond(stream: &mut TcpStream, status: u16, payload: &Value) {
    let body = payload.to_string();
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        _ => "Error",
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.flush();
}
