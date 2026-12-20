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
    fn self_cluster_auto_links_via_voucher_and_rejects_verified_and_forged() {
        let (pc1, _) = start_test_node("PC1");
        let (app, _) = start_test_node("App");
        let (pc2, _) = start_test_node("PC2");
        let (friend, _) = start_test_node("Friend");
        let (stranger, _) = start_test_node("Stranger");
        let (decoy, _) = start_test_node("Decoy");

        // Star topology only: PC1 and PC2 are never manually connected.
        connect_pair(&pc1, &app);
        connect_pair(&app, &pc2);
        connect_pair(&app, &friend);
        connect_pair(&pc1, &stranger);
        connect_pair(&pc1, &friend);

        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();
        let pc2_id = pc2.self_device_id();
        let friend_id = friend.self_device_id();
        let stranger_id = stranger.self_device_id();
        let decoy_info = decoy.store.get_device(decoy.self_device_id()).unwrap().unwrap();

        let mut rx_pc1 = pc1.events_tx.subscribe();
        let mut rx_pc2 = pc2.events_tx.subscribe();

        pc1.elevate_device_trust(app_id, true).unwrap();
        app.elevate_device_trust(pc1_id, true).unwrap();
        app.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(app_id, false).unwrap();
        pc1.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(pc1_id, false).unwrap();

        // Now pair PC2 with App as SelfCluster -> PC1 and PC2 auto-link via App.
        app.elevate_device_trust(pc2_id, true).unwrap();
        pc2.elevate_device_trust(app_id, true).unwrap();

        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&pc2, || {
            pc2.store
                .get_device(pc1_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        assert!(poll_event(&mut rx_pc1, &|ev| matches!(
            ev,
            BlinkEvent::SelfClusterAutoLinked { device_id, via_device_id, .. }
                if *device_id == pc2_id && *via_device_id == app_id
        )));
        assert!(poll_event(&mut rx_pc2, &|ev| matches!(
            ev,
            BlinkEvent::SelfClusterAutoLinked { device_id, via_device_id, .. }
                if *device_id == pc1_id && *via_device_id == app_id
        )));

        // Verified friend is never auto-linked onto PC2 or promoted on PC1.
        std::thread::sleep(Duration::from_millis(180));
        assert!(pc2.store.get_device(friend_id).unwrap().is_none());
        assert_eq!(
            pc1.store.get_device(friend_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );

        // Forged vouchers from Verified or Unverified peers, or with tampered signatures, are ignored.
        let forged_entry = blink_core::SelfClusterRosterEntry {
            device_id: decoy_info.device_id,
            nickname: "Decoy".into(),
            ed25519_pub: decoy_info.ed25519_pub,
            x25519_pub: decoy_info.x25519_pub,
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            updated_hlc: HlcTimestamp::new(current_wall_ms() + 10_000, 0),
            revoked: false,
            actor_device_id: friend_id,
        };
        let pc1_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), pc1.local_addr().port());
        for (sender, sender_id) in [(&friend, friend_id), (&stranger, stranger_id)] {
            let entries = vec![forged_entry.clone()];
            let sig = sender
                .identity
                .sign(&self_cluster::self_cluster_roster_bytes(sender_id, pc1_id, false, &entries))
                .to_vec();
            let frame = ControlFrame::SelfClusterRoster {
                from_device: sender_id,
                to_device: pc1_id,
                want_reply: false,
                entries,
                signature: sig,
            };
            sender.runtime.block_on(async {
                let _ = sender.net.send_control(pc1_addr, &frame).await;
            });
        }
        // Mismatched pinned x25519_pub from a real SelfCluster voucher is rejected.
        let mut swapped = blink_core::SelfClusterRosterEntry {
            device_id: stranger_id,
            nickname: "Stranger".into(),
            ed25519_pub: stranger.identity.ed25519_public(),
            x25519_pub: [0x99; 32],
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            updated_hlc: HlcTimestamp::new(current_wall_ms() + 20_000, 0),
            revoked: false,
            actor_device_id: app_id,
        };
        let swapped_sig = app
            .identity
            .sign(&self_cluster::self_cluster_roster_bytes(app_id, pc1_id, false, &[swapped.clone()]))
            .to_vec();
        app.runtime.block_on(async {
            let _ = app
                .net
                .send_control(
                    pc1_addr,
                    &ControlFrame::SelfClusterRoster {
                        from_device: app_id,
                        to_device: pc1_id,
                        want_reply: false,
                        entries: vec![swapped.clone()],
                        signature: swapped_sig,
                    },
                )
                .await;
            // Also send valid key but tampered signature.
            swapped.x25519_pub = stranger.identity.x25519_public();
            let _ = app
                .net
                .send_control(
                    pc1_addr,
                    &ControlFrame::SelfClusterRoster {
                        from_device: app_id,
                        to_device: pc1_id,
                        want_reply: false,
                        entries: vec![swapped],
                        signature: vec![0u8; 64],
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(180));
        assert!(pc1.store.get_device(decoy_info.device_id).unwrap().is_none());
        assert_eq!(
            pc1.store.get_device(stranger_id).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );

        // Shut down App and verify PC1 <-> PC2 communicate directly and sync TOTP.
        app.shutdown();
        let uri = "otpauth://totp/GitHub:alice@acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub";
        pc1.add_totp_from_uri(uri, None, None, String::new()).unwrap();
        wait_for(&pc2, || pc2.list_totp_codes(59).len() == 1);

        pc1.shutdown();
        pc2.shutdown();
        friend.shutdown();
        stranger.shutdown();
        decoy.shutdown();
    }

    #[test]
    fn self_cluster_revocation_broadcasts_prevents_resurrection_and_allows_repair() {
        let (pc1, _) = start_test_node("PC1");
        let (app, _) = start_test_node("App");
        let (pc2, _) = start_test_node("PC2");
        let (pc3, _) = start_test_node("PC3");

        connect_pair(&pc1, &app);
        connect_pair(&app, &pc2);
        connect_pair(&pc1, &pc3);

        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();
        let pc2_id = pc2.self_device_id();

        for (a, b) in [(&pc1, &app), (&app, &pc2), (&pc1, &pc3)] {
            a.elevate_device_trust(b.self_device_id(), true).unwrap();
            b.elevate_device_trust(a.self_device_id(), true).unwrap();
        }
        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&pc3, || {
            pc3.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        let stale_pc2_entry = pc1.store.get_self_cluster_roster_entry(pc2_id).unwrap().unwrap();

        let mut rx_pc1 = pc1.events_tx.subscribe();
        app.remove_device(pc2_id).unwrap();

        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .map(|d| d.trust_level)
                != Some(TrustLevel::SelfCluster)
        });
        wait_for(&pc3, || {
            pc3.store
                .get_device(pc2_id)
                .unwrap()
                .map(|d| d.trust_level)
                != Some(TrustLevel::SelfCluster)
        });
        assert!(poll_event(&mut rx_pc1, &|ev| matches!(
            ev,
            BlinkEvent::SelfClusterMemberRevoked { device_id, via_device_id, device_name, .. }
                if *device_id == pc2_id && *via_device_id == app_id && device_name == "PC2"
        )));

        // Replaying the older active entry (or equal-HLC active entry) must not resurrect PC2.
        let tombstone = pc1.store.get_self_cluster_roster_entry(pc2_id).unwrap().unwrap();
        assert!(tombstone.revoked);
        let mut equal_hlc_active = stale_pc2_entry.clone();
        equal_hlc_active.updated_hlc = tombstone.updated_hlc;
        equal_hlc_active.revoked = false;
        assert!(!pc1.store.upsert_self_cluster_roster_entry(&equal_hlc_active).unwrap());

        let pc1_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), pc1.local_addr().port());
        let replay_entries = vec![stale_pc2_entry, equal_hlc_active];
        let replay_sig = app
            .identity
            .sign(&self_cluster::self_cluster_roster_bytes(app_id, pc1_id, false, &replay_entries))
            .to_vec();
        app.runtime.block_on(async {
            let _ = app
                .net
                .send_control(
                    pc1_addr,
                    &ControlFrame::SelfClusterRoster {
                        from_device: app_id,
                        to_device: pc1_id,
                        want_reply: false,
                        entries: replay_entries,
                        signature: replay_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(180));
        assert!(
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .map(|d| d.trust_level)
                != Some(TrustLevel::SelfCluster)
        );

        // Manual re-pairing between App and PC2 advances HLC strictly past the tombstone.
        connect_pair(&app, &pc2);
        app.elevate_device_trust(pc2_id, true).unwrap();
        pc2.elevate_device_trust(app_id, true).unwrap();
        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });

        pc1.shutdown();
        app.shutdown();
        pc2.shutdown();
        pc3.shutdown();
    }

    #[test]
    fn self_cluster_backfills_pre_upgrade_members_without_overriding_revocation() {
        let (pc1, _) = start_test_node("PC1");
        let (app, _) = start_test_node("App");
        let (revoked_dev, _) = start_test_node("OldLaptop");
        let (fresh_dev, _) = start_test_node("Tablet");

        connect_pair(&pc1, &app);
        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();
        let revoked_id = revoked_dev.self_device_id();
        let fresh_id = fresh_dev.self_device_id();

        // Simulate pre-upgrade SelfCluster rows on App (no self_cluster_roster rows yet).
        for (id, dev) in [(revoked_id, &revoked_dev), (fresh_id, &fresh_dev)] {
            let mut info = dev.store.get_device(id).unwrap().unwrap();
            info.is_self = false;
            info.trust_level = TrustLevel::SelfCluster;
            info.online = false;
            app.store.upsert_device(&info).unwrap();
        }
        assert!(app.store.get_self_cluster_roster_entry(revoked_id).unwrap().is_none());

        // PC1 already revoked OldLaptop at a real wall-clock HLC.
        let tombstone = blink_core::SelfClusterRosterEntry {
            device_id: revoked_id,
            nickname: String::new(),
            ed25519_pub: [0u8; 32],
            x25519_pub: [0u8; 32],
            os: PlatformOs::Unknown,
            last_ip: None,
            port: 0,
            updated_hlc: pc1.clock.now(),
            revoked: true,
            actor_device_id: pc1_id,
        };
        pc1.store.upsert_self_cluster_roster_entry(&tombstone).unwrap();

        pc1.elevate_device_trust(app_id, true).unwrap();
        app.elevate_device_trust(pc1_id, true).unwrap();

        // Tablet (no tombstone) is auto-linked to PC1; OldLaptop stays revoked and propagates to App.
        wait_for(&pc1, || {
            pc1.store
                .get_device(fresh_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&app, || {
            app.store
                .get_self_cluster_roster_entry(revoked_id)
                .unwrap()
                .is_some_and(|e| e.revoked)
                && app.store.get_device(revoked_id).unwrap().is_none()
        });
        assert!(pc1.store.get_device(revoked_id).unwrap().is_none());

        pc1.shutdown();
        app.shutdown();
        revoked_dev.shutdown();
        fresh_dev.shutdown();
    }

