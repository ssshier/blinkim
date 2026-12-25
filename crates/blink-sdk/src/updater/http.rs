//! Minimal zero-telemetry HTTPS client for fetching signed `latest.json` manifests
//! and streaming update packages to `.part` files with incremental SHA-256 hashing.

use blink_core::{
    BlinkError, BlinkResult, MAX_UPDATE_ARTIFACT_BYTES, MAX_UPDATE_MANIFEST_BYTES,
};
use blink_crypto::update_sig::Sha256Hasher;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const UPDATER_USER_AGENT: &str = "BlinkIM-Updater";
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(12);
const DOWNLOAD_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(120);

fn build_agent(timeout: Duration) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .user_agent(UPDATER_USER_AGENT)
        .max_redirects(5)
        .build();
    config.into()
}

/// Validate that a URL uses HTTPS (unless loopback HTTP is explicitly allowed for tests/LAN mirrors).
pub(crate) fn validate_update_url(url: &str, allow_insecure_http: bool) -> BlinkResult<()> {
    let trimmed = url.trim();
    if trimmed.starts_with("https://") {
        return Ok(());
    }
    if allow_insecure_http && trimmed.starts_with("http://") {
        return Ok(());
    }
    Err(BlinkError::InvalidArgument(
        "update URL must use https://".into(),
    ))
}

/// Derive the detached signature URL for a manifest URL (`latest.json` -> `latest.json.sig`).
pub(crate) fn manifest_sig_url(manifest_url: &str) -> String {
    match manifest_url.split_once('?') {
        Some((base, query)) => format!("{base}.sig?{query}"),
        None => format!("{manifest_url}.sig"),
    }
}

fn read_bounded_bytes(mut reader: impl Read, max_bytes: u64) -> BlinkResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| BlinkError::Network(format!("read failed: {e}")))?;
        if n == 0 {
            break;
        }
        if (out.len() as u64).saturating_add(n as u64) > max_bytes {
            return Err(BlinkError::InvalidArgument(
                "update manifest exceeds size limit".into(),
            ));
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}

/// Fetch raw `latest.json` bytes and its detached `latest.json.sig` Base64 signature text.
/// Sends zero device identifiers, fingerprints, or telemetry headers.
pub(crate) fn fetch_signed_manifest(
    manifest_url: &str,
    allow_insecure_http: bool,
) -> BlinkResult<(Vec<u8>, String)> {
    validate_update_url(manifest_url, allow_insecure_http)?;
    let sig_url = manifest_sig_url(manifest_url);
    validate_update_url(&sig_url, allow_insecure_http)?;

    let agent = build_agent(MANIFEST_TIMEOUT);
    let mut manifest_resp = agent
        .get(manifest_url)
        .call()
        .map_err(|e| BlinkError::Network(format!("manifest request failed: {e}")))?;
    let manifest_bytes =
        read_bounded_bytes(manifest_resp.body_mut().as_reader(), MAX_UPDATE_MANIFEST_BYTES)?;

    let mut sig_resp = agent
        .get(&sig_url)
        .call()
        .map_err(|e| BlinkError::Network(format!("signature request failed: {e}")))?;
    let sig_bytes = read_bounded_bytes(sig_resp.body_mut().as_reader(), 4096)?;
    let sig_text = String::from_utf8(sig_bytes)
        .map_err(|_| BlinkError::Crypto("update signature is not valid UTF-8".into()))?;
    Ok((manifest_bytes, sig_text))
}

/// Stream an update artifact to `part_path`, computing SHA-256 on the fly, enforcing size
/// limits, and supporting immediate cancellation via `cancel_flag`.
pub(crate) fn download_artifact_to_part<F>(
    url: &str,
    part_path: &Path,
    expected_size: u64,
    allow_insecure_http: bool,
    cancel_flag: &Arc<AtomicBool>,
    mut on_progress: F,
) -> BlinkResult<(String, u64)>
where
    F: FnMut(u64, u64),
{
    validate_update_url(url, allow_insecure_http)?;
    if expected_size == 0 || expected_size > MAX_UPDATE_ARTIFACT_BYTES {
        return Err(BlinkError::InvalidArgument(
            "update artifact size out of allowed bounds".into(),
        ));
    }
    if let Some(parent) = part_path.parent() {
        fs::create_dir_all(parent).map_err(|e| BlinkError::Storage(e.to_string()))?;
    }

    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(DOWNLOAD_CONNECT_TIMEOUT))
        .timeout_recv_body(Some(Duration::from_secs(60)))
        .user_agent(UPDATER_USER_AGENT)
        .max_redirects(5)
        .build();
    let agent: ureq::Agent = config.into();

    let mut resp = agent
        .get(url)
        .call()
        .map_err(|e| BlinkError::Network(format!("download failed: {e}")))?;
    let mut reader = resp.body_mut().as_reader();

    let mut file = File::create(part_path).map_err(|e| BlinkError::Storage(e.to_string()))?;
    let mut hasher = Sha256Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();

    loop {
        if cancel_flag.load(Ordering::Acquire) {
            drop(file);
            let _ = fs::remove_file(part_path);
            return Err(BlinkError::Internal("update download cancelled".into()));
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(part_path);
                return Err(BlinkError::Network(format!("download stream failed: {e}")));
            }
        };
        let next_total = downloaded.saturating_add(n as u64);
        if next_total > MAX_UPDATE_ARTIFACT_BYTES || next_total > expected_size.saturating_add(1024)
        {
            drop(file);
            let _ = fs::remove_file(part_path);
            return Err(BlinkError::Crypto(
                "downloaded update exceeds expected size".into(),
            ));
        }
        if let Err(e) = file.write_all(&buf[..n]) {
            drop(file);
            let _ = fs::remove_file(part_path);
            return Err(BlinkError::Storage(e.to_string()));
        }
        hasher.update(&buf[..n]);
        downloaded = next_total;
        if last_emit.elapsed() >= PROGRESS_EMIT_INTERVAL || downloaded >= expected_size {
            on_progress(downloaded, expected_size);
            last_emit = Instant::now();
        }
    }

    file.sync_all().map_err(|e| BlinkError::Storage(e.to_string()))?;
    drop(file);

    if downloaded != expected_size {
        let _ = fs::remove_file(part_path);
        return Err(BlinkError::Crypto(format!(
            "update size mismatch: expected {expected_size}, got {downloaded}"
        )));
    }
    on_progress(downloaded, expected_size);
    Ok((hasher.finalize_hex(), downloaded))
}
