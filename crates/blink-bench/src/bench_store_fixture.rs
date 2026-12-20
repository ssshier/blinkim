//! Fixture generator for 10k-message encrypted store benchmarks.

use blink_core::{
    current_wall_ms, BlobRecord, ConversationId, ConversationSummary, ConversationType,
    DeliveryState, DeviceId, HlcClock, MemberRole, MessageBody, MessageId, MessageView, MsgType,
    TrustLevel,
};
use blink_crypto::DeviceIdentity;
use blink_store::BlinkStore;
use std::collections::BTreeMap;
use std::path::Path;

use crate::harness::device_info_from_identity;

pub fn populate_10k_store(db_path: &Path, key: [u8; 32]) -> (ConversationId, DeviceId, Vec<[u8; 32]>) {
    let store = BlinkStore::open_with_key(db_path, key).unwrap();
    let self_id = DeviceIdentity::generate();
    let peer_a = DeviceIdentity::generate();
    let peer_b = DeviceIdentity::generate();
    let peer_c = DeviceIdentity::generate();
    for (idx, id) in [&self_id, &peer_a, &peer_b, &peer_c].iter().enumerate() {
        let mut info = device_info_from_identity(id, &format!("Dev-{idx}"), TrustLevel::Verified);
        info.is_self = idx == 0;
        store.upsert_device(&info).unwrap();
    }
    let clock = HlcClock::new();
    let mut primary_conv = ConversationId([0u8; 32]);
    let mut conv_ids = Vec::with_capacity(100);
    for c in 0..100usize {
        let peer = DeviceIdentity::generate();
        let info = device_info_from_identity(&peer, &format!("Peer-{c:03}"), TrustLevel::Verified);
        store.upsert_device(&info).unwrap();
        let cid = ConversationId::direct_chat(self_id.device_id(), peer.device_id());
        if c == 0 {
            primary_conv = cid;
        }
        store
            .upsert_conversation(&ConversationSummary {
                conv_id: cid,
                conv_type: ConversationType::Chat,
                title: format!("Peer-{c:03}"),
                current_epoch: 1,
                pinned: c < 3,
                muted: false,
                unread_count: (c % 5) as u32,
                last_msg_hlc: clock.now(),
                last_preview: None,
                updated_at: current_wall_ms(),
            })
            .unwrap();
        store
            .add_conversation_member(cid, self_id.device_id(), MemberRole::Owner, 1)
            .unwrap();
        store
            .add_conversation_member(cid, peer.device_id(), MemberRole::Member, 1)
            .unwrap();
        conv_ids.push(cid);
    }

    let mut recent_msg_ids = Vec::new();
    for i in 0..10_000usize {
        let cid = if i < 2_000 {
            primary_conv
        } else {
            conv_ids[i % conv_ids.len()]
        };
        let text = if i % 97 == 0 {
            format!("Release v2.0-rc1 C++20/SQLite-FTS5 build_id=bench-{i:05} alpha-needle")
        } else {
            format!("Encrypted LAN message #{i:05} payload verifying steady throughput and search")
        };
        let msg_id = MessageId::new();
        let msg = MessageView {
            msg_id,
            conv_id: cid,
            sender_id: if i % 2 == 0 {
                self_id.device_id()
            } else {
                peer_a.device_id()
            },
            hlc_ts: clock.now(),
            epoch: 1,
            msg_type: MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text,
                mentions: Vec::new(),
            },
            state: DeliveryState::Delivered,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };
        store.insert_message(&msg, false).unwrap();
        if cid == primary_conv && i >= 1_900 {
            recent_msg_ids.push(msg_id);
        }
    }

    for mid in recent_msg_ids {
        let _ = store.add_reaction(mid, peer_a.device_id(), "👍");
        let _ = store.add_reaction(mid, peer_b.device_id(), "🔥");
        let _ = store.add_reaction(mid, peer_c.device_id(), "🎉");
    }

    let mut blob_hashes = Vec::with_capacity(200);
    for i in 0..200usize {
        let mut h = [0u8; 32];
        h[..8].copy_from_slice(&(i as u64).to_le_bytes());
        h[8] = 0x5A;
        store
            .upsert_blob(&BlobRecord {
                blake3_hash: h,
                file_name: format!("file-{i:03}.bin"),
                size_bytes: (i as u64 + 1) * 4096,
                mime_type: "application/octet-stream".into(),
                local_path: Some(format!("/tmp/nonexistent-{i:03}.bin")),
                received_chunks: 1,
                total_chunks: 1,
            })
            .unwrap();
        blob_hashes.push(h);
    }

    store.wait_fts_ready();
    (primary_conv, self_id.device_id(), blob_hashes)
}
