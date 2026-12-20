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
    fn verified_peer_upgrades_to_self_cluster_without_pin_and_rejects_unverified_or_decline() {
        let (mac, _) = start_test_node("Mac");
        let (phone, _) = start_test_node("Phone");
        let (friend, _) = start_test_node("Friend");
        let (stranger, _) = start_test_node("Stranger");

        connect_pair(&mac, &phone);
        connect_pair(&mac, &friend);
        connect_pair(&mac, &stranger);

        let mac_id = mac.self_device_id();
        let phone_id = phone.self_device_id();
        let friend_id = friend.self_device_id();
        let stranger_id = stranger.self_device_id();

        mac.elevate_device_trust(phone_id, false).unwrap();
        phone.elevate_device_trust(mac_id, false).unwrap();
        mac.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(mac_id, false).unwrap();

        let uri = "otpauth://totp/GitHub:alice@acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub";
        phone
            .add_totp_from_uri(uri, None, None, String::new())
            .unwrap();
        std::thread::sleep(Duration::from_millis(120));
        assert!(mac.list_totp_codes(59).is_empty());

        // Self and Unverified peers are rejected locally.
        assert!(mac.request_self_upgrade(mac_id).is_err());
        assert!(mac.request_self_upgrade(stranger_id).is_err());

        // Forged inbound request from an Unverified peer is ignored.
        let mac_addr = stranger.net.peer_addr(mac_id).unwrap();
        let forged_nonce = [0x11; 16];
        let forged_sig = stranger
            .identity
            .sign(&self_upgrade_req_bytes(stranger_id, mac_id, &forged_nonce))
            .to_vec();
        stranger.runtime.block_on(async {
            let _ = stranger
                .net
                .send_control(
                    mac_addr,
                    &ControlFrame::SelfUpgradeRequest {
                        from_device: stranger_id,
                        to_device: mac_id,
                        nonce: forged_nonce,
                        signature: forged_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(120));
        assert!(mac.respond_self_upgrade(stranger_id, true).is_err());

        let mut rx_mac = mac.events_tx.subscribe();
        let mut rx_phone = phone.events_tx.subscribe();
        let mut rx_friend = friend.events_tx.subscribe();

        let recv_event = |rx: &mut broadcast::Receiver<BlinkEvent>,
                          pred: &dyn Fn(&BlinkEvent) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                match rx.try_recv() {
                    Ok(ev) if pred(&ev) => return true,
                    Ok(_) => continue,
                    Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            false
        };

        // Decline path + bad-nonce rejection.
        mac.request_self_upgrade(friend_id).unwrap();
        assert!(recv_event(&mut rx_friend, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeRequested { device_id } if *device_id == mac_id
        )));

        let bad_nonce = [0xAB; 16];
        let bad_sig = friend
            .identity
            .sign(&self_upgrade_resp_bytes(friend_id, mac_id, &bad_nonce, true))
            .to_vec();
        friend.runtime.block_on(async {
            let _ = friend
                .net
                .send_control(
                    mac_addr,
                    &ControlFrame::SelfUpgradeResponse {
                        from_device: friend_id,
                        to_device: mac_id,
                        nonce: bad_nonce,
                        accepted: true,
                        signature: bad_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(
            mac.store.get_device(friend_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );

        friend.respond_self_upgrade(mac_id, false).unwrap();
        assert!(recv_event(&mut rx_mac, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeDeclined { device_id } if *device_id == friend_id
        )));
        assert_eq!(
            mac.store.get_device(friend_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );
        assert_eq!(
            friend.store.get_device(mac_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );
        assert!(friend.respond_self_upgrade(mac_id, true).is_err());

        // Initiator cancel dismisses the responder's incoming prompt.
        mac.request_self_upgrade(friend_id).unwrap();
        assert!(recv_event(&mut rx_friend, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeRequested { device_id } if *device_id == mac_id
        )));
        mac.cancel_self_upgrade(friend_id);
        assert!(recv_event(&mut rx_friend, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeDeclined { device_id } if *device_id == mac_id
        )));
        assert!(friend.respond_self_upgrade(mac_id, true).is_err());

        // Accept path upgrades both sides to SelfCluster and triggers TOTP sync.
        mac.request_self_upgrade(phone_id).unwrap();
        assert!(recv_event(&mut rx_phone, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeRequested { device_id } if *device_id == mac_id
        )));
        phone.respond_self_upgrade(mac_id, true).unwrap();
        wait_for(&mac, || {
            mac.store.get_device(phone_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });
        wait_for(&phone, || {
            phone.store.get_device(mac_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });
        wait_for(&mac, || mac.list_totp_codes(59).len() == 1);
        assert!(mac.request_self_upgrade(phone_id).is_err());
        assert!(friend.list_totp_codes(59).is_empty());

        // Simultaneous request from both sides upgrades cleanly without deadlock.
        mac.request_self_upgrade(friend_id).unwrap();
        friend.request_self_upgrade(mac_id).unwrap();
        wait_for(&mac, || {
            mac.store.get_device(friend_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });
        wait_for(&friend, || {
            friend.store.get_device(mac_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });

        mac.shutdown();
        phone.shutdown();
        friend.shutdown();
        stranger.shutdown();
    }
