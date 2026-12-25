use crate::{BlinkClient, BlinkConfig, MemoryAdapters};
use blink_core::{
    UpdateManifest, UpdatePlatform, UpdatePlatformAsset, UpdateStatus, MAX_UPDATE_INSTALL_ATTEMPTS,
};
use blink_crypto::update_sig::{
    generate_update_signing_keypair, sign_update_manifest, Sha256Hasher,
};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "blinkim_upd_{prefix}_{}",
            uuid::Uuid::now_v7().simple()
        ));
        let _ = fs::create_dir_all(&dir);
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct MockUpdateServer {
    base_url: String,
    captured_requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockUpdateServer {
    fn start<F>(build_routes: F, chunk_delay_ms: u64) -> Self
    where
        F: FnOnce(&str) -> BTreeMap<String, Vec<u8>>,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base_url = format!("http://{addr}");
        let routes = build_routes(&base_url);
        listener.set_nonblocking(true).unwrap();

        let captured = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let captured_bg = captured.clone();

        let handle = thread::spawn(move || {
            while !stop_bg.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut req_buf = [0u8; 4096];
                        let n = stream.read(&mut req_buf).unwrap_or(0);
                        let req_str = String::from_utf8_lossy(&req_buf[..n]).to_string();
                        captured_bg.lock().push(req_str.clone());
                        let path = req_str
                            .lines()
                            .next()
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or("/");
                        if let Some(body) = routes.get(path) {
                            let header = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(header.as_bytes());
                            if chunk_delay_ms > 0 {
                                for chunk in body.chunks(4096) {
                                    if stream.write_all(chunk).is_err()
                                        || stop_bg.load(Ordering::Relaxed)
                                    {
                                        break;
                                    }
                                    let _ = stream.flush();
                                    thread::sleep(Duration::from_millis(chunk_delay_ms));
                                }
                            } else {
                                let _ = stream.write_all(body);
                            }
                        } else {
                            let _ = stream.write_all(
                                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        Self {
            base_url,
            captured_requests: captured,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for MockUpdateServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn wait_until<F: Fn() -> bool>(timeout_ms: u64, pred: F) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(timeout_ms) {
        if pred() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for condition");
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256Hasher::new();
    h.update(bytes);
    h.finalize_hex()
}

fn make_signed_manifest(
    seed: &[u8; 32],
    key_id: &str,
    version: &str,
    platform: UpdatePlatform,
    asset_url: &str,
    asset_bytes: &[u8],
    version_code: Option<u32>,
) -> (Vec<u8>, Vec<u8>) {
    let mut notes = BTreeMap::new();
    notes.insert("zh-CN".to_string(), "更新说明".to_string());
    notes.insert("en-US".to_string(), "Release notes".to_string());
    let mut platforms = BTreeMap::new();
    platforms.insert(
        platform.as_key().to_string(),
        UpdatePlatformAsset {
            url: asset_url.to_string(),
            sha256: sha256_bytes(asset_bytes),
            size_bytes: asset_bytes.len() as u64,
            version_code,
            min_version: Some("0.2.0".to_string()),
        },
    );
    let manifest = UpdateManifest {
        schema_version: 1,
        key_id: key_id.to_string(),
        version: version.to_string(),
        published_at: "2026-12-25T12:00:00Z".to_string(),
        release_notes: notes,
        platforms,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).unwrap();
    let sig_bytes = sign_update_manifest(seed, &manifest_bytes).into_bytes();
    (manifest_bytes, sig_bytes)
}

fn start_test_client(dir: &TempDirGuard) -> Arc<BlinkClient> {
    let cfg = BlinkConfig {
        data_dir: dir.0.to_string_lossy().to_string(),
        device_name: "SecretDeviceNick".to_string(),
        listen_port: 0,
        enable_lan_discovery: false,
        ..Default::default()
    };
    BlinkClient::start(cfg, Arc::new(MemoryAdapters::default())).unwrap()
}

/// T1 + T5 + T6 + T7 + T9: Full signed check -> download -> privacy check -> TOCTOU defense ->
/// circuit-breaker attempts -> startup cleanup preserving `blobs/`.
#[test]
fn t1_t5_t6_t7_t9_full_update_lifecycle_security_and_cleanup() {
    let dir = TempDirGuard::new("full_lifecycle");
    let (seed, pubk) = generate_update_signing_keypair();
    let payload = b"blinkim-signed-installer-payload-v0.3.0".repeat(256);

    let blobs_dir = dir.0.join("blobs");
    fs::create_dir_all(&blobs_dir).unwrap();
    let sentinel_blob = blobs_dir.join("keep_me.bin");
    fs::write(&sentinel_blob, b"important-blob").unwrap();

    let payload_for_srv = payload.clone();
    let srv = MockUpdateServer::start(
        move |base| {
            let asset_url = format!("{base}/BlinkIM-0.3.0-linux-x86_64.tar.gz");
            let (m, s) = make_signed_manifest(
                &seed,
                "test-k1",
                "0.3.0",
                UpdatePlatform::LinuxX64,
                &asset_url,
                &payload_for_srv,
                None,
            );
            let mut routes = BTreeMap::new();
            routes.insert("/latest.json".into(), m);
            routes.insert("/latest.json.sig".into(), s);
            routes.insert("/BlinkIM-0.3.0-linux-x86_64.tar.gz".into(), payload_for_srv);
            routes
        },
        0,
    );

    let client = start_test_client(&dir);
    let self_fp = client.self_fingerprint();
    client.updater.configure_for_tests(
        format!("{}/latest.json", srv.base_url),
        UpdatePlatform::LinuxX64,
        vec![("test-k1".into(), pubk)],
    );

    client
        .check_for_updates(true, "0.2.0".into(), None)
        .unwrap();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Available { .. })
    });

    client.start_update_download().unwrap();
    wait_until(4000, || {
        matches!(
            client.get_update_status(),
            UpdateStatus::ReadyToInstall { .. }
        )
    });

    // T9: Privacy check — zero device identifiers / nicknames in captured HTTP requests.
    let reqs = srv.captured_requests.lock().clone();
    assert!(reqs.len() >= 3);
    for r in &reqs {
        assert!(!r.contains("SecretDeviceNick"), "leaked nickname: {r}");
        assert!(!r.contains(&self_fp), "leaked fingerprint: {r}");
    }

    // T6: Circuit-breaker attempts increment up to MAX_UPDATE_INSTALL_ATTEMPTS
    for expected_attempt in 1..=MAX_UPDATE_INSTALL_ATTEMPTS {
        let rec = client
            .prepare_verified_update_install("0.2.0", None)
            .unwrap();
        assert_eq!(rec.attempts, expected_attempt);
    }
    assert!(client
        .prepare_verified_update_install("0.2.0", None)
        .is_err());
    assert!(client.get_pending_update().is_none());

    // T5: TOCTOU defense — tampering artifact bytes on disk after download fails pre-install check.
    client
        .check_for_updates(true, "0.2.0".into(), None)
        .unwrap();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Available { .. })
    });
    client.start_update_download().unwrap();
    wait_until(4000, || {
        matches!(
            client.get_update_status(),
            UpdateStatus::ReadyToInstall { .. }
        )
    });
    let pending = client.get_pending_update().unwrap();
    let mut disk_bytes = fs::read(&pending.artifact_path).unwrap();
    disk_bytes[0] ^= 0xff;
    fs::write(&pending.artifact_path, disk_bytes).unwrap();
    assert!(client
        .prepare_verified_update_install("0.2.0", None)
        .is_err());

    // T7: Startup cleanup when current_version >= pending.version + orphan .part removal.
    client
        .check_for_updates(true, "0.2.0".into(), None)
        .unwrap();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Available { .. })
    });
    client.start_update_download().unwrap();
    wait_until(4000, || {
        matches!(
            client.get_update_status(),
            UpdateStatus::ReadyToInstall { .. }
        )
    });
    let orphan_part = dir.0.join("updates").join("stale.part");
    fs::write(&orphan_part, b"partial").unwrap();
    client.cleanup_updates_on_startup("0.3.0", None);
    assert!(client.get_pending_update().is_none());
    assert!(!orphan_part.exists());
    assert!(sentinel_blob.exists(), "blobs/ must never be touched");

    // Corrupt pending.json is also safely cleaned on startup.
    let pending_path = dir.0.join("updates").join("pending.json");
    fs::write(&pending_path, b"{not-json").unwrap();
    client.cleanup_updates_on_startup("0.2.0", None);
    assert!(!pending_path.exists());

    client.shutdown();
}

/// T3: Offline failure is silent for auto-check (`manual = false`) and visible for manual check.
#[test]
fn t3_offline_silent_for_auto_and_visible_for_manual() {
    let dir = TempDirGuard::new("offline");
    let (_, pubk) = generate_update_signing_keypair();
    let client = start_test_client(&dir);
    client.updater.configure_for_tests(
        "http://127.0.0.1:1/latest.json".into(),
        UpdatePlatform::LinuxX64,
        vec![("k1".into(), pubk)],
    );

    client
        .check_for_updates(false, "0.2.0".into(), None)
        .unwrap();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Idle)
    });

    client
        .check_for_updates(true, "0.2.0".into(), None)
        .unwrap();
    wait_until(4000, || {
        matches!(
            client.get_update_status(),
            UpdateStatus::Failed { manual: true, .. }
        )
    });
    client.shutdown();
}

/// T4: Cancelling an in-flight download removes `.part` and returns to `Available`.
#[test]
fn t4_cancel_download_cleans_part_file_and_restores_available() {
    let dir = TempDirGuard::new("cancel");
    let (seed, pubk) = generate_update_signing_keypair();
    let payload = vec![0x42u8; 256 * 1024];

    let srv = MockUpdateServer::start(
        move |base| {
            let asset_url = format!("{base}/slow.apk");
            let (m, s) = make_signed_manifest(
                &seed,
                "k1",
                "0.3.0",
                UpdatePlatform::AndroidUniversal,
                &asset_url,
                &payload,
                Some(3),
            );
            let mut routes = BTreeMap::new();
            routes.insert("/latest.json".into(), m);
            routes.insert("/latest.json.sig".into(), s);
            routes.insert("/slow.apk".into(), payload);
            routes
        },
        25,
    );

    let client = start_test_client(&dir);
    client.updater.configure_for_tests(
        format!("{}/latest.json", srv.base_url),
        UpdatePlatform::AndroidUniversal,
        vec![("k1".into(), pubk)],
    );
    client
        .check_for_updates(true, "0.2.0".into(), Some(2))
        .unwrap();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Available { .. })
    });

    client.start_update_download().unwrap();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Downloading { .. })
    });
    client.cancel_update_download();
    wait_until(4000, || {
        matches!(client.get_update_status(), UpdateStatus::Available { .. })
    });

    let upd_dir = dir.0.join("updates");
    let has_part = fs::read_dir(&upd_dir)
        .ok()
        .map(|it| {
            it.flatten()
                .any(|e| e.path().extension().and_then(|x| x.to_str()) == Some("part"))
        })
        .unwrap_or(false);
    assert!(!has_part, ".part file must be removed after cancellation");

    client.shutdown();
}
