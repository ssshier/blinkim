use super::{QUICK_DROP_MAX_DEPTH, QUICK_DROP_MAX_FILES_PER_SESSION, QUICK_DROP_STREAM_ID_DOMAIN};
use blink_core::{BlinkError, BlinkResult, QuickDropFileMeta, DEFAULT_CHUNK_SIZE};
use blink_crypto::{hash_stream, FileChunkCipher};
use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};

pub fn sanitize_quick_drop_rel_path(raw: &str) -> BlinkResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "quick drop relative path cannot be empty".into(),
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(BlinkError::InvalidArgument(
            "quick drop path contains control characters".into(),
        ));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(BlinkError::InvalidArgument(
            "quick drop path must be relative".into(),
        ));
    }
    let normalized = trimmed.replace('\\', "/");
    let mut clean_parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(BlinkError::InvalidArgument(format!(
                "unsafe quick drop path segment: {raw}"
            )));
        }
        if part.contains(':')
            || part.contains('*')
            || part.contains('?')
            || part.contains('"')
            || part.contains('<')
            || part.contains('>')
            || part.contains('|')
        {
            return Err(BlinkError::InvalidArgument(format!(
                "invalid character in quick drop path: {raw}"
            )));
        }
        clean_parts.push(part);
    }
    if clean_parts.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "quick drop path has no filename".into(),
        ));
    }
    Ok(clean_parts.join("/"))
}

pub(super) fn unique_dest_path(base_dir: &Path, rel_path: &str) -> BlinkResult<PathBuf> {
    let clean = sanitize_quick_drop_rel_path(rel_path)?;
    let mut candidate = base_dir.to_path_buf();
    for seg in clean.split('/') {
        candidate.push(seg);
    }
    if !candidate.exists() {
        return Ok(candidate);
    }
    let parent = candidate
        .parent()
        .ok_or_else(|| BlinkError::InvalidArgument("missing destination parent".into()))?;
    let stem = candidate
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = candidate.extension().and_then(|e| e.to_str());
    for n in 1..10_000u32 {
        let name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({n}).{e}"),
            _ => format!("{stem} ({n})"),
        };
        let next = parent.join(name);
        if !next.exists() {
            return Ok(next);
        }
    }
    Err(BlinkError::Storage(
        "could not allocate unique quick drop filename".into(),
    ))
}

fn guess_mime_type(path: &Path) -> String {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("heic" | "heif") => "image/heic",
        Some("svg") => "image/svg+xml",
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("txt" | "log" | "md") => "text/plain",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
    .to_string()
}

pub(super) fn collect_quick_drop_inputs(paths: &[String]) -> BlinkResult<Vec<(PathBuf, String)>> {
    if paths.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "at least one file or folder is required".into(),
        ));
    }
    let mut out: Vec<(PathBuf, String)> = Vec::new();
    let mut seen_rel: HashSet<String> = HashSet::new();

    for raw in paths {
        let path = PathBuf::from(raw);
        let meta = std::fs::symlink_metadata(&path).map_err(|e| {
            BlinkError::InvalidArgument(format!("cannot access path {}: {e}", path.display()))
        })?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let root_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| BlinkError::InvalidArgument("invalid input path name".into()))?;
        let root_clean = sanitize_quick_drop_rel_path(root_name)?;
        if meta.is_file() {
            let rel = deduplicate_rel_path(&root_clean, &mut seen_rel);
            out.push((path, rel));
            if out.len() > QUICK_DROP_MAX_FILES_PER_SESSION {
                return Err(BlinkError::InvalidArgument(format!(
                    "too many files in one Quick Drop (limit {QUICK_DROP_MAX_FILES_PER_SESSION})"
                )));
            }
        } else if meta.is_dir() {
            walk_dir_recursive(&path, &root_clean, 0, &mut seen_rel, &mut out)?;
        }
    }
    if out.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "selected folder contains no files".into(),
        ));
    }
    Ok(out)
}

fn deduplicate_rel_path(rel: &str, seen: &mut HashSet<String>) -> String {
    if seen.insert(rel.to_string()) {
        return rel.to_string();
    }
    let p = Path::new(rel);
    let parent = p
        .parent()
        .and_then(|d| d.to_str())
        .filter(|s| !s.is_empty());
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = p.extension().and_then(|e| e.to_str());
    for idx in 1..10_000u32 {
        let fname = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({idx}).{e}"),
            _ => format!("{stem} ({idx})"),
        };
        let candidate = match parent {
            Some(dir) => format!("{dir}/{fname}"),
            None => fname,
        };
        if seen.insert(candidate.clone()) {
            return candidate;
        }
    }
    rel.to_string()
}

fn walk_dir_recursive(
    dir: &Path,
    rel_prefix: &str,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<(PathBuf, String)>,
) -> BlinkResult<()> {
    if depth >= QUICK_DROP_MAX_DEPTH {
        return Err(BlinkError::InvalidArgument(
            "directory nesting too deep for Quick Drop".into(),
        ));
    }
    let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(dir)
        .map_err(|e| BlinkError::Storage(format!("read directory failed: {e}")))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let Some(name_str) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let Ok(clean_name) = sanitize_quick_drop_rel_path(&name_str) else {
            continue;
        };
        let next_rel = format!("{rel_prefix}/{clean_name}");
        let path = entry.path();
        if ft.is_dir() {
            walk_dir_recursive(&path, &next_rel, depth + 1, seen, out)?;
        } else if ft.is_file() {
            let rel = deduplicate_rel_path(&next_rel, seen);
            out.push((path, rel));
            if out.len() > QUICK_DROP_MAX_FILES_PER_SESSION {
                return Err(BlinkError::InvalidArgument(format!(
                    "too many files in one Quick Drop (limit {QUICK_DROP_MAX_FILES_PER_SESSION})"
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn build_file_meta_with_threshold(
    session_id: [u8; 16],
    file_index: usize,
    path: &Path,
    relative_path: String,
    prehash_limit: u64,
) -> BlinkResult<QuickDropFileMeta> {
    let file = File::open(path)
        .map_err(|e| BlinkError::InvalidArgument(format!("cannot open {}: {e}", path.display())))?;
    let size_bytes = file
        .metadata()
        .map_err(|e| BlinkError::Storage(format!("stat {} failed: {e}", path.display())))?
        .len();
    let file_key = FileChunkCipher::generate_file_key();
    let mime_type = guess_mime_type(path);

    if size_bytes == 0 {
        let empty_hash = *blake3::hash(&[]).as_bytes();
        return Ok(QuickDropFileMeta {
            transfer_id: empty_hash,
            relative_path,
            size_bytes: 0,
            mime_type,
            total_chunks: 0,
            file_key,
            blake3_verified: true,
        });
    }

    if size_bytes <= prehash_limit {
        let (hash, actual_size, total_chunks) = hash_stream(file, DEFAULT_CHUNK_SIZE)?;
        Ok(QuickDropFileMeta {
            transfer_id: hash,
            relative_path,
            size_bytes: actual_size,
            mime_type,
            total_chunks,
            file_key,
            blake3_verified: true,
        })
    } else {
        let total_chunks = u32::try_from(size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1))
            .map_err(|_| BlinkError::InvalidArgument("file too large for Quick Drop".into()))?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(QUICK_DROP_STREAM_ID_DOMAIN);
        hasher.update(&session_id);
        hasher.update(&(file_index as u64).to_be_bytes());
        hasher.update(&file_key);
        let transfer_id = *hasher.finalize().as_bytes();
        Ok(QuickDropFileMeta {
            transfer_id,
            relative_path,
            size_bytes,
            mime_type,
            total_chunks,
            file_key,
            blake3_verified: false,
        })
    }
}

