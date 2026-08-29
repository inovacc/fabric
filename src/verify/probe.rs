use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use super::VerifyError;

const MAX_RESPONSE_BYTES: u64 = 1024 * 1024;

pub(crate) struct HttpResponse {
    pub(crate) status_code: u16,
    pub(crate) body: Vec<u8>,
}

pub(crate) fn request(
    address: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<HttpResponse, VerifyError> {
    let mut stream = TcpStream::connect_timeout(&address, timeout)
        .map_err(|error| VerifyError::new("VERIFY.HTTP.CONNECT_FAILED", error.to_string()))?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|error| VerifyError::new("VERIFY.HTTP.TIMEOUT_SETUP_FAILED", error.to_string()))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|error| VerifyError::new("VERIFY.HTTP.TIMEOUT_SETUP_FAILED", error.to_string()))?;

    let body = body.unwrap_or_default();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if !body.is_empty() {
        head.push_str("Content-Type: application/json\r\n");
    }
    head.push_str("\r\n");
    stream
        .write_all(head.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|error| VerifyError::new("VERIFY.HTTP.WRITE_FAILED", error.to_string()))?;

    let mut bytes = Vec::new();
    stream
        .take(MAX_RESPONSE_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| VerifyError::new("VERIFY.HTTP.READ_FAILED", error.to_string()))?;
    parse_response(&bytes)
}

fn parse_response(bytes: &[u8]) -> Result<HttpResponse, VerifyError> {
    let split = bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| {
            VerifyError::new(
                "VERIFY.HTTP.MALFORMED_RESPONSE",
                "response did not contain a complete HTTP header",
            )
        })?;
    let head = std::str::from_utf8(&bytes[..split]).map_err(|error| {
        VerifyError::new("VERIFY.HTTP.MALFORMED_RESPONSE", error.to_string())
    })?;
    let status_code = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| {
            VerifyError::new(
                "VERIFY.HTTP.MALFORMED_RESPONSE",
                "response did not contain a numeric HTTP status",
            )
        })?;
    Ok(HttpResponse {
        status_code,
        body: bytes[split + 4..].to_vec(),
    })
}
