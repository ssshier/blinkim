//! HTTP/1.1 + WebDAV connection loop and read-path method dispatcher.

mod write;

use crate::auth::verify_basic_auth;
use crate::http::{
    drain_request_body, format_http_date, guess_mime, parse_single_range, read_request_head,
    send_response, weak_etag, HttpRequest,
};
use crate::sandbox::{
    child_is_safe, extract_request_path, resolve_read, ResolvedPath, SandboxError,
};
use crate::xml::{build_multistatus_xml, encode_href, DavEntry};
use crate::{SharedFolder, SharedRuntime};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::SystemTime;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

const READONLY_ALLOW: &str = "OPTIONS, PROPFIND, GET, HEAD";
const READWRITE_ALLOW: &str =
    "OPTIONS, PROPFIND, GET, HEAD, PUT, DELETE, MKCOL, MOVE, COPY, LOCK, UNLOCK";

pub(crate) async fn serve_connection(stream: TcpStream, runtime: Arc<SharedRuntime>) {
    let _ = stream.set_nodelay(true);
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    loop {
        let req = match read_request_head(&mut reader).await {
            Ok(Some(r)) => r,
            Ok(None) | Err(_) => break,
        };
        let keep_alive = req.keep_alive;
        let result = dispatch(&req, &mut reader, &mut write_half, &runtime).await;
        if result.is_err() || !keep_alive {
            break;
        }
    }
}

async fn dispatch<R, W>(
    req: &HttpRequest,
    reader: &mut BufReader<R>,
    writer: &mut W,
    runtime: &SharedRuntime,
) -> std::io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let allow_write = runtime.allow_write.load(Ordering::Relaxed);
    let (username, password, shares) = {
        let guard = runtime.state.read().expect("webdav state lock");
        (
            guard.username.clone(),
            guard.password.clone(),
            guard.shares.clone(),
        )
    };

    if !verify_basic_auth(req.header("authorization"), &username, &password) {
        let _ = drain_request_body(reader, req).await;
        return send_response(
            writer,
            401,
            "Unauthorized",
            &[("WWW-Authenticate", "Basic realm=\"BlinkIM\"".to_string())],
            b"Unauthorized",
            req.keep_alive,
        )
        .await;
    }

    match req.method.as_str() {
        "OPTIONS" => {
            let _ = drain_request_body(reader, req).await;
            let allow = if allow_write {
                READWRITE_ALLOW
            } else {
                READONLY_ALLOW
            };
            let dav = if allow_write { "1, 2" } else { "1" };
            send_response(
                writer,
                200,
                "OK",
                &[
                    ("DAV", dav.to_string()),
                    ("Allow", allow.to_string()),
                    ("MS-Author-Via", "DAV".to_string()),
                ],
                &[],
                req.keep_alive,
            )
            .await
        }
        "PROPFIND" => {
            let _ = drain_request_body(reader, req).await;
            handle_propfind(req, writer, &shares).await
        }
        "GET" | "HEAD" => {
            let _ = drain_request_body(reader, req).await;
            handle_get_or_head(req, writer, &shares, req.method == "HEAD").await
        }
        "PUT" | "DELETE" | "MKCOL" | "MOVE" | "COPY" | "LOCK" | "UNLOCK" | "PROPPATCH" => {
            if !allow_write || req.method == "PROPPATCH" {
                let _ = drain_request_body(reader, req).await;
                let allow = if allow_write {
                    READWRITE_ALLOW
                } else {
                    READONLY_ALLOW
                };
                return send_response(
                    writer,
                    405,
                    "Method Not Allowed",
                    &[("Allow", allow.to_string())],
                    b"Method Not Allowed",
                    req.keep_alive,
                )
                .await;
            }
            write::dispatch_write(req, reader, writer, &shares).await
        }
        _ => {
            let _ = drain_request_body(reader, req).await;
            let allow = if allow_write {
                READWRITE_ALLOW
            } else {
                READONLY_ALLOW
            };
            send_response(
                writer,
                405,
                "Method Not Allowed",
                &[("Allow", allow.to_string())],
                b"Method Not Allowed",
                req.keep_alive,
            )
            .await
        }
    }
}

pub(super) async fn send_sandbox_err<W: tokio::io::AsyncWrite + Unpin>(
    writer: &mut W,
    err: SandboxError,
    keep_alive: bool,
) -> std::io::Result<()> {
    match err {
        SandboxError::Forbidden => {
            send_response(writer, 403, "Forbidden", &[], b"Forbidden", keep_alive).await
        }
        SandboxError::NotFound => {
            send_response(writer, 404, "Not Found", &[], b"Not Found", keep_alive).await
        }
    }
}

async fn handle_propfind<W: tokio::io::AsyncWrite + Unpin>(
    req: &HttpRequest,
    writer: &mut W,
    shares: &[SharedFolder],
) -> std::io::Result<()> {
    let segments = match extract_request_path(&req.target) {
        Ok(s) => s,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let resolved = match resolve_read(shares, &segments) {
        Ok(r) => r,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let depth = req
        .header("depth")
        .map(|d| d.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "1".to_string());
    let include_children = depth != "0";

    let mut entries = Vec::new();
    match resolved {
        ResolvedPath::VirtualRoot => {
            entries.push(DavEntry {
                href: "/".to_string(),
                display_name: "BlinkIM".to_string(),
                is_dir: true,
                content_length: 0,
                content_type: None,
                modified: SystemTime::now(),
                etag: None,
            });
            if include_children {
                for share in shares {
                    if let Ok(meta) = std::fs::metadata(&share.root_path) {
                        if meta.is_dir() {
                            entries.push(DavEntry {
                                href: encode_href(std::slice::from_ref(&share.alias), true),
                                display_name: share.alias.clone(),
                                is_dir: true,
                                content_length: 0,
                                content_type: None,
                                modified: meta.modified().unwrap_or_else(|_| SystemTime::now()),
                                etag: None,
                            });
                        }
                    }
                }
            }
        }
        ResolvedPath::Mounted {
            alias,
            canonical_root,
            rel_segments,
            fs_path,
        } => {
            let Ok(meta) = std::fs::metadata(&fs_path) else {
                return send_response(writer, 404, "Not Found", &[], b"Not Found", req.keep_alive)
                    .await;
            };
            let mut full_segs = Vec::with_capacity(1 + rel_segments.len());
            full_segs.push(alias);
            full_segs.extend(rel_segments);
            let display_name = full_segs.last().cloned().unwrap_or_default();
            entries.push(entry_from_meta(&full_segs, display_name, &fs_path, &meta));

            if meta.is_dir() && include_children {
                if let Ok(rd) = std::fs::read_dir(&fs_path) {
                    let mut child_names: Vec<(String, PathBuf)> = rd
                        .flatten()
                        .filter_map(|e| {
                            let name = e.file_name().to_str()?.to_string();
                            let path = e.path();
                            if child_is_safe(&canonical_root, &path) {
                                Some((name, path))
                            } else {
                                None
                            }
                        })
                        .collect();
                    child_names.sort_by_key(|a| a.0.to_lowercase());
                    for (name, path) in child_names {
                        if let Ok(cmeta) = std::fs::metadata(&path) {
                            let mut csegs = full_segs.clone();
                            csegs.push(name.clone());
                            entries.push(entry_from_meta(&csegs, name, &path, &cmeta));
                        }
                    }
                }
            }
        }
    }

    let xml = build_multistatus_xml(&entries);
    send_response(
        writer,
        207,
        "Multi-Status",
        &[("Content-Type", "application/xml; charset=utf-8".to_string())],
        xml.as_bytes(),
        req.keep_alive,
    )
    .await
}

fn entry_from_meta(
    segments: &[String],
    display_name: String,
    fs_path: &Path,
    meta: &std::fs::Metadata,
) -> DavEntry {
    let is_dir = meta.is_dir();
    let modified = meta.modified().unwrap_or_else(|_| SystemTime::now());
    let len = if is_dir { 0 } else { meta.len() };
    DavEntry {
        href: encode_href(segments, is_dir),
        display_name,
        is_dir,
        content_length: len,
        content_type: if is_dir {
            None
        } else {
            Some(guess_mime(fs_path))
        },
        modified,
        etag: if is_dir {
            None
        } else {
            Some(weak_etag(len, modified))
        },
    }
}

async fn handle_get_or_head<W: tokio::io::AsyncWrite + Unpin>(
    req: &HttpRequest,
    writer: &mut W,
    shares: &[SharedFolder],
    head_only: bool,
) -> std::io::Result<()> {
    let segments = match extract_request_path(&req.target) {
        Ok(s) => s,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let resolved = match resolve_read(shares, &segments) {
        Ok(r) => r,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let fs_path = match resolved {
        ResolvedPath::VirtualRoot => {
            return send_response(
                writer,
                200,
                "OK",
                &[("Content-Type", "text/plain; charset=utf-8".to_string())],
                if head_only { &[] } else { b"BlinkIM WebDAV" },
                req.keep_alive,
            )
            .await;
        }
        ResolvedPath::Mounted { fs_path, .. } => fs_path,
    };
    let Ok(meta) = tokio::fs::metadata(&fs_path).await else {
        return send_response(writer, 404, "Not Found", &[], b"Not Found", req.keep_alive).await;
    };
    if meta.is_dir() {
        return send_response(
            writer,
            200,
            "OK",
            &[("Content-Type", "text/plain; charset=utf-8".to_string())],
            if head_only { &[] } else { b"Directory" },
            req.keep_alive,
        )
        .await;
    }

    let file_len = meta.len();
    let modified = meta.modified().unwrap_or_else(|_| SystemTime::now());
    let content_type = guess_mime(&fs_path);
    let etag = weak_etag(file_len, modified);
    let last_mod = format_http_date(modified);

    let (status, reason, start, send_len, content_range) =
        if let Some(range_hdr) = req.header("range") {
            match parse_single_range(range_hdr, file_len) {
                Some((s, e)) => (
                    206u16,
                    "Partial Content",
                    s,
                    e - s + 1,
                    Some(format!("bytes {s}-{e}/{file_len}")),
                ),
                None => {
                    return send_response(
                        writer,
                        416,
                        "Range Not Satisfiable",
                        &[("Content-Range", format!("bytes */{file_len}"))],
                        &[],
                        req.keep_alive,
                    )
                    .await;
                }
            }
        } else {
            (200u16, "OK", 0, file_len, None)
        };

    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Accept-Ranges: bytes\r\n\
         ETag: {etag}\r\n\
         Last-Modified: {last_mod}\r\n\
         Content-Length: {send_len}\r\n"
    );
    if let Some(cr) = content_range {
        head.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    head.push_str(if req.keep_alive {
        "Connection: keep-alive\r\n\r\n"
    } else {
        "Connection: close\r\n\r\n"
    });
    writer.write_all(head.as_bytes()).await?;

    if !head_only && send_len > 0 {
        let mut file = tokio::fs::File::open(&fs_path).await?;
        if start > 0 {
            file.seek(std::io::SeekFrom::Start(start)).await?;
        }
        let mut limited = file.take(send_len);
        tokio::io::copy(&mut limited, writer).await?;
    }
    writer.flush().await
}
