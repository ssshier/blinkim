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
    fn totp_syncs_only_within_self_cluster_and_handles_multihop_older_hlc() {
        let (mac, mac_adapt) = start_test_node("Mac");
        let (phone, _) = start_test_node("Phone");
        let (home_pc, _) = start_test_node("HomePC");
        let (friend, _) = start_test_node("Friend");

        connect_pair(&mac, &phone);
        connect_pair(&phone, &home_pc);
        connect_pair(&phone, &friend);

        let mac_id = mac.self_device_id();
        let phone_id = phone.self_device_id();
        let home_id = home_pc.self_device_id();
        let friend_id = friend.self_device_id();

        mac.elevate_device_trust(phone_id, true).unwrap();
        phone.elevate_device_trust(mac_id, true).unwrap();
        phone.elevate_device_trust(home_id, true).unwrap();
        home_pc.elevate_device_trust(phone_id, true).unwrap();
        phone.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(phone_id, false).unwrap();

        let uri = "otpauth://totp/GitHub:alice@acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub";
        let preview = phone.preview_totp_uri(uri, 59).unwrap();
        assert!(preview.duplicate_entry_id.is_none());
        let added = phone
            .add_totp_from_uri(uri, None, None, "primary".into())
            .unwrap();
        let dup_preview = phone.preview_totp_uri(uri, 59).unwrap();
        assert_eq!(dup_preview.duplicate_entry_id, Some(added.id));

        wait_for(&mac, || mac.list_totp_codes(59).len() == 1);
        wait_for(&home_pc, || home_pc.list_totp_codes(59).len() == 1);
        std::thread::sleep(Duration::from_millis(180));
        assert!(friend.list_totp_codes(59).is_empty());

        // Sensitive copy writes locally and marks hash suppressed from auto-sync.
        mac.write_sensitive_clipboard_text("287082").unwrap();
        assert_eq!(mac_adapt.read_clipboard_text().unwrap(), "287082");
        let hash = *blake3::hash(b"287082").as_bytes();
        assert!(mac.clipboard_guard.should_ignore_local_event(&hash));

        // Verified (non-SelfCluster) peer cannot inject TOTP entries.
        let forged_entry = blink_core::TotpEntry {
            id: *uuid::Uuid::now_v7().as_bytes(),
            payload: blink_core::TotpEntryPayload {
                issuer: "Evil".into(),
                account: "x".into(),
                secret: b"12345678901234567890".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 1,
            },
            updated_at: HlcTimestamp::new(current_wall_ms() + 10_000, 0),
            updated_by: friend_id,
            deleted: false,
        };
        let phone_info = friend.store.get_device(phone_id).unwrap().unwrap();
        let phone_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), phone.local_addr().port());
        friend.send_totp_entries_to_peer(&phone_info, phone_addr, &[forged_entry]);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(phone.list_totp_codes(59).len(), 1);

        // Offline older-HLC entry on Mac still propagates Mac -> Phone -> HomePC via version digest.
        let old_id = *uuid::Uuid::now_v7().as_bytes();
        let old_entry = blink_core::TotpEntry {
            id: old_id,
            payload: blink_core::TotpEntryPayload {
                issuer: "LegacyVPN".into(),
                account: "ops".into(),
                secret: b"12345678901234567890".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 100,
            },
            updated_at: HlcTimestamp::new(100, 0),
            updated_by: mac_id,
            deleted: false,
        };
        mac.store.upsert_totp_entry(&old_entry).unwrap();
        mac.insert_totp_cache_lww(old_entry);

        phone.sync_totp_vault_now();
        wait_for(&phone, || phone.list_totp_codes(59).len() == 2);
        home_pc.sync_totp_vault_now();
        wait_for(&home_pc, || home_pc.list_totp_codes(59).len() == 2);
        assert!(friend.list_totp_codes(59).is_empty());

        // Update + tombstone delete propagate and clear secret bytes.
        mac.update_totp_entry(
            added.id,
            "GitHub Enterprise".into(),
            "alice@acme.test".into(),
            "updated".into(),
            true,
        )
        .unwrap();
        wait_for(&phone, || {
            phone
                .list_totp_codes(59)
                .iter()
                .any(|c| c.id == added.id && c.issuer == "GitHub Enterprise" && c.pinned)
        });
        phone.delete_totp_entry(old_id).unwrap();
        wait_for(&mac, || mac.list_totp_codes(59).len() == 1);
        wait_for(&home_pc, || home_pc.list_totp_codes(59).len() == 1);
        assert!(mac
            .store
            .get_totp_entry(old_id)
            .unwrap()
            .unwrap()
            .payload
            .secret
            .is_empty());

        mac.shutdown();
        phone.shutdown();
        home_pc.shutdown();
        friend.shutdown();
    }

    #[test]
    fn totp_encrypted_backup_uri_batch_and_google_auth_migration() {
        let (a, _) = start_test_node("VaultSource");
        let (b, _) = start_test_node("VaultTarget");
        let (c, _) = start_test_node("VaultUriTarget");
        let ts = 1_700_000_000u64;

        let gh = a
            .add_totp_from_uri(
                "otpauth://totp/GitHub:alice@example.com?secret=JBSWY3DPEHPK3PXP&issuer=GitHub",
                None,
                None,
                "work".into(),
            )
            .unwrap();
        let cf = a
            .add_totp_manual(
                "Cloudflare".into(),
                "ops@example.com".into(),
                "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into(),
                blink_core::TotpAlgorithm::Sha256,
                8,
                30,
                String::new(),
            )
            .unwrap();

        // 1) Encrypted .blinkbackup export/import + wrong passphrase rejection + dedupe.
        let archive = a
            .export_totp_backup_with_iterations("correct-horse-battery-staple", true, 10_000)
            .unwrap();
        assert!(b.import_totp_backup(&archive, "wrong-passphrase").is_err());

        let report = b
            .import_totp_backup(&archive, "correct-horse-battery-staple")
            .unwrap();
        assert_eq!(report.imported, 2);
        assert_eq!(report.skipped_duplicates, 0);
        assert_eq!(report.skipped_invalid, 0);
        assert!(report.has_identity);

        let a_codes: Vec<_> = a
            .list_totp_codes(ts)
            .into_iter()
            .map(|v| (v.issuer, v.account, v.code))
            .collect();
        let b_codes: Vec<_> = b
            .list_totp_codes(ts)
            .into_iter()
            .map(|v| (v.issuer, v.account, v.code))
            .collect();
        assert_eq!(a_codes, b_codes);

        // Second import must deduplicate both entries.
        let dup_report = b
            .import_totp_backup(&archive, "correct-horse-battery-staple")
            .unwrap();
        assert_eq!(dup_report.imported, 0);
        assert_eq!(dup_report.skipped_duplicates, 2);

        // 2) Standard otpauth:// URI batch export/import with duplicate and invalid lines.
        let exported_uris = a.export_totp_uris().unwrap();
        assert_eq!(exported_uris.len(), 2);
        let batch = vec![
            exported_uris[0].clone(),
            exported_uris[0].clone(),
            "not-a-valid-uri".to_string(),
            exported_uris[1].clone(),
        ];
        let uri_report = c.import_totp_uris(&batch).unwrap();
        assert_eq!(uri_report.imported, 2);
        assert_eq!(uri_report.skipped_duplicates, 1);
        assert_eq!(uri_report.skipped_invalid, 1);
        let c_codes = c.list_totp_codes(ts);
        assert_eq!(c_codes.len(), 2);
        assert!(c_codes.iter().any(|v| v.issuer == gh.issuer));
        assert!(c_codes.iter().any(|v| v.issuer == cf.issuer));

        // 3) Google Authenticator otpauth-migration://offline?data=... import.
        fn encode_pb_bytes(tag: u8, data: &[u8], out: &mut Vec<u8>) {
            out.push(tag);
            let mut n = data.len();
            while n >= 0x80 {
                out.push(((n as u8) & 0x7f) | 0x80);
                n >>= 7;
            }
            out.push(n as u8);
            out.extend_from_slice(data);
        }
        let mut otp_param = Vec::new();
        encode_pb_bytes(0x0a, b"12345678901234567890", &mut otp_param); // secret
        encode_pb_bytes(0x12, b"AWS:root@corp.io", &mut otp_param); // name
        encode_pb_bytes(0x1a, b"AWS", &mut otp_param); // issuer
        otp_param.extend_from_slice(&[0x20, 1, 0x28, 1, 0x30, 2]); // SHA1, 6 digits, TOTP

        let mut payload = Vec::new();
        encode_pb_bytes(0x0a, &otp_param, &mut payload);
        let b64 = {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut s = String::new();
            for chunk in payload.chunks(3) {
                let b0 = chunk[0] as u32;
                let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
                let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
                let triple = (b0 << 16) | (b1 << 8) | b2;
                s.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
                s.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
                s.push(if chunk.len() > 1 {
                    TABLE[((triple >> 6) & 0x3f) as usize] as char
                } else {
                    '='
                });
                s.push(if chunk.len() > 2 {
                    TABLE[(triple & 0x3f) as usize] as char
                } else {
                    '='
                });
            }
            s.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D")
        };
        let mig_uri = format!("otpauth-migration://offline?data={b64}");
        let mig_report = c.import_google_authenticator_migration(&mig_uri).unwrap();
        assert_eq!(mig_report.imported, 1);
        assert_eq!(c.list_totp_codes(ts).len(), 3);
        assert!(c
            .list_totp_codes(ts)
            .iter()
            .any(|v| v.issuer == "AWS" && v.account == "root@corp.io"));

        a.shutdown();
        b.shutdown();
        c.shutdown();
    }

