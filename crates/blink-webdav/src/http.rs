//! Minimal HTTP/1.1 parser, streaming body I/O, Range handling, and metadata formatters.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

pub(crate) const MAX_HEADER_BYTES: usize = 32 * 1024;
const STREAM_BUF_SIZE: usize = 64 * 1024;

pub(crate) struct HttpRequest {
    pub method: String,
    pub target: String,
    pub headers: HashMap<String, String>,
    pub keep_alive: bool,
}

impl HttpRequest {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(&name.to_ascii_lowercase()).map(String::as_str)
    }

    pub(crate) fn content_length(&self) -> Option<u64> {
        self.header("content-length")?.trim().parse::<u64>().ok()
    }

    pub(crate) fn is_chunked(&self) -> bool {
        self.header("transfer-encoding")
            .map(|v| v.to_ascii_lowercase().contains("chunked"))
            .unwrap_or(false)
    }
}

/// Reads the next HTTP/1.1 request head from `reader`. Returns `Ok(None)` on clean EOF.
pub(crate) async fn read_request_head<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
) -> std::io::Result<Option<HttpRequest>> {
    let mut line = String::new();
    let n = reader.read_line(&mut line).await?;
    if n == 0 {
        return Ok(None);
    }
    let mut total = n;
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let target = parts.next().unwrap_or("/").to_string();
    let is_http11 = parts
        .next()
        .unwrap_or("HTTP/1.1")
        .eq_ignore_ascii_case("HTTP/1.1");

    let mut headers = HashMap::new();
    loop {
        line.clear();
        let bytes = reader.read_line(&mut line).await?;
        if bytes == 0 {
            break;
        }
        total += bytes;
        if total > MAX_HEADER_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "HTTP headers too large",
            ));
        }
        let h = line.trim_end_matches(['\r', '\n']);
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let conn_hdr = headers.get("connection").map(|s| s.to_ascii_lowercase());
    let keep_alive = match conn_hdr.as_deref() {
        Some(v) if v.contains("close") => false,
        Some(v) if v.contains("keep-alive") => true,
        _ => is_http11,
    };

    Ok(Some(HttpRequest {
        method,
        target,
        headers,
        keep_alive,
    }))
}

/// Drains any unread request body so HTTP/1.1 Keep-Alive connections stay aligned.
pub(crate) async fn drain_request_body<R: AsyncRead + Unpin>(
    reader: &mut BufReader<R>,
    req: &HttpRequest,
) -> std::io::Result<()> {
    if req.is_chunked() {
        let mut sink = tokio::io::sink();
        stream_chunked_body(reader, &mut sink).await?;
        return Ok(());
    }
    if let Some(len) = req.content_length() {
        if len > 0 {
            let mut limited = reader.take(len);
            let mut sink = tokio::io::sink();
            tokio::io::copy(&mut limited, &mut sink).await?;
        }
    }
    Ok(())
}

/// Streams a `PUT` request body directly into `writer` without buffering the whole file in memory.
pub(crate) async fn stream_request_body<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    reader: &mut BufReader<R>,
    req: &HttpRequest,
    writer: &mut W,
) -> std::io::Result<u64> {
    if req.is_chunked() {
        return stream_chunked_body(reader, writer).await;
    }
    let Some(len) = req.content_length() else {
        return Ok(0);
    };
    let mut remaining = len;
    let mut buf = vec![0u8; STREAM_BUF_SIZE];
    let mut written = 0u64;
    while remaining > 0 {
        let to_read = (remaining as usize).min(buf.len());
        let n = reader.read(&mut buf[..to_read]).await?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "truncated PUT body",
            ));
        }
        writer.write_all(&buf[..n]).await?;
        remaining -= n as u64;
        written += n as u64;
    }
    Ok(written)
}

async fn stream_chunked_body<R: AsyncRead + Unpin, W: AsyncWrite + Unpin>(
    reader: &mut BufReader<R>,
    writer: &mut W,
) -> std::io::Result<u64> {
    let mut line = String::new();
    let mut buf = vec![0u8; STREAM_BUF_SIZE];
    let mut total = 0u64;
    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "truncated chunked body",
            ));
        }
        let size_str = line
            .trim()
            .split_once(';')
            .map(|(s, _)| s)
            .unwrap_or(line.trim());
        let mut remaining = u64::from_str_radix(size_str, 16).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid chunk size")
        })?;
        if remaining == 0 {
            // Consume trailing headers and empty CRLF line.
            loop {
                line.clear();
                let t = reader.read_line(&mut line).await?;
                if t == 0 || line == "\r\n" || line == "\n" {
                    break;
                }
            }
            break;
        }
        while remaining > 0 {
            let to_read = (remaining as usize).min(buf.len());
            let read_n = reader.read(&mut buf[..to_read]).await?;
            if read_n == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "truncated chunk data",
                ));
            }
            writer.write_all(&buf[..read_n]).await?;
            remaining -= read_n as u64;
            total += read_n as u64;
        }
        // Consume CRLF after chunk payload.
        line.clear();
        let _ = reader.read_line(&mut line).await?;
    }
    Ok(total)
}

/// Sends a complete small HTTP response (headers + optional body).
pub(crate) async fn send_response<W: AsyncWrite + Unpin>(
    writer: &mut W,
    status: u16,
    reason: &str,
    headers: &[(&str, String)],
    body: &[u8],
    keep_alive: bool,
) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {status} {reason}\r\n");
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    head.push_str(if keep_alive {
        "Connection: keep-alive\r\n\r\n"
    } else {
        "Connection: close\r\n\r\n"
    });
    writer.write_all(head.as_bytes()).await?;
    if !body.is_empty() {
        writer.write_all(body).await?;
    }
    writer.flush().await
}

/// Parses a single HTTP `Range: bytes=...` byte range against `file_len`.
pub(crate) fn parse_single_range(header: &str, file_len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    if spec.contains(',') || file_len == 0 {
        return None;
    }
    let (start_s, end_s) = spec.split_once('-')?;
    let start_s = start_s.trim();
    let end_s = end_s.trim();
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = file_len.saturating_sub(suffix);
        return Some((start, file_len - 1));
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= file_len {
        return None;
    }
    let end = if end_s.is_empty() {
        file_len - 1
    } else {
        end_s.parse::<u64>().ok()?.min(file_len - 1)
    };
    if start > end {
        return None;
    }
    Some((start, end))
}

/// Formats a `SystemTime` as an RFC 7231 IMF-fixdate (`Thu, 01 Jan 1970 00:00:00 GMT`).
pub(crate) fn format_http_date(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = secs.div_euclid(86_400);
    let sec_of_day = secs.rem_euclid(86_400);
    let hour = sec_of_day / 3600;
    let minute = (sec_of_day % 3600) / 60;
    let second = sec_of_day % 60;
    let wday = ((days + 4).rem_euclid(7)) as usize;
    let (year, month, day) = civil_from_days(days);
    const WDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        WDAYS[wday],
        day,
        MONTHS[(month - 1) as usize],
        year,
        hour,
        minute,
        second
    )
}

/// Howard Hinnant's civil-from-days algorithm (UTC).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Lightweight MIME type detection covering media, subtitles, documents, and images.
pub(crate) fn guess_mime(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    match ext.as_deref() {
        Some("mp4" | "m4v") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("avi") => "video/x-msvideo",
        Some("ts" | "m2ts") => "video/mp2t",
        Some("mp3") => "audio/mpeg",
        Some("flac") => "audio/flac",
        Some("m4a") => "audio/mp4",
        Some("ogg") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("srt") => "application/x-subrip",
        Some("ass" | "ssa") => "text/x-ssa; charset=utf-8",
        Some("vtt") => "text/vtt; charset=utf-8",
        Some("txt" | "log") => "text/plain; charset=utf-8",
        Some("md") => "text/markdown; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("pdf") => "application/pdf",
        Some("epub") => "application/epub+zip",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("zip") => "application/zip",
        _ => "application/octet-stream",
    }
}

/// Computes a lightweight weak ETag from file length and modification time.
pub(crate) fn weak_etag(len: u64, modified: SystemTime) -> String {
    let secs = modified
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("W/\"{len:x}-{secs:x}\"")
}
