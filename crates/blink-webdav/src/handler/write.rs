//! WebDAV write-mode handlers (`PUT`, `MKCOL`, `DELETE`, `MOVE`, `COPY`, `LOCK`, `UNLOCK`).

use super::send_sandbox_err;
use crate::http::{drain_request_body, send_response, stream_request_body, HttpRequest};
use crate::sandbox::{extract_request_path, resolve_read, resolve_write_target, ResolvedPath};
use crate::xml::build_lock_xml;
use crate::SharedFolder;
use std::path::Path;
use tokio::io::{AsyncWriteExt, BufReader};

pub(super) async fn dispatch_write<R, W>(
    req: &HttpRequest,
    reader: &mut BufReader<R>,
    writer: &mut W,
    shares: &[SharedFolder],
) -> std::io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    match req.method.as_str() {
        "PUT" => handle_put(req, reader, writer, shares).await,
        "MKCOL" => {
            let _ = drain_request_body(reader, req).await;
            handle_mkcol(req, writer, shares).await
        }
        "DELETE" => {
            let _ = drain_request_body(reader, req).await;
            handle_delete(req, writer, shares).await
        }
        "MOVE" => {
            let _ = drain_request_body(reader, req).await;
            handle_move_or_copy(req, writer, shares, true).await
        }
        "COPY" => {
            let _ = drain_request_body(reader, req).await;
            handle_move_or_copy(req, writer, shares, false).await
        }
        "LOCK" => {
            let _ = drain_request_body(reader, req).await;
            let token = format!("opaquelocktoken:{}", uuid::Uuid::now_v7());
            let xml = build_lock_xml(&token);
            send_response(
                writer,
                200,
                "OK",
                &[
                    ("Content-Type", "application/xml; charset=utf-8".to_string()),
                    ("Lock-Token", format!("<{token}>")),
                ],
                xml.as_bytes(),
                req.keep_alive,
            )
            .await
        }
        "UNLOCK" => {
            let _ = drain_request_body(reader, req).await;
            send_response(writer, 204, "No Content", &[], &[], req.keep_alive).await
        }
        _ => {
            let _ = drain_request_body(reader, req).await;
            send_response(
                writer,
                405,
                "Method Not Allowed",
                &[],
                b"Method Not Allowed",
                req.keep_alive,
            )
            .await
        }
    }
}

async fn handle_put<R, W>(
    req: &HttpRequest,
    reader: &mut BufReader<R>,
    writer: &mut W,
    shares: &[SharedFolder],
) -> std::io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let segments = match extract_request_path(&req.target) {
        Ok(s) => s,
        Err(e) => {
            let _ = drain_request_body(reader, req).await;
            return send_sandbox_err(writer, e, req.keep_alive).await;
        }
    };
    let target = match resolve_write_target(shares, &segments) {
        Ok(ResolvedPath::Mounted { fs_path, .. }) => fs_path,
        Ok(ResolvedPath::VirtualRoot) => {
            let _ = drain_request_body(reader, req).await;
            return send_response(writer, 403, "Forbidden", &[], b"Forbidden", req.keep_alive)
                .await;
        }
        Err(e) => {
            let _ = drain_request_body(reader, req).await;
            return send_sandbox_err(writer, e, req.keep_alive).await;
        }
    };
    let Some(parent) = target.parent() else {
        let _ = drain_request_body(reader, req).await;
        return send_response(writer, 409, "Conflict", &[], b"Conflict", req.keep_alive).await;
    };
    if !parent.is_dir() {
        let _ = drain_request_body(reader, req).await;
        return send_response(
            writer,
            409,
            "Conflict",
            &[],
            b"Parent missing",
            req.keep_alive,
        )
        .await;
    }

    if req
        .header("expect")
        .map(|v| v.to_ascii_lowercase().contains("100-continue"))
        .unwrap_or(false)
    {
        writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").await?;
        writer.flush().await?;
    }

    let existed = target.exists();
    let mut file = tokio::fs::File::create(&target).await?;
    if let Err(err) = stream_request_body(reader, req, &mut file).await {
        drop(file);
        if !existed {
            let _ = tokio::fs::remove_file(&target).await;
        }
        return Err(err);
    }
    file.flush().await?;
    let (status, reason) = if existed {
        (204, "No Content")
    } else {
        (201, "Created")
    };
    send_response(writer, status, reason, &[], &[], req.keep_alive).await
}

async fn handle_mkcol<W: tokio::io::AsyncWrite + Unpin>(
    req: &HttpRequest,
    writer: &mut W,
    shares: &[SharedFolder],
) -> std::io::Result<()> {
    let segments = match extract_request_path(&req.target) {
        Ok(s) => s,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let target = match resolve_write_target(shares, &segments) {
        Ok(ResolvedPath::Mounted { fs_path, .. }) => fs_path,
        Ok(ResolvedPath::VirtualRoot) => {
            return send_response(writer, 403, "Forbidden", &[], b"Forbidden", req.keep_alive)
                .await;
        }
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    if target.exists() {
        return send_response(writer, 405, "Method Not Allowed", &[], &[], req.keep_alive).await;
    }
    if !target.parent().is_some_and(Path::is_dir) {
        return send_response(
            writer,
            409,
            "Conflict",
            &[],
            b"Parent missing",
            req.keep_alive,
        )
        .await;
    }
    match tokio::fs::create_dir(&target).await {
        Ok(()) => send_response(writer, 201, "Created", &[], &[], req.keep_alive).await,
        Err(_) => {
            send_response(
                writer,
                500,
                "Internal Server Error",
                &[],
                &[],
                req.keep_alive,
            )
            .await
        }
    }
}

async fn handle_delete<W: tokio::io::AsyncWrite + Unpin>(
    req: &HttpRequest,
    writer: &mut W,
    shares: &[SharedFolder],
) -> std::io::Result<()> {
    let segments = match extract_request_path(&req.target) {
        Ok(s) => s,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let target = match resolve_write_target(shares, &segments) {
        Ok(ResolvedPath::Mounted { fs_path, .. }) => fs_path,
        Ok(ResolvedPath::VirtualRoot) => {
            return send_response(writer, 403, "Forbidden", &[], b"Forbidden", req.keep_alive)
                .await;
        }
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let Ok(meta) = tokio::fs::symlink_metadata(&target).await else {
        return send_response(writer, 404, "Not Found", &[], b"Not Found", req.keep_alive).await;
    };
    let res = if meta.is_dir() {
        tokio::fs::remove_dir_all(&target).await
    } else {
        tokio::fs::remove_file(&target).await
    };
    match res {
        Ok(()) => send_response(writer, 204, "No Content", &[], &[], req.keep_alive).await,
        Err(_) => {
            send_response(
                writer,
                500,
                "Internal Server Error",
                &[],
                &[],
                req.keep_alive,
            )
            .await
        }
    }
}

async fn handle_move_or_copy<W: tokio::io::AsyncWrite + Unpin>(
    req: &HttpRequest,
    writer: &mut W,
    shares: &[SharedFolder],
    is_move: bool,
) -> std::io::Result<()> {
    let src_segs = match extract_request_path(&req.target) {
        Ok(s) => s,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let Some(dest_hdr) = req.header("destination") else {
        return send_response(
            writer,
            400,
            "Bad Request",
            &[],
            b"Missing Destination",
            req.keep_alive,
        )
        .await;
    };
    let dest_segs = match extract_request_path(dest_hdr) {
        Ok(s) => s,
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    let src_path = if is_move {
        match resolve_write_target(shares, &src_segs) {
            Ok(ResolvedPath::Mounted { fs_path, .. }) => fs_path,
            Ok(ResolvedPath::VirtualRoot) => {
                return send_response(writer, 403, "Forbidden", &[], b"Forbidden", req.keep_alive)
                    .await;
            }
            Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
        }
    } else {
        match resolve_read(shares, &src_segs) {
            Ok(ResolvedPath::Mounted { fs_path, .. }) => fs_path,
            Ok(ResolvedPath::VirtualRoot) => {
                return send_response(writer, 403, "Forbidden", &[], b"Forbidden", req.keep_alive)
                    .await;
            }
            Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
        }
    };
    let dest_path = match resolve_write_target(shares, &dest_segs) {
        Ok(ResolvedPath::Mounted { fs_path, .. }) => fs_path,
        Ok(ResolvedPath::VirtualRoot) => {
            return send_response(writer, 403, "Forbidden", &[], b"Forbidden", req.keep_alive)
                .await;
        }
        Err(e) => return send_sandbox_err(writer, e, req.keep_alive).await,
    };
    if !src_path.exists() {
        return send_response(writer, 404, "Not Found", &[], b"Not Found", req.keep_alive).await;
    }
    if !dest_path.parent().is_some_and(Path::is_dir) {
        return send_response(
            writer,
            409,
            "Conflict",
            &[],
            b"Parent missing",
            req.keep_alive,
        )
        .await;
    }

    let overwrite = !req
        .header("overwrite")
        .map(|v| v.eq_ignore_ascii_case("F"))
        .unwrap_or(false);
    let dest_existed = dest_path.exists();
    if dest_existed && !overwrite {
        return send_response(writer, 412, "Precondition Failed", &[], &[], req.keep_alive).await;
    }
    if dest_existed {
        if dest_path.is_dir() {
            let _ = tokio::fs::remove_dir_all(&dest_path).await;
        } else {
            let _ = tokio::fs::remove_file(&dest_path).await;
        }
    }

    let op_res = if is_move {
        match tokio::fs::rename(&src_path, &dest_path).await {
            Ok(()) => Ok(()),
            Err(_) => {
                copy_recursive(&src_path, &dest_path)?;
                if src_path.is_dir() {
                    std::fs::remove_dir_all(&src_path)
                } else {
                    std::fs::remove_file(&src_path)
                }
            }
        }
    } else {
        copy_recursive(&src_path, &dest_path)
    };

    match op_res {
        Ok(()) => {
            let (status, reason) = if dest_existed {
                (204, "No Content")
            } else {
                (201, "Created")
            };
            send_response(writer, status, reason, &[], &[], req.keep_alive).await
        }
        Err(_) => {
            send_response(
                writer,
                500,
                "Internal Server Error",
                &[],
                &[],
                req.keep_alive,
            )
            .await
        }
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    let meta = std::fs::metadata(src)?;
    if meta.is_dir() {
        std::fs::create_dir_all(dst)?;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dst)?;
        Ok(())
    }
}
