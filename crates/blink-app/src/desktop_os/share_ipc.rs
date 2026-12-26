//! Single-instance loopback IPC and CLI argument parsing for OS Quick Drop sharing.
//!
//! When BlinkIM is invoked from an OS context menu or Send To shortcut with
//! `--quick-drop <path1> [path2 ...]` (or bare existing file/folder paths), a secondary
//! process forwards the paths over localhost TCP (`127.0.0.1:<port>`) authenticated by a
//! per-session random token stored in `<data_dir>/share_ipc.json` (`0600` on Unix) and exits.

use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const SHARE_IPC_FILENAME: &str = "share_ipc.json";
const MAX_IPC_LINE_BYTES: usize = 64 * 1024;
pub(crate) const MAX_SHARE_PATHS: usize = 256;
const IPC_CONNECT_TIMEOUT: Duration = Duration::from_millis(800);
const IPC_IO_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Serialize, Deserialize)]
struct ShareIpcInfo {
    port: u16,
    token: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ShareIpcRequest {
    token: String,
    paths: Vec<String>,
}

/// Parses CLI arguments (excluding argv[0]) for Quick Drop share paths.
pub fn parse_quick_drop_args<I, S>(args: I) -> Vec<PathBuf>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut raw_paths: Vec<PathBuf> = Vec::new();
    let mut after_quick_drop = false;

    for arg in args {
        let s = arg.as_ref().trim();
        if s.is_empty() {
            continue;
        }
        if s == "--quick-drop" {
            after_quick_drop = true;
            continue;
        }
        if let Some(rest) = s.strip_prefix("--quick-drop=") {
            if !rest.is_empty() {
                raw_paths.push(PathBuf::from(rest));
            }
            after_quick_drop = true;
            continue;
        }
        if s == "--" {
            after_quick_drop = true;
            continue;
        }
        if !after_quick_drop && s.starts_with('-') {
            continue;
        }
        raw_paths.push(PathBuf::from(s));
    }

    dedup_existing_paths(raw_paths)
}

/// Filters `paths` to existing filesystem entries, deduplicating by canonical path and
/// capping at `MAX_SHARE_PATHS` (256).
pub(crate) fn dedup_existing_paths(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut out = Vec::new();
    for path in paths {
        if out.len() >= MAX_SHARE_PATHS {
            break;
        }
        if !path.exists() {
            continue;
        }
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if seen.insert(key) {
            out.push(path);
        }
    }
    out
}

fn generate_ipc_token() -> Option<String> {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 32];
    rng.fill(&mut bytes).ok()?;
    Some(hex::encode(bytes))
}

fn share_ipc_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SHARE_IPC_FILENAME)
}

fn write_ipc_info(path: &Path, info: &ShareIpcInfo) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_vec(info).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Attempts to forward `paths` to an already-running BlinkIM instance sharing `data_dir`.
pub fn try_forward_share_to_running_instance(data_dir: &Path, paths: &[PathBuf]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let info_path = share_ipc_path(data_dir);
    let raw = match std::fs::read(&info_path) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let info: ShareIpcInfo = match serde_json::from_slice(&raw) {
        Ok(i) => i,
        Err(_) => return false,
    };
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), info.port);
    let mut stream = match TcpStream::connect_timeout(&addr, IPC_CONNECT_TIMEOUT) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let _ = stream.set_read_timeout(Some(IPC_IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IPC_IO_TIMEOUT));

    let req = ShareIpcRequest {
        token: info.token,
        paths: paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    };
    let mut payload = match serde_json::to_string(&req) {
        Ok(s) => s,
        Err(_) => return false,
    };
    payload.push('\n');
    if stream.write_all(payload.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }
    let mut reply = String::new();
    let mut reader = BufReader::new(stream);
    matches!(reader.read_line(&mut reply), Ok(n) if n > 0 && reply.trim() == "OK")
}

/// RAII guard that stops the loopback share IPC listener and removes `share_ipc.json` on drop.
pub(crate) struct ShareIpcGuard {
    shutdown: Arc<AtomicBool>,
    port: u16,
    info_path: PathBuf,
}

impl Drop for ShareIpcGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.port);
        let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(100));
        let _ = std::fs::remove_file(&self.info_path);
    }
}

/// Starts the loopback share IPC listener for the primary BlinkIM instance.
pub(crate) fn start_share_ipc_listener<F>(data_dir: &Path, on_paths: F) -> Option<ShareIpcGuard>
where
    F: Fn(Vec<PathBuf>) + Send + 'static,
{
    let token = generate_ipc_token()?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let info_path = share_ipc_path(data_dir);
    if let Err(err) = write_ipc_info(&info_path, &ShareIpcInfo { port, token: token.clone() }) {
        tracing::warn!("failed to write share_ipc.json: {err}");
        return None;
    }

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_thread = shutdown.clone();
    std::thread::Builder::new()
        .name("blink-share-ipc".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                if shutdown_thread.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = incoming else {
                    continue;
                };
                handle_ipc_connection(stream, &token, &on_paths);
            }
        })
        .ok()?;

    Some(ShareIpcGuard {
        shutdown,
        port,
        info_path,
    })
}

fn handle_ipc_connection<F>(stream: TcpStream, expected_token: &str, on_paths: &F)
where
    F: Fn(Vec<PathBuf>),
{
    let _ = stream.set_read_timeout(Some(IPC_IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IPC_IO_TIMEOUT));

    let mut buf = Vec::new();
    let mut reader = BufReader::new(stream);
    let mut limited = (&mut reader).take(MAX_IPC_LINE_BYTES as u64);
    if limited.read_until(b'\n', &mut buf).is_err() || buf.is_empty() {
        return;
    }
    let req: ShareIpcRequest = match serde_json::from_slice(&buf) {
        Ok(r) => r,
        Err(_) => {
            let _ = reader.into_inner().write_all(b"ERR\n");
            return;
        }
    };
    let valid_token = req.token.len() == expected_token.len()
        && req
            .token
            .as_bytes()
            .iter()
            .zip(expected_token.as_bytes().iter())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    let mut inner = reader.into_inner();
    if !valid_token {
        let _ = inner.write_all(b"ERR\n");
        return;
    }
    let paths = dedup_existing_paths(req.paths.into_iter().map(PathBuf::from));
    if !paths.is_empty() {
        on_paths(paths);
    }
    let _ = inner.write_all(b"OK\n");
    let _ = inner.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn make_temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "blink_share_ipc_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parse_quick_drop_args_handles_flags_and_dedups() {
        let dir = make_temp_dir("parse");
        let f1 = dir.join("a.txt");
        let f2 = dir.join("b.txt");
        std::fs::write(&f1, b"a").unwrap();
        std::fs::write(&f2, b"b").unwrap();
        let missing = dir.join("missing.txt");

        let parsed = parse_quick_drop_args([
            "--unknown-flag",
            "--quick-drop",
            f1.to_str().unwrap(),
            missing.to_str().unwrap(),
            f1.to_str().unwrap(),
            f2.to_str().unwrap(),
        ]);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0], f1);
        assert_eq!(parsed[1], f2);

        let eq_arg = format!("--quick-drop={}", f2.display());
        let parsed_eq = parse_quick_drop_args([eq_arg.as_str()]);
        assert_eq!(parsed_eq, vec![f2.clone()]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn share_ipc_roundtrip_token_auth_and_cleanup() {
        let dir = make_temp_dir("ipc");
        let sample = dir.join("report.pdf");
        std::fs::write(&sample, b"pdf").unwrap();

        let received: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
        let recv_clone = received.clone();
        let guard = start_share_ipc_listener(&dir, move |paths| {
            recv_clone.lock().unwrap().extend(paths);
        })
        .expect("listener starts");

        assert!(share_ipc_path(&dir).exists());
        assert!(try_forward_share_to_running_instance(
            &dir,
            std::slice::from_ref(&sample)
        ));
        assert_eq!(*received.lock().unwrap(), vec![sample.clone()]);

        let info: ShareIpcInfo =
            serde_json::from_slice(&std::fs::read(share_ipc_path(&dir)).unwrap()).unwrap();
        let mut bad_stream = TcpStream::connect((Ipv4Addr::LOCALHOST, info.port)).unwrap();
        let bad_req = serde_json::to_string(&ShareIpcRequest {
            token: "0000".repeat(16),
            paths: vec![sample.to_string_lossy().into_owned()],
        })
        .unwrap();
        writeln!(bad_stream, "{bad_req}").unwrap();
        let mut reply = String::new();
        BufReader::new(bad_stream).read_line(&mut reply).unwrap();
        assert_eq!(reply.trim(), "ERR");
        assert_eq!(received.lock().unwrap().len(), 1);

        drop(guard);
        assert!(!share_ipc_path(&dir).exists());
        assert!(!try_forward_share_to_running_instance(&dir, &[sample]));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dedup_existing_paths_caps_at_max_and_enforces_unix_mode() {
        let dir = make_temp_dir("cap");
        let mut all = Vec::with_capacity(MAX_SHARE_PATHS + 16);
        for i in 0..(MAX_SHARE_PATHS + 10) {
            let p = dir.join(format!("f_{i:03}.txt"));
            std::fs::write(&p, b"x").unwrap();
            all.push(p);
        }
        // Inject a duplicate of the first path
        all.insert(1, all[0].clone());

        let deduped = dedup_existing_paths(all);
        assert_eq!(deduped.len(), MAX_SHARE_PATHS);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let guard = start_share_ipc_listener(&dir, |_| {}).expect("listener starts");
            let mode = std::fs::metadata(share_ipc_path(&dir))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
            drop(guard);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
