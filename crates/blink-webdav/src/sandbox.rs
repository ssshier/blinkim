//! Virtual root mapping and strict filesystem sandbox for WebDAV paths.

use crate::SharedFolder;
use percent_encoding::percent_decode_str;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub(crate) enum ResolvedPath {
    /// Virtual root `/` listing all configured `SharedFolder` mounts.
    VirtualRoot,
    /// A path inside a configured shared folder.
    Mounted {
        alias: String,
        canonical_root: PathBuf,
        rel_segments: Vec<String>,
        fs_path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SandboxError {
    Forbidden,
    NotFound,
}

/// Extracts and decodes the path portion from a raw request target or `Destination` header URL.
pub(crate) fn extract_request_path(raw: &str) -> Result<Vec<String>, SandboxError> {
    let trimmed = raw.trim();
    let path_only = if let Some(rest) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    {
        match rest.find('/') {
            Some(idx) => &rest[idx..],
            None => "/",
        }
    } else {
        trimmed
    };
    let path_no_query = path_only
        .split_once('?')
        .map(|(p, _)| p)
        .unwrap_or(path_only)
        .split_once('#')
        .map(|(p, _)| p)
        .unwrap_or(path_only);

    let mut segments = Vec::new();
    for raw_seg in path_no_query.split('/') {
        if raw_seg.is_empty() {
            continue;
        }
        let decoded = percent_decode_str(raw_seg)
            .decode_utf8()
            .map_err(|_| SandboxError::Forbidden)?;
        // Reject encoded slashes, backslashes, null bytes, and traversal segments.
        if decoded.is_empty()
            || decoded == "."
            || decoded == ".."
            || decoded.contains('/')
            || decoded.contains('\\')
            || decoded.contains('\0')
        {
            return Err(SandboxError::Forbidden);
        }
        segments.push(decoded.into_owned());
    }
    Ok(segments)
}

/// Resolves an existing path for read operations (`PROPFIND`, `GET`, `HEAD`).
pub(crate) fn resolve_read(
    shares: &[SharedFolder],
    segments: &[String],
) -> Result<ResolvedPath, SandboxError> {
    if segments.is_empty() {
        return Ok(ResolvedPath::VirtualRoot);
    }
    let alias = &segments[0];
    let share = shares
        .iter()
        .find(|s| s.alias == *alias)
        .ok_or(SandboxError::NotFound)?;
    let canonical_root =
        std::fs::canonicalize(&share.root_path).map_err(|_| SandboxError::NotFound)?;

    let mut candidate = canonical_root.clone();
    for seg in &segments[1..] {
        candidate.push(seg);
    }
    if !candidate.exists() {
        // Check if it is a broken symlink before returning 404.
        if candidate.symlink_metadata().is_ok() {
            return Err(SandboxError::Forbidden);
        }
        return Err(SandboxError::NotFound);
    }
    let canonical_target = std::fs::canonicalize(&candidate).map_err(|_| SandboxError::Forbidden)?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err(SandboxError::Forbidden);
    }
    Ok(ResolvedPath::Mounted {
        alias: share.alias.clone(),
        canonical_root,
        rel_segments: segments[1..].to_vec(),
        fs_path: canonical_target,
    })
}

/// Resolves a target path for write operations (`PUT`, `MKCOL`, `DELETE`, `MOVE`, `COPY`).
///
/// Virtual root `/` and top-level mount points (`/<alias>`) are ALWAYS forbidden for writes.
pub(crate) fn resolve_write_target(
    shares: &[SharedFolder],
    segments: &[String],
) -> Result<ResolvedPath, SandboxError> {
    // Disallow writing to `/` or mutating mount point itself (`/<alias>`).
    if segments.len() < 2 {
        return Err(SandboxError::Forbidden);
    }
    let alias = &segments[0];
    let share = shares
        .iter()
        .find(|s| s.alias == *alias)
        .ok_or(SandboxError::Forbidden)?;
    let canonical_root =
        std::fs::canonicalize(&share.root_path).map_err(|_| SandboxError::Forbidden)?;

    let mut candidate = canonical_root.clone();
    for seg in &segments[1..] {
        candidate.push(seg);
    }
    validate_within_root(&canonical_root, &candidate)?;

    Ok(ResolvedPath::Mounted {
        alias: share.alias.clone(),
        canonical_root,
        rel_segments: segments[1..].to_vec(),
        fs_path: candidate,
    })
}

/// Ensures `candidate` (and every existing ancestor, resolving symlinks) stays inside `canonical_root`.
fn validate_within_root(canonical_root: &Path, candidate: &Path) -> Result<(), SandboxError> {
    if candidate.symlink_metadata().is_ok() {
        let resolved = std::fs::canonicalize(candidate).map_err(|_| SandboxError::Forbidden)?;
        if !resolved.starts_with(canonical_root) {
            return Err(SandboxError::Forbidden);
        }
        return Ok(());
    }

    // Walk up until an existing ancestor is found, canonicalize it, and verify containment.
    let mut cur = candidate.parent();
    while let Some(ancestor) = cur {
        if ancestor.symlink_metadata().is_ok() {
            let resolved = std::fs::canonicalize(ancestor).map_err(|_| SandboxError::Forbidden)?;
            if !resolved.starts_with(canonical_root) {
                return Err(SandboxError::Forbidden);
            }
            // Ensure no parent-dir components exist in the remaining suffix.
            for comp in candidate.components() {
                if matches!(comp, Component::ParentDir) {
                    return Err(SandboxError::Forbidden);
                }
            }
            return Ok(());
        }
        cur = ancestor.parent();
    }
    Err(SandboxError::Forbidden)
}

/// Checks whether a directory child entry stays inside `canonical_root` (skips escaping symlinks).
pub(crate) fn child_is_safe(canonical_root: &Path, child_path: &Path) -> bool {
    std::fs::canonicalize(child_path)
        .map(|resolved| resolved.starts_with(canonical_root))
        .unwrap_or(false)
}
