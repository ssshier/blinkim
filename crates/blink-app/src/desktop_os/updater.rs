//! Platform-specific auto-update install handoff (Windows / macOS / Linux).
//!
//! - Windows spawns Inno Setup directly (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`), never via `cmd.exe`.
//! - macOS derives the running `.app` bundle from `current_exe()`, verifies parent writability,
//!   extracts via `ditto -x -k`, strips quarantine with `xattr -cr`, and atomically swaps with rollback.
//! - Linux verifies writability of `current_exe().parent()`, validates every USTAR tar entry against
//!   ZipSlip and symlinks before replacing only the `blink` binary atomically (`0755`).

use blink_core::{PendingUpdateRecord, MAX_UPDATE_ARTIFACT_BYTES};
use flate2::read::GzDecoder;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InstallLaunchOutcome {
    HandedOff,
    FallbackOpenFolder(PathBuf),
}

/// Resolves the enclosing `*.app` bundle from an executable path (`None` for bare binaries like `cargo run`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn resolve_macos_app_bundle(exe_path: &Path) -> Option<PathBuf> {
    exe_path
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
        .map(Path::to_path_buf)
}

/// Probes directory writability by creating and removing a unique temporary file.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub(crate) fn is_dir_writable(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(".blink-write-probe-{}-{nanos}", std::process::id()));
    OpenOptions::new().write(true).create_new(true).open(&probe).map(|_| {
        let _ = fs::remove_file(&probe);
    }).is_ok()
}

/// Fast preflight check so the caller only shuts down `BlinkClient` when self-install is possible.
pub(crate) fn can_self_install() -> bool {
    #[cfg(target_os = "windows")]
    { true }
    #[cfg(target_os = "macos")]
    {
        std::env::current_exe()
            .ok()
            .and_then(|exe| resolve_macos_app_bundle(&exe))
            .and_then(|app| app.parent().map(is_dir_writable))
            .unwrap_or(false)
    }
    #[cfg(target_os = "linux")]
    {
        if is_running_in_appimage() {
            return false;
        }
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(is_dir_writable))
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    { false }
}

/// Launches the verified platform installer or falls back to revealing the downloaded artifact.
#[allow(unused_variables)]
pub(crate) fn launch_platform_update(
    pending: &PendingUpdateRecord,
    restart_after: bool,
) -> Result<InstallLaunchOutcome, String> {
    let artifact = Path::new(&pending.artifact_path);
    if !artifact.is_file() {
        return Err("staged update artifact not found".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new(artifact);
        cmd.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
        if restart_after {
            cmd.arg("/AUTOSTART=1");
        }
        cmd.spawn().map_err(|e| format!("failed to launch installer: {e}"))?;
        Ok(InstallLaunchOutcome::HandedOff)
    }
    #[cfg(target_os = "macos")]
    { launch_macos_update(artifact, restart_after) }
    #[cfg(target_os = "linux")]
    { launch_linux_update(artifact, restart_after) }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        Ok(InstallLaunchOutcome::FallbackOpenFolder(
            artifact.parent().unwrap_or(artifact).to_path_buf(),
        ))
    }
}

#[cfg(target_os = "macos")]
fn fallback_open_macos(artifact: &Path) -> Result<InstallLaunchOutcome, String> {
    let parent = artifact.parent().unwrap_or(artifact).to_path_buf();
    let _ = std::process::Command::new("open").args(["-R"]).arg(artifact).spawn();
    Ok(InstallLaunchOutcome::FallbackOpenFolder(parent))
}

#[cfg(target_os = "macos")]
fn launch_macos_update(artifact: &Path, restart_after: bool) -> Result<InstallLaunchOutcome, String> {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;

    let exe = std::env::current_exe().map_err(|e| format!("resolve current_exe failed: {e}"))?;
    let Some(app_path) = resolve_macos_app_bundle(&exe) else {
        return fallback_open_macos(artifact);
    };
    if !app_path.parent().is_some_and(is_dir_writable) {
        return fallback_open_macos(artifact);
    }

    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("blinkim-update-{pid}.sh"));
    let script = concat!(
        "#!/bin/sh\n",
        "PID=\"$1\"; ZIP=\"$2\"; APP=\"$3\"; RESTART=\"$4\"\n",
        "PARENT=$(dirname \"$APP\")\n",
        "NEW_APP=\"$PARENT/BlinkIM.app.new\"; OLD_APP=\"$PARENT/BlinkIM.app.old\"\n",
        "STAGE=\"$PARENT/.blinkim-update-stage.$$\"\n",
        "trap 'rm -rf \"$STAGE\" \"$0\"' EXIT\n",
        "I=0\n",
        "while kill -0 \"$PID\" 2>/dev/null && [ \"$I\" -lt 75 ]; do sleep 0.2; I=$((I+1)); done\n",
        "if kill -0 \"$PID\" 2>/dev/null; then exit 1; fi\n",
        "rm -rf \"$NEW_APP\" \"$STAGE\" && mkdir -p \"$STAGE\" || exit 1\n",
        "ditto -x -k \"$ZIP\" \"$STAGE\" || exit 1\n",
        "if [ -d \"$STAGE/BlinkIM.app\" ]; then mv \"$STAGE/BlinkIM.app\" \"$NEW_APP\" || exit 1\n",
        "else FOUND=$(find \"$STAGE\" -maxdepth 2 -type d -name '*.app' | head -n 1)\n",
        "  if [ -n \"$FOUND\" ]; then mv \"$FOUND\" \"$NEW_APP\" || exit 1\n",
        "  elif [ -d \"$STAGE/Contents\" ]; then mv \"$STAGE\" \"$NEW_APP\" || exit 1\n",
        "  else exit 1; fi\n",
        "fi\n",
        "xattr -cr \"$NEW_APP\" 2>/dev/null || true\n",
        "rm -rf \"$OLD_APP\" && mv \"$APP\" \"$OLD_APP\" || exit 1\n",
        "if ! mv \"$NEW_APP\" \"$APP\"; then mv \"$OLD_APP\" \"$APP\" 2>/dev/null || true; exit 1; fi\n",
        "rm -rf \"$OLD_APP\"\n",
        "if [ \"$RESTART\" = \"1\" ]; then open \"$APP\"; fi\n",
    );

    fs::write(&script_path, script).map_err(|e| format!("write update script failed: {e}"))?;
    let _ = fs::set_permissions(&script_path, fs::Permissions::from_mode(0o700));
    std::process::Command::new("/bin/sh")
        .args([script_path.to_string_lossy().as_ref(), &pid.to_string()])
        .arg(artifact)
        .arg(&app_path)
        .arg(if restart_after { "1" } else { "0" })
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn macOS updater script failed: {e}"))?;
    Ok(InstallLaunchOutcome::HandedOff)
}

#[cfg(target_os = "linux")]
fn is_running_in_appimage() -> bool {
    super::is_appimage_env(std::env::var_os("APPIMAGE").as_deref())
}

#[cfg(target_os = "linux")]
fn launch_linux_update(artifact: &Path, restart_after: bool) -> Result<InstallLaunchOutcome, String> {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;

    if is_running_in_appimage() {
        let parent = artifact.parent().unwrap_or(artifact).to_path_buf();
        let _ = std::process::Command::new("xdg-open").arg(&parent).spawn();
        return Ok(InstallLaunchOutcome::FallbackOpenFolder(parent));
    }

    let exe = std::env::current_exe().map_err(|e| format!("resolve current_exe failed: {e}"))?;
    let Some(exe_dir) = exe.parent().filter(|p| is_dir_writable(p)) else {
        let parent = artifact.parent().unwrap_or(artifact).to_path_buf();
        let _ = std::process::Command::new("xdg-open").arg(&parent).spawn();
        return Ok(InstallLaunchOutcome::FallbackOpenFolder(parent));
    };

    let tmp_path = exe_dir.join(".blink.update.tmp");
    extract_linux_blink_binary(artifact, &tmp_path)?;
    if let Err(e) = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o755)) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("chmod updated binary failed: {e}"));
    }
    if let Err(e) = fs::rename(&tmp_path, &exe) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("atomic replace binary failed: {e}"));
    }
    if restart_after {
        std::process::Command::new(&exe)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("relaunch updated binary failed: {e}"))?;
    }
    Ok(InstallLaunchOutcome::HandedOff)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn read_tar_block<R: Read>(reader: &mut R) -> Result<Option<[u8; 512]>, String> {
    let mut block = [0u8; 512];
    let mut filled = 0usize;
    while filled < 512 {
        match reader.read(&mut block[filled..]) {
            Ok(0) if filled == 0 => return Ok(None),
            Ok(0) => return Err("truncated tar header".to_string()),
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("read tar header failed: {e}")),
        }
    }
    Ok(Some(block))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn cstr_field(bytes: &[u8]) -> Result<&str, String> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end]).map_err(|_| "invalid UTF-8 in tar header".to_string())
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_tar_size(bytes: &[u8]) -> Result<u64, String> {
    if bytes.first().is_some_and(|&b| (b & 0x80) != 0) {
        return Ok(bytes[1..].iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b)));
    }
    let raw = cstr_field(bytes)?.trim_matches(|c: char| c == ' ' || c == '\0');
    if raw.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(raw, 8).map_err(|_| format!("invalid octal tar size: {raw}"))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn validate_tar_entry_path(raw: &str) -> Result<Vec<String>, String> {
    if raw.is_empty() || raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\\') {
        return Err(format!("ZipSlip path rejected: {raw}"));
    }
    let mut parts = Vec::new();
    for comp in Path::new(raw).components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(seg) => {
                let s = seg.to_str().ok_or_else(|| "non-UTF8 tar path segment".to_string())?;
                if s.is_empty() || s.contains('\0') {
                    return Err(format!("invalid tar path segment: {raw}"));
                }
                parts.push(s.to_string());
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("ZipSlip path rejected: {raw}"));
            }
        }
    }
    Ok(parts)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn skip_exact<R: Read>(reader: &mut R, mut remaining: u64) -> Result<(), String> {
    let mut scratch = [0u8; 16 * 1024];
    while remaining > 0 {
        let cap = scratch.len();
        let n = reader
            .read(&mut scratch[..(remaining as usize).min(cap)])
            .map_err(|e| format!("read tar payload failed: {e}"))?;
        if n == 0 {
            return Err("unexpected EOF in tar entry".to_string());
        }
        remaining -= n as u64;
    }
    Ok(())
}

/// Safely extracts only the single `blink` binary from a `.tar.gz` archive using a pure-Rust
/// USTAR reader with strict ZipSlip (`..`, leading `/`) and symlink/hardlink rejection.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn extract_linux_blink_binary(archive_path: &Path, dest_path: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("open tar.gz failed: {e}"))?;
    let mut decoder = GzDecoder::new(file);
    let mut found_blink = false;
    let res = (|| -> Result<(), String> {
        while let Some(header) = read_tar_block(&mut decoder)? {
            if header.iter().all(|&b| b == 0) {
                break;
            }
            let name = cstr_field(&header[0..100])?;
            let prefix = cstr_field(&header[345..500])?;
            let full_path = if prefix.is_empty() { name.to_string() } else { format!("{prefix}/{name}") };
            let typeflag = header[156];
            let size = parse_tar_size(&header[124..136])?;
            let padded = size.checked_add(511).map(|n| (n / 512) * 512).ok_or("tar entry size overflow")?;
            if matches!(typeflag, b'x' | b'g') {
                skip_exact(&mut decoder, padded)?;
                continue;
            }
            if matches!(typeflag, b'1' | b'2') {
                return Err(format!("tar symlink/hardlink rejected: {full_path}"));
            }
            let parts = validate_tar_entry_path(&full_path)?;
            let is_regular = typeflag == b'0' || typeflag == 0;
            if is_regular && parts.last().map(String::as_str) == Some("blink") && parts.len() <= 2 {
                if size == 0 || size > MAX_UPDATE_ARTIFACT_BYTES {
                    return Err("blink binary size out of bounds".to_string());
                }
                let mut out = File::create(dest_path).map_err(|e| format!("create temp binary failed: {e}"))?;
                let copied = io::copy(&mut (&mut decoder).take(size), &mut out)
                    .map_err(|e| format!("extract blink binary failed: {e}"))?;
                if copied != size {
                    return Err("truncated blink binary in tar archive".to_string());
                }
                out.sync_all().map_err(|e| format!("sync binary failed: {e}"))?;
                skip_exact(&mut decoder, padded - size)?;
                found_blink = true;
            } else {
                skip_exact(&mut decoder, padded)?;
            }
        }
        if !found_blink {
            return Err("blink binary not found in tar.gz archive".to_string());
        }
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(dest_path);
    }
    res
}
