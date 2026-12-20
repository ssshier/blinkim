use super::*;
use blink_core::{current_wall_ms, TrustLevel};
use std::path::Path;
    use crate::{BlinkConfig, MemoryAdapters};
    use blink_core::DEFAULT_AUTO_DOWNLOAD_LIMIT;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    struct TestTempDir(PathBuf);
    impl TestTempDir {
        fn new(tag: &str) -> Self {
            static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let pid = std::process::id();
            let now = current_wall_ms();
            let path = std::env::temp_dir().join(format!("blinkim_qd_{tag}_{pid}_{now}_{seq}"));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn start_disk_node(name: &str, data_dir: &Path) -> Arc<BlinkClient> {
        let adapt = Arc::new(MemoryAdapters::default());
        BlinkClient::start(
            BlinkConfig {
                data_dir: data_dir.to_string_lossy().into_owned(),
                device_name: name.into(),
                listen_port: 0,
                auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                enable_lan_discovery: false,
            },
            adapt,
        )
        .unwrap()
    }

    fn connect_nodes(a: &Arc<BlinkClient>, b: &Arc<BlinkClient>, trust: TrustLevel) {
        let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), a.local_addr().port());
        let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), b.local_addr().port());
        let mut info_a = a.store.get_device(a.self_device_id()).unwrap().unwrap();
        let mut info_b = b.store.get_device(b.self_device_id()).unwrap().unwrap();
        for dev in [&mut info_a, &mut info_b] {
            dev.is_self = false;
            dev.trust_level = trust;
        }
        a.add_manual_peer(info_b.clone(), addr_b).unwrap();
        b.add_manual_peer(info_a.clone(), addr_a).unwrap();
        if trust != TrustLevel::Unverified {
            info_b.last_ip = Some(addr_b.ip().to_string());
            info_b.port = addr_b.port();
            info_b.online = true;
            a.store.upsert_device(&info_b).unwrap();
            a.discovered.write().insert(info_b.device_id, info_b);

            info_a.last_ip = Some(addr_a.ip().to_string());
            info_a.port = addr_a.port();
            info_a.online = true;
            b.store.upsert_device(&info_a).unwrap();
            b.discovered.write().insert(info_a.device_id, info_a);
        }
    }

    fn wait_session_status(
        client: &Arc<BlinkClient>,
        session_id: [u8; 16],
        want: QuickDropStatus,
        timeout: Duration,
    ) -> QuickDropSessionView {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(s) = client
                .list_quick_drop_sessions()
                .into_iter()
                .find(|s| s.session_id == session_id)
            {
                if s.status == want {
                    return s;
                }
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for QuickDrop status {:?}, current sessions: {:?}",
                want,
                client.list_quick_drop_sessions()
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn quick_drop_path_sanitization_blocks_traversal_and_normalizes() {
        assert_eq!(
            sanitize_quick_drop_rel_path("project/src/main.rs").unwrap(),
            "project/src/main.rs"
        );
        assert_eq!(
            sanitize_quick_drop_rel_path(r"folder\sub\doc.pdf").unwrap(),
            "folder/sub/doc.pdf"
        );
        assert!(sanitize_quick_drop_rel_path("../secret.txt").is_err());
        assert!(sanitize_quick_drop_rel_path("a/../../etc/passwd").is_err());
        assert!(sanitize_quick_drop_rel_path("/etc/passwd").is_err());
        assert!(sanitize_quick_drop_rel_path(r"C:\Windows\win.ini").is_err());
        assert!(sanitize_quick_drop_rel_path("bad\0name.txt").is_err());
        assert!(sanitize_quick_drop_rel_path("").is_err());
        assert!(sanitize_quick_drop_rel_path(".").is_err());
    }

    #[test]
    fn quick_drop_self_cluster_auto_accept_multifile_and_folder_zero_im_storage() {
        let tmp = TestTempDir::new("self_cluster");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");
        let src_dir = tmp.path().join("src_payload");
        std::fs::create_dir_all(src_dir.join("bundle/nested")).unwrap();

        let standalone = tmp.path().join("readme.txt");
        std::fs::write(&standalone, b"hello quick drop standalone").unwrap();
        let nested_file = src_dir.join("bundle/nested/data.bin");
        let nested_bytes: Vec<u8> = (0..(128 * 1024)).map(|i| (i % 251) as u8).collect();
        std::fs::write(&nested_file, &nested_bytes).unwrap();
        let empty_file = src_dir.join("bundle/empty.txt");
        std::fs::write(&empty_file, b"").unwrap();

        let a = start_disk_node("Mac-A", &dir_a);
        let b = start_disk_node("Phone-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::SelfCluster);

        let session = a
            .send_quick_drop(
                b.self_device_id(),
                vec![
                    standalone.to_string_lossy().into_owned(),
                    src_dir.join("bundle").to_string_lossy().into_owned(),
                ],
            )
            .unwrap();
        assert_eq!(session.files.len(), 3);
        assert!(session.files.iter().all(|f| f.blake3_verified));

        let recv_done =
            wait_session_status(&b, session.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        let send_done =
            wait_session_status(&a, session.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        assert_eq!(recv_done.completed_files, 3);
        assert_eq!(send_done.completed_files, 3);

        // Verify exact folder tree & file contents on receiver disk
        assert_eq!(
            std::fs::read(save_b.join("readme.txt")).unwrap(),
            b"hello quick drop standalone"
        );
        assert_eq!(
            std::fs::read(save_b.join("bundle/nested/data.bin")).unwrap(),
            nested_bytes
        );
        assert_eq!(std::fs::read(save_b.join("bundle/empty.txt")).unwrap(), b"");

        // Verify ZERO IM storage footprint (no blobs on disk, no DB blobs, no IM messages)
        assert_eq!(std::fs::read_dir(dir_a.join("blobs")).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(dir_b.join("blobs")).unwrap().count(), 0);
        assert!(a.store.list_blobs(100).unwrap().is_empty());
        assert!(b.store.list_blobs(100).unwrap().is_empty());
        for conv in a.list_conversations().unwrap() {
            assert!(a.list_messages(conv.conv_id, None, 50).unwrap().is_empty());
        }
        for conv in b.list_conversations().unwrap() {
            assert!(b.list_messages(conv.conv_id, None, 50).unwrap().is_empty());
        }

        // Sending same filename again creates unique suffixed copy without overwriting
        let session2 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![standalone.to_string_lossy().into_owned()],
            )
            .unwrap();
        let recv2 = wait_session_status(
            &b,
            session2.session_id,
            QuickDropStatus::Completed,
            Duration::from_secs(10),
        );
        assert_eq!(recv2.saved_paths.len(), 1);
        assert!(recv2.saved_paths[0].ends_with("readme (1).txt"));
        assert!(save_b.join("readme (1).txt").is_file());

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn quick_drop_large_file_streaming_mode_skips_prehash_and_matches_bytes() {
        let tmp = TestTempDir::new("streaming");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");

        let large_file = tmp.path().join("big_video.bin");
        let payload: Vec<u8> = (0..(2 * 1024 * 1024 + 345_678))
            .map(|i| ((i * 31 + 7) % 256) as u8)
            .collect();
        std::fs::write(&large_file, &payload).unwrap();

        let a = start_disk_node("Mac-A", &dir_a);
        let b = start_disk_node("Mac-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::SelfCluster);

        // Force streaming mode using a 512 KiB threshold
        let session = a
            .send_quick_drop_with_threshold(
                b.self_device_id(),
                vec![large_file.to_string_lossy().into_owned()],
                512 * 1024,
            )
            .unwrap();
        assert_eq!(session.files.len(), 1);
        assert!(!session.files[0].blake3_verified);

        wait_session_status(&b, session.session_id, QuickDropStatus::Completed, Duration::from_secs(15));
        wait_session_status(&a, session.session_id, QuickDropStatus::Completed, Duration::from_secs(15));

        let received = std::fs::read(save_b.join("big_video.bin")).unwrap();
        assert_eq!(received.len(), payload.len());
        assert_eq!(received, payload);

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn quick_drop_unverified_peer_requires_confirm_and_never_elevates_trust() {
        let tmp = TestTempDir::new("unverified");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");

        let sample = tmp.path().join("notes.txt");
        std::fs::write(&sample, b"unverified peer payload").unwrap();

        let a = start_disk_node("Guest-A", &dir_a);
        let b = start_disk_node("Host-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::Unverified);

        // Default policy is AutoAcceptSelf -> Unverified peer must pause in PendingOffer
        assert_eq!(
            b.quick_drop_receive_policy(),
            QuickDropReceivePolicy::AutoAcceptSelf
        );
        let s1 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s1.session_id, QuickDropStatus::PendingOffer, Duration::from_secs(5));

        // Accept -> transfer succeeds, trust level remains Unverified
        b.respond_quick_drop(s1.session_id, true, None).unwrap();
        wait_session_status(&b, s1.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        wait_session_status(&a, s1.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        assert_eq!(
            std::fs::read(save_b.join("notes.txt")).unwrap(),
            b"unverified peer payload"
        );
        let peer_after = b.store.get_device(a.self_device_id()).unwrap().unwrap();
        assert_eq!(peer_after.trust_level, TrustLevel::Unverified);

        // Decline path
        let s2 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s2.session_id, QuickDropStatus::PendingOffer, Duration::from_secs(5));
        b.respond_quick_drop(s2.session_id, false, None).unwrap();
        wait_session_status(&b, s2.session_id, QuickDropStatus::Declined, Duration::from_secs(5));
        wait_session_status(&a, s2.session_id, QuickDropStatus::Declined, Duration::from_secs(5));

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn quick_drop_receive_policies_and_cancel() {
        let tmp = TestTempDir::new("policy");
        let dir_a = tmp.path().join("node_a");
        let dir_b = tmp.path().join("node_b");
        let save_b = tmp.path().join("downloads_b");

        let sample = tmp.path().join("clip.txt");
        std::fs::write(&sample, b"policy test").unwrap();

        let a = start_disk_node("Mac-A", &dir_a);
        let b = start_disk_node("Phone-B", &dir_b);
        b.set_quick_drop_save_dir(Some(save_b.clone()));
        connect_nodes(&a, &b, TrustLevel::SelfCluster);

        // AlwaysAsk forces PendingOffer even for SelfCluster; cancel notifies both sides
        b.set_quick_drop_receive_policy(QuickDropReceivePolicy::AlwaysAsk);
        let s1 = a
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s1.session_id, QuickDropStatus::PendingOffer, Duration::from_secs(5));
        a.cancel_quick_drop(s1.session_id).unwrap();
        wait_session_status(&a, s1.session_id, QuickDropStatus::Cancelled, Duration::from_secs(5));
        wait_session_status(&b, s1.session_id, QuickDropStatus::Cancelled, Duration::from_secs(5));

        // AutoAcceptAll accepts even Unverified peer automatically
        let c = start_disk_node("Guest-C", &tmp.path().join("node_c"));
        connect_nodes(&c, &b, TrustLevel::Unverified);
        b.set_quick_drop_receive_policy(QuickDropReceivePolicy::AutoAcceptAll);
        let s2 = c
            .send_quick_drop(
                b.self_device_id(),
                vec![sample.to_string_lossy().into_owned()],
            )
            .unwrap();
        wait_session_status(&b, s2.session_id, QuickDropStatus::Completed, Duration::from_secs(10));
        wait_session_status(&c, s2.session_id, QuickDropStatus::Completed, Duration::from_secs(10));

        a.shutdown();
        b.shutdown();
        c.shutdown();
    }
