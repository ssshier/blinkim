#![allow(unused_imports)]
use super::{connect_pair, poll_event, start_test_node, start_test_pair, wait_for};
use crate::self_cluster;
use crate::signing::{
    group_key_sync_req_signing_bytes, self_upgrade_req_bytes, self_upgrade_resp_bytes,
    PEER_TIMEOUT_MS,
};
use crate::transfer::part_path_for;
use crate::{
    BlinkClient, BlinkConfig, BlinkEventListener, MemoryAdapters, PlatformAdapters,
    DEFAULT_MANAGED_BLOB_QUOTA_BYTES,
};
use blink_core::{
    current_wall_ms, BlinkEvent, BlobFrame, BlobRecord, ControlFrame, ConversationId,
    ClipboardContentType, ConversationSummary, ConversationType, DeliveryState, DeviceId,
    MemberRole,
    DeviceInfo, HlcTimestamp, MessageBody, MessageId, MessageView, MsgType, PairingQrPayload,
    PlatformOs, SelfClusterRosterEntry, TotpAlgorithm, TrustLevel, CLIPBOARD_PREVIEW_MAX_BYTES,
    DEFAULT_AUTO_DOWNLOAD_LIMIT, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::{DeviceIdentity, GroupKeyProvider};
use blink_net::NetInbound;
use blink_store::BlinkStore;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

    #[test]
    fn chunked_blake3_file_transfer_over_quic() {
        let (client_a, client_b, _, _) = start_test_pair();
        let bob_id = client_b.self_device_id();

        let tmp_dir = std::env::temp_dir().join(format!("blinkim-test-{}", current_wall_ms()));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_file = tmp_dir.join("sample.bin");
        let payload: Vec<u8> = (0..DEFAULT_CHUNK_SIZE + 100_000).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src_file, &payload).unwrap();

        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let file_msg = client_a
            .send_file(chat.conv_id, src_file.to_str().unwrap())
            .unwrap();
        let MessageBody::File {
            blake3_hash,
            total_chunks,
            ..
        } = file_msg.body
        else {
            panic!("expected file message");
        };
        assert_eq!(total_chunks, 2);

        let mut rx_b = client_b.subscribe_channel();
        let dl_dir = tmp_dir.join("downloads");
        // The phone has only the message ID, not the sender's file key or path.
        wait_for(&client_b, || {
            client_b.find_blob(&blake3_hash).unwrap().is_some()
        });
        assert!(client_b
            .find_blob(&blake3_hash)
            .unwrap()
            .unwrap()
            .local_path
            .is_none());
        let dest = client_b
            .request_message_download(file_msg.msg_id, dl_dir.clone())
            .unwrap();

        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(BlinkEvent::TransferProgress {
                        received_chunks,
                        total_chunks: tc,
                        ..
                    }) = rx_b.recv().await
                    {
                        if received_chunks >= tc {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("chunked file transfer timed out");
        });

        let downloaded = std::fs::read(&dest).unwrap();
        assert_eq!(downloaded.len(), payload.len());
        assert_eq!(*blake3::hash(&downloaded).as_bytes(), blake3_hash);
        assert_eq!(
            client_b
                .request_message_download(file_msg.msg_id, dl_dir.clone())
                .unwrap(),
            dest
        );
        client_b.store.recall_message(file_msg.msg_id).unwrap();
        assert!(client_b
            .request_message_download(file_msg.msg_id, dl_dir)
            .is_err());
        let _ = std::fs::remove_dir_all(&tmp_dir);

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn chunked_download_resumes_from_part_and_rejects_bad_total() {
        let (client_a, client_b, _, _) = start_test_pair();
        let alice_id = client_a.self_device_id();
        let bob_id = client_b.self_device_id();

        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-resume-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_file = tmp_dir.join("resume.bin");
        let payload: Vec<u8> = (0..DEFAULT_CHUNK_SIZE + 100_000).map(|i| ((i * 7 + 13) % 251) as u8).collect();
        std::fs::write(&src_file, &payload).unwrap();

        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let file_msg = client_a
            .send_file(chat.conv_id, src_file.to_str().unwrap())
            .unwrap();
        let MessageBody::File {
            blake3_hash,
            file_name,
            size_bytes,
            total_chunks,
            file_key,
            ..
        } = file_msg.body
        else {
            panic!("expected file message");
        };
        assert_eq!(total_chunks, 2);

        wait_for(&client_b, || {
            client_b.find_blob(&blake3_hash).unwrap().is_some()
        });

        let dl_dir = tmp_dir.join("downloads");
        // Mismatched total_chunks is rejected up front.
        assert!(client_b
            .request_file_download(
                alice_id,
                blake3_hash,
                file_name.clone(),
                size_bytes,
                total_chunks + 5,
                file_key,
                dl_dir.clone(),
            )
            .is_err());

        // Pre-seed chunk 0 in `.blinkpart` + persisted bitmap, and overwrite chunk 0 on sender's
        // blob file to prove chunk 0 is reused locally instead of re-downloaded.
        std::fs::create_dir_all(&dl_dir).unwrap();
        let expected_dest = dl_dir.join(&file_name);
        let part_path = part_path_for(&expected_dest);
        let mut partial = vec![0u8; payload.len()];
        partial[..DEFAULT_CHUNK_SIZE].copy_from_slice(&payload[..DEFAULT_CHUNK_SIZE]);
        std::fs::write(&part_path, &partial).unwrap();
        client_b
            .store
            .update_blob_chunk_bitmap(&blake3_hash, Some(&[0b0000_0001]))
            .unwrap();

        let sender_path = client_a
            .find_blob(&blake3_hash)
            .unwrap()
            .unwrap()
            .local_path
            .unwrap();
        let mut sender_corrupted = payload.clone();
        sender_corrupted[0] ^= 0xFF;
        std::fs::write(&sender_path, &sender_corrupted).unwrap();

        let dest = client_b
            .request_file_download(
                alice_id,
                blake3_hash,
                file_name,
                size_bytes,
                total_chunks,
                file_key,
                dl_dir,
            )
            .unwrap();
        assert_eq!(dest, expected_dest);

        wait_for(&client_b, || {
            client_b
                .find_blob(&blake3_hash)
                .unwrap()
                .is_some_and(|b| b.received_chunks == total_chunks)
                && dest.exists()
        });
        assert_eq!(std::fs::read(&dest).unwrap(), payload);
        assert!(!part_path.exists());
        assert_eq!(
            client_b.store.get_blob_chunk_bitmap(&blake3_hash).unwrap(),
            None
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn batched_multi_chunk_raw_transfer_over_quic() {
        let (client_a, client_b, _, _) = start_test_pair();
        let bob_id = client_b.self_device_id();
        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-batch-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_file = tmp_dir.join("multi.bin");
        // 4 full 1 MiB chunks + tail exercises batched RequestChunks + BlobChunkRaw.
        let payload: Vec<u8> = (0..DEFAULT_CHUNK_SIZE * 4 + 321_000)
            .map(|i| ((i * 31 + 7) % 251) as u8)
            .collect();
        std::fs::write(&src_file, &payload).unwrap();

        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let file_msg = client_a
            .send_file(chat.conv_id, src_file.to_str().unwrap())
            .unwrap();
        let MessageBody::File {
            blake3_hash,
            total_chunks,
            ..
        } = file_msg.body
        else {
            panic!("expected file message");
        };
        assert_eq!(total_chunks, 5);

        wait_for(&client_b, || {
            client_b.find_blob(&blake3_hash).unwrap().is_some()
        });
        let dl_dir = tmp_dir.join("downloads");
        let dest = client_b
            .request_message_download(file_msg.msg_id, dl_dir)
            .unwrap();
        wait_for(&client_b, || {
            client_b
                .find_blob(&blake3_hash)
                .unwrap()
                .is_some_and(|b| b.received_chunks == total_chunks)
                && dest.exists()
        });
        assert_eq!(std::fs::read(&dest).unwrap(), payload);

        let _ = std::fs::remove_dir_all(&tmp_dir);
        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn cancel_download_respects_keep_partial_flag() {
        let (client_a, client_b, _, _) = start_test_pair();
        let alice_id = client_a.self_device_id();
        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-cancel-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let dl_dir = tmp_dir.join("downloads");
        std::fs::create_dir_all(&dl_dir).unwrap();

        // Missing blob on Alice so download stays active and never finishes during the test.
        let hash = [0xABu8; 32];
        let size_bytes = (DEFAULT_CHUNK_SIZE * 2) as u64;
        let expected_dest = dl_dir.join("pending.bin");
        let part_path = part_path_for(&expected_dest);
        std::fs::write(&part_path, vec![0u8; size_bytes as usize]).unwrap();
        client_b
            .store
            .upsert_blob(&BlobRecord {
                blake3_hash: hash,
                file_name: "pending.bin".into(),
                size_bytes,
                mime_type: "application/octet-stream".into(),
                local_path: Some(expected_dest.to_string_lossy().to_string()),
                received_chunks: 1,
                total_chunks: 2,
            })
            .unwrap();
        client_b
            .store
            .update_blob_chunk_bitmap(&hash, Some(&[0b0000_0001]))
            .unwrap();

        client_b
            .request_file_download(alice_id, hash, "pending.bin".into(), size_bytes, 2, [1u8; 32], dl_dir.clone())
            .unwrap();
        assert!(client_b.cancel_download(hash, true).unwrap());
        assert!(part_path.exists());
        assert_eq!(
            client_b.store.get_blob_chunk_bitmap(&hash).unwrap(),
            Some(vec![0b0000_0001])
        );
        // Cancelling again when no longer active returns false, and keep_partial=false drops residue.
        assert!(!client_b.cancel_download(hash, false).unwrap());
        assert!(!part_path.exists());
        assert_eq!(client_b.store.get_blob_chunk_bitmap(&hash).unwrap(), None);

        // Fresh active cancel with keep_partial=false deletes part immediately.
        client_b
            .request_file_download(alice_id, hash, "pending.bin".into(), size_bytes, 2, [1u8; 32], dl_dir)
            .unwrap();
        assert!(part_path.exists());
        assert!(client_b.cancel_download(hash, false).unwrap());
        assert!(!part_path.exists());

        let _ = std::fs::remove_dir_all(&tmp_dir);
        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn blob_gc_removes_orphans_enforces_quota_and_preserves_external() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-gc-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let data_dir = tmp_dir.join("data");
        let client = BlinkClient::start(
            BlinkConfig {
                data_dir: data_dir.to_string_lossy().to_string(),
                device_name: "GC-Node".into(),
                listen_port: 0,
                auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                enable_lan_discovery: false,
            },
            Arc::new(MemoryAdapters::default()),
        )
        .unwrap();

        let blobs_dir = client.blobs_dir();
        let thumbs_dir = client.data_dir().join("thumbs");
        std::fs::create_dir_all(&blobs_dir).unwrap();
        std::fs::create_dir_all(&thumbs_dir).unwrap();

        // 1. Orphan managed blob + thumb + stale part file
        let orphan_hash = [0x11u8; 32];
        let orphan_path = blobs_dir.join(hex::encode(orphan_hash));
        let orphan_thumb = thumbs_dir.join(format!("{}.jpg", hex::encode(orphan_hash)));
        std::fs::write(&orphan_path, vec![1u8; 4096]).unwrap();
        std::fs::write(&orphan_thumb, vec![2u8; 512]).unwrap();
        client
            .store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: orphan_hash,
                    file_name: "orphan.bin".into(),
                    size_bytes: 4096,
                    mime_type: "application/octet-stream".into(),
                    local_path: Some(orphan_path.to_string_lossy().to_string()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                true,
            )
            .unwrap();
        client
            .set_blob_thumb_path(&orphan_hash, Some(&orphan_thumb.to_string_lossy()))
            .unwrap();

        let stale_part = blobs_dir.join("stale.blinkpart");
        std::fs::write(&stale_part, vec![3u8; 1024]).unwrap();

        // 2. External (unmanaged) orphan file in user folder — must never be deleted!
        let ext_hash = [0x22u8; 32];
        let ext_path = tmp_dir.join("user-file.bin");
        std::fs::write(&ext_path, vec![4u8; 8192]).unwrap();
        client
            .store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: ext_hash,
                    file_name: "user-file.bin".into(),
                    size_bytes: 8192,
                    mime_type: "application/octet-stream".into(),
                    local_path: Some(ext_path.to_string_lossy().to_string()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                false,
            )
            .unwrap();

        // 3. Two referenced managed blobs (sent via send_file) for quota LRU eviction
        let src_old = tmp_dir.join("old.bin");
        let src_new = tmp_dir.join("new.bin");
        std::fs::write(&src_old, vec![5u8; 10_000]).unwrap();
        std::fs::write(&src_new, vec![6u8; 10_000]).unwrap();
        let self_conv = client.self_conversation_id();
        let msg_old = client.send_file(self_conv, src_old.to_str().unwrap()).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        let msg_new = client.send_file(self_conv, src_new.to_str().unwrap()).unwrap();
        let old_hash = msg_old.body.referenced_blob_hash().unwrap();
        let new_hash = msg_new.body.referenced_blob_hash().unwrap();
        let old_cached = blobs_dir.join(hex::encode(old_hash));
        let new_cached = blobs_dir.join(hex::encode(new_hash));
        assert!(old_cached.exists() && new_cached.exists());

        let before = client.blob_storage_stats().unwrap();
        assert_eq!(before.managed_blobs, 3);
        assert_eq!(before.external_blobs, 1);
        assert_eq!(before.orphan_managed_blobs, 1);

        // Quota of 12_000 keeps only the newer 10_000-byte referenced managed blob.
        let report = client.run_blob_gc(12_000, 0).unwrap();
        assert_eq!(report.removed_orphan_blobs, 1);
        assert_eq!(report.removed_thumb_files, 1);
        assert_eq!(report.removed_part_files, 1);
        assert_eq!(report.evicted_quota_blobs, 1);
        assert!(report.freed_bytes >= 4096 + 512 + 1024 + 10_000);

        assert!(!orphan_path.exists());
        assert!(!orphan_thumb.exists());
        assert!(!stale_part.exists());
        assert!(ext_path.exists(), "external file must never be deleted");
        assert!(src_old.exists(), "user source hard-link target must remain intact");
        assert!(!old_cached.exists(), "oldest managed copy evicted by quota");
        assert!(new_cached.exists(), "newest managed copy kept within quota");
        // Quota eviction clears local_path but preserves DB metadata row for re-download.
        let old_row = client.find_blob(&old_hash).unwrap().unwrap();
        assert!(old_row.local_path.is_none());
        assert!(client.find_blob(&orphan_hash).unwrap().is_none());

        client.shutdown();
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

