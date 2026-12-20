//! Layer 4: SDK end-to-end file transfer, resume, group fanout, and FFI benchmarks.

use blink_core::{BlinkEvent, MessageBody, TrustLevel};
use blink_crypto::{DeviceIdentity, StoredIdentitySecret};
use blink_ffi::{FfiBlinkClient, FfiBlinkConfig, FfiBlinkError, FfiPlatformAdapters};
use blink_sdk::{BlinkClient, BlinkConfig, MemoryAdapters, PlatformAdapters};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

use crate::harness::{
    device_info_from_identity, make_deterministic_bytes, print_row, run_sync, summarize,
    BenchResult, Cli, TempDir,
};

fn identity_from_adapter(adapt: &MemoryAdapters) -> DeviceIdentity {
    let raw = adapt.load_identity_secret().expect("stored identity");
    let secret: StoredIdentitySecret = serde_json::from_slice(&raw).unwrap();
    DeviceIdentity::from_stored(&secret)
}

fn connect_sdk_pair(
    a: &Arc<BlinkClient>,
    adapt_a: &MemoryAdapters,
    b: &Arc<BlinkClient>,
    adapt_b: &MemoryAdapters,
    trust: TrustLevel,
) {
    let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), a.local_addr().port());
    let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), b.local_addr().port());
    let id_a = identity_from_adapter(adapt_a);
    let id_b = identity_from_adapter(adapt_b);
    let info_a = device_info_from_identity(&id_a, &a.device_name(), trust);
    let info_b = device_info_from_identity(&id_b, &b.device_name(), trust);
    a.add_manual_peer(info_b, addr_b).unwrap();
    b.add_manual_peer(info_a, addr_a).unwrap();
}

fn wait_until<F: FnMut() -> bool>(timeout: Duration, mut pred: F) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out waiting for condition after {timeout:?}");
}

struct DummyFfiAdapters;

impl FfiPlatformAdapters for DummyFfiAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        None
    }
    fn save_identity_secret(&self, _bytes: Vec<u8>) -> Result<(), FfiBlinkError> {
        Ok(())
    }
    fn read_clipboard_text(&self) -> Result<String, FfiBlinkError> {
        Ok(String::new())
    }
    fn write_clipboard_text(&self, _text: String) -> Result<(), FfiBlinkError> {
        Ok(())
    }
}

pub fn bench_sdk_and_ffi(cli: &Cli, out: &mut Vec<BenchResult>) {
    let dir = TempDir::new("sdk");

    for &(name, size_mib, quick_it, full_it) in &[
        ("sdk/e2e_file_transfer_16mib", 16usize, 2usize, 5usize),
        ("sdk/e2e_file_transfer_64mib", 64usize, 1usize, 3usize),
    ] {
        if !cli.matches(name) {
            continue;
        }
        let iters = cli.iters(quick_it, full_it);
        let size_bytes = size_mib * 1024 * 1024;
        let mut payload = make_deterministic_bytes(size_bytes, size_mib as u8);
        let mut samples = Vec::with_capacity(iters);

        let adapt_a = Arc::new(MemoryAdapters::default());
        let adapt_b = Arc::new(MemoryAdapters::default());
        let a_dir = dir.path().join(format!("a-{size_mib}"));
        let b_dir = dir.path().join(format!("b-{size_mib}"));
        let client_a = BlinkClient::start(
            BlinkConfig {
                data_dir: a_dir.to_string_lossy().to_string(),
                device_name: "Sender".into(),
                listen_port: 0,
                auto_download_limit: 0,
                enable_lan_discovery: false,
            },
            adapt_a.clone(),
        )
        .unwrap();
        let client_b = BlinkClient::start(
            BlinkConfig {
                data_dir: b_dir.to_string_lossy().to_string(),
                device_name: "Receiver".into(),
                listen_port: 0,
                auto_download_limit: 0,
                enable_lan_discovery: false,
            },
            adapt_b.clone(),
        )
        .unwrap();
        connect_sdk_pair(&client_a, &adapt_a, &client_b, &adapt_b, TrustLevel::Verified);
        let chat = client_a.open_direct_chat(client_b.self_device_id()).unwrap();
        let _ = client_a.send_text(chat.conv_id, "warmup".into(), None, Vec::new());
        wait_until(Duration::from_secs(5), || {
            !client_b.list_messages(chat.conv_id, None, 1).unwrap().is_empty()
        });

        for it in 0..iters {
            payload[0] = (it as u8).wrapping_add(1);
            let src = dir.path().join(format!("src-{size_mib}-{it}.bin"));
            std::fs::write(&src, &payload).unwrap();
            let dl_dir = dir.path().join(format!("dl-{size_mib}-{it}"));

            let t0 = Instant::now();
            let msg = client_a
                .send_file(chat.conv_id, src.to_str().unwrap())
                .unwrap();
            let MessageBody::File {
                blake3_hash,
                total_chunks,
                ..
            } = msg.body
            else {
                panic!("expected file");
            };
            wait_until(Duration::from_secs(10), || {
                client_b.find_blob(&blake3_hash).unwrap().is_some()
            });
            let dest = client_b
                .request_message_download(msg.msg_id, dl_dir.clone())
                .unwrap();
            wait_until(Duration::from_secs(60), || {
                client_b
                    .find_blob(&blake3_hash)
                    .unwrap()
                    .is_some_and(|b| b.received_chunks >= total_chunks)
                    && dest.exists()
            });
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(std::fs::metadata(&dest).unwrap().len() as usize, size_bytes);
            let _ = std::fs::remove_file(&src);
            let _ = std::fs::remove_dir_all(&dl_dir);
        }

        client_a.shutdown();
        client_b.shutdown();
        let res = summarize(
            name,
            0,
            &samples,
            Some(1.0),
            Some(size_bytes as f64),
            BTreeMap::new(),
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("sdk/e2e_resume_32mib_50pct") {
        let iters = cli.iters(2, 4);
        let total_size = 32 * 1024 * 1024usize;
        let remaining_bytes = 16 * 1024 * 1024usize;
        let payload = make_deterministic_bytes(total_size, 0x77);
        let mut samples = Vec::with_capacity(iters);

        for it in 0..iters {
            let adapt_a = Arc::new(MemoryAdapters::default());
            let adapt_b = Arc::new(MemoryAdapters::default());
            let a_dir = dir.path().join(format!("ra-{it}"));
            let b_dir = dir.path().join(format!("rb-{it}"));
            let client_a = BlinkClient::start(
                BlinkConfig {
                    data_dir: a_dir.to_string_lossy().to_string(),
                    device_name: "ResumeA".into(),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt_a.clone(),
            )
            .unwrap();
            let client_b = BlinkClient::start(
                BlinkConfig {
                    data_dir: b_dir.to_string_lossy().to_string(),
                    device_name: "ResumeB".into(),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt_b.clone(),
            )
            .unwrap();
            connect_sdk_pair(&client_a, &adapt_a, &client_b, &adapt_b, TrustLevel::Verified);

            let src = dir.path().join(format!("rsrc-{it}.bin"));
            std::fs::write(&src, &payload).unwrap();
            let chat = client_a.open_direct_chat(client_b.self_device_id()).unwrap();
            let msg = client_a
                .send_file(chat.conv_id, src.to_str().unwrap())
                .unwrap();
            let MessageBody::File {
                blake3_hash,
                file_name,
                size_bytes,
                total_chunks,
                file_key,
                ..
            } = msg.body
            else {
                panic!("expected file");
            };
            assert_eq!(total_chunks, 32);
            wait_until(Duration::from_secs(10), || {
                client_b.find_blob(&blake3_hash).unwrap().is_some()
            });

            client_b.shutdown();
            let dl_dir = dir.path().join(format!("rdl-{it}"));
            std::fs::create_dir_all(&dl_dir).unwrap();
            let dest_path = dl_dir.join(&file_name);
            let mut part_os = dest_path.as_os_str().to_os_string();
            part_os.push(".blinkpart");
            let part_path = PathBuf::from(part_os);
            let mut partial = vec![0u8; total_size];
            partial[..remaining_bytes].copy_from_slice(&payload[..remaining_bytes]);
            std::fs::write(&part_path, &partial).unwrap();
            {
                let conn = rusqlite::Connection::open(b_dir.join("blinkim.db")).unwrap();
                let bitmap: [u8; 4] = [0xFF, 0xFF, 0x00, 0x00];
                conn.execute(
                    "UPDATE blobs SET local_path = ?1, received_chunks = 16, chunk_bitmap = ?2 WHERE blake3_hash = ?3",
                    rusqlite::params![dest_path.to_string_lossy().to_string(), bitmap.as_slice(), blake3_hash.as_slice()],
                )
                .unwrap();
            }

            let client_b2 = BlinkClient::start(
                BlinkConfig {
                    data_dir: b_dir.to_string_lossy().to_string(),
                    device_name: "ResumeB".into(),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt_b.clone(),
            )
            .unwrap();
            connect_sdk_pair(&client_a, &adapt_a, &client_b2, &adapt_b, TrustLevel::Verified);

            let t0 = Instant::now();
            let dest = client_b2
                .request_file_download(
                    client_a.self_device_id(),
                    blake3_hash,
                    file_name,
                    size_bytes,
                    total_chunks,
                    file_key,
                    dl_dir.clone(),
                )
                .unwrap();
            wait_until(Duration::from_secs(60), || {
                client_b2
                    .find_blob(&blake3_hash)
                    .unwrap()
                    .is_some_and(|b| b.received_chunks >= total_chunks)
                    && dest.exists()
            });
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert!(!part_path.exists());
            assert_eq!(std::fs::metadata(&dest).unwrap().len() as usize, total_size);

            client_a.shutdown();
            client_b2.shutdown();
            let _ = std::fs::remove_dir_all(&a_dir);
            let _ = std::fs::remove_dir_all(&b_dir);
            let _ = std::fs::remove_dir_all(&dl_dir);
            let _ = std::fs::remove_file(&src);
        }

        let res = summarize(
            "sdk/e2e_resume_32mib_50pct",
            0,
            &samples,
            Some(1.0),
            Some(remaining_bytes as f64),
            BTreeMap::from([("wire_mib".into(), "16".into()), ("file_mib".into(), "32".into())]),
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("sdk/group_fanout_10_members") {
        let adapt_sender = Arc::new(MemoryAdapters::default());
        let sender = BlinkClient::start(
            BlinkConfig {
                data_dir: ":memory:".into(),
                device_name: "Host".into(),
                listen_port: 0,
                auto_download_limit: 0,
                enable_lan_discovery: false,
            },
            adapt_sender.clone(),
        )
        .unwrap();
        let mut peers = Vec::with_capacity(9);
        let mut peer_ids = Vec::with_capacity(9);
        let mut rxs = Vec::with_capacity(9);
        for i in 0..9 {
            let adapt = Arc::new(MemoryAdapters::default());
            let c = BlinkClient::start(
                BlinkConfig {
                    data_dir: ":memory:".into(),
                    device_name: format!("Member-{i}"),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt.clone(),
            )
            .unwrap();
            connect_sdk_pair(&sender, &adapt_sender, &c, &adapt, TrustLevel::Verified);
            peer_ids.push(c.self_device_id());
            rxs.push(c.subscribe_channel());
            peers.push(c);
        }
        let group = sender.create_group("BenchGroup".into(), peer_ids).unwrap();
        wait_until(Duration::from_secs(10), || {
            peers.iter().all(|p| {
                p.list_conversations()
                    .unwrap()
                    .iter()
                    .any(|c| c.conv_id == group.conv_id)
            })
        });

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let warmup = 2usize;
        let iters = cli.iters(15, 40);
        let mut samples = Vec::with_capacity(iters);
        for run in 0..(warmup + iters) {
            let t0 = Instant::now();
            let sent = sender
                .send_text(group.conv_id, format!("fanout-{run}"), None, Vec::new())
                .unwrap();
            let target_id = sent.msg_id;
            rt.block_on(async {
                for rx in &mut rxs {
                    tokio::time::timeout(Duration::from_secs(10), async {
                        loop {
                            match rx.recv().await {
                                Ok(BlinkEvent::MessageReceived(m)) if m.msg_id == target_id => {
                                    break
                                }
                                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                                Err(broadcast::error::RecvError::Closed) => {
                                    panic!("event channel closed")
                                }
                            }
                        }
                    })
                    .await
                    .expect("fanout delivery timeout");
                }
            });
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if run >= warmup {
                samples.push(ms);
            }
        }
        for p in peers {
            p.shutdown();
        }
        sender.shutdown();
        let res = summarize(
            "sdk/group_fanout_10_members",
            warmup,
            &samples,
            Some(9.0),
            None,
            BTreeMap::from([("recipients".into(), "9".into())]),
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("ffi/list_messages_100_files") {
        let ffi_dir = dir.path().join("ffi");
        let ffi_client = FfiBlinkClient::start(
            FfiBlinkConfig {
                data_dir: ffi_dir.to_string_lossy().to_string(),
                device_name: "FfiBench".into(),
                listen_port: 0,
                auto_download_limit: 0,
            },
            Box::new(DummyFfiAdapters),
        )
        .unwrap();
        let convs = ffi_client.list_conversations().unwrap();
        let self_conv = convs[0].conv_id.clone();
        let files_dir = dir.path().join("ffi-files");
        std::fs::create_dir_all(&files_dir).unwrap();
        for i in 0..100usize {
            let fp = files_dir.join(format!("doc-{i:03}.bin"));
            std::fs::write(&fp, format!("file payload #{i:03}")).unwrap();
            ffi_client
                .send_file(self_conv.clone(), fp.to_string_lossy().to_string())
                .unwrap();
        }
        run_sync(
            cli,
            out,
            "ffi/list_messages_100_files",
            5,
            cli.iters(40, 150),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let list = ffi_client
                    .list_messages(self_conv.clone(), None, 100)
                    .unwrap();
                assert_eq!(list.len(), 100);
                black_box(list);
            },
        );
        ffi_client.shutdown();
    }
}
