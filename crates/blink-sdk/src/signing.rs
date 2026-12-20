use blink_core::{ConversationId, DeviceId, DeviceInfo, HlcTimestamp, MessageId};
use blink_crypto::{FileChunkCipher, Spake2PairingSession};
use std::time::Instant;


pub(crate) struct PendingPairing {
    pub(crate) started: std::time::Instant,
    pub(crate) phase: PairingPhase,
}

pub(crate) struct ActiveQrPairing {
    pub(crate) pin: String,
    pub(crate) allow_self: bool,
    pub(crate) started: std::time::Instant,
}

pub(crate) enum PairingPhase {
    Initiator {
        pin: String,
        session: Spake2PairingSession,
        allow_self: bool,
    },
    Incoming(Vec<u8>),
    AwaitingProof {
        key: [u8; 32],
        request_self: bool,
    },
}

// SPAKE2 already binds the device IDs and the exchange transcript. Use
// distinct role proofs, never the shared secret itself, on the wire.
pub(crate) fn pairing_proof(key: &[u8; 32], initiator: bool, self_cluster: bool) -> blake3::Hash {
    let mut mac = blake3::Hasher::new_keyed(key);
    mac.update(b"blinkim.pairing.proof.v2");
    mac.update(&[initiator as u8, self_cluster as u8]);
    mac.finalize()
}

const SELF_UPGRADE_REQ_DOMAIN: &[u8] = b"blinkim.self_upgrade.req.v1";
const SELF_UPGRADE_RESP_DOMAIN: &[u8] = b"blinkim.self_upgrade.resp.v1";

pub(crate) struct PendingSelfUpgrade {
    pub(crate) started: Instant,
    pub(crate) nonce: [u8; 16],
    pub(crate) outgoing: bool,
}

pub(crate) fn generate_self_upgrade_nonce() -> [u8; 16] {
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&FileChunkCipher::generate_file_key()[..16]);
    nonce
}

pub(crate) fn self_upgrade_req_bytes(from: DeviceId, to: DeviceId, nonce: &[u8; 16]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(SELF_UPGRADE_REQ_DOMAIN.len() + 32 + 32 + 16);
    buf.extend_from_slice(SELF_UPGRADE_REQ_DOMAIN);
    buf.extend_from_slice(from.as_bytes());
    buf.extend_from_slice(to.as_bytes());
    buf.extend_from_slice(nonce);
    buf
}

pub(crate) fn self_upgrade_resp_bytes(
    from: DeviceId,
    to: DeviceId,
    nonce: &[u8; 16],
    accepted: bool,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(SELF_UPGRADE_RESP_DOMAIN.len() + 32 + 32 + 16 + 1);
    buf.extend_from_slice(SELF_UPGRADE_RESP_DOMAIN);
    buf.extend_from_slice(from.as_bytes());
    buf.extend_from_slice(to.as_bytes());
    buf.extend_from_slice(nonce);
    buf.push(accepted as u8);
    buf
}

pub(crate) fn ack_payload(
    recipient: DeviceId,
    conv: ConversationId,
    msg: MessageId,
    hlc: HlcTimestamp,
) -> Vec<u8> {
    let mut bytes = b"blinkim.delivery.v1".to_vec();
    bytes.extend_from_slice(recipient.as_bytes());
    bytes.extend_from_slice(conv.as_bytes());
    bytes.extend_from_slice(msg.as_bytes());
    bytes.extend_from_slice(&hlc.as_u64().to_le_bytes());
    bytes
}

pub(crate) const PEER_TIMEOUT_MS: u64 = 24_000;

pub(crate) fn device_ui_changed(prev: Option<&DeviceInfo>, next: &DeviceInfo) -> bool {
    let Some(old) = prev else {
        return true;
    };
    old.nickname != next.nickname
        || old.trust_level != next.trust_level
        || old.os != next.os
        || old.last_ip != next.last_ip
        || old.port != next.port
        || old.online != next.online
        || old.ed25519_pub != next.ed25519_pub
        || old.x25519_pub != next.x25519_pub
}

pub(crate) fn heartbeat_signing_bytes(
    device_id: &DeviceId,
    ed25519_pub: &[u8; 32],
    x25519_pub: &[u8; 32],
    listen_port: u16,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(110);
    out.extend_from_slice(b"blinkim.hb.v1");
    out.extend_from_slice(device_id.as_bytes());
    out.extend_from_slice(ed25519_pub);
    out.extend_from_slice(x25519_pub);
    out.extend_from_slice(&listen_port.to_be_bytes());
    out
}

pub(crate) fn recall_signing_bytes(
    conv_id: &ConversationId,
    msg_id: &MessageId,
    sender_id: &DeviceId,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(b"blinkim.recall.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(msg_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out
}

pub(crate) fn reaction_signing_bytes(
    conv_id: &ConversationId,
    msg_id: &MessageId,
    emoji: &str,
    sender_id: &DeviceId,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(96 + emoji.len());
    out.extend_from_slice(b"blinkim.react.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(msg_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(emoji.as_bytes());
    out
}

pub(crate) fn group_key_signing_bytes(
    sender_id: &DeviceId,
    conv_id: &ConversationId,
    epoch: u64,
    nonce: &[u8; 24],
    wrapped_key: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(112 + wrapped_key.len());
    out.extend_from_slice(b"blinkim.gkey.v1");
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(&epoch.to_be_bytes());
    out.extend_from_slice(nonce);
    out.extend_from_slice(wrapped_key);
    out
}

pub(crate) fn group_key_sync_req_signing_bytes(
    conv_id: &ConversationId,
    sender_id: &DeviceId,
    have_epoch: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(90);
    out.extend_from_slice(b"blinkim.gkeysync.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(&have_epoch.to_be_bytes());
    out
}

pub(crate) fn group_member_left_signing_bytes(conv_id: &ConversationId, sender_id: &DeviceId) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(b"blinkim.gleft.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out
}

pub(crate) fn group_member_removed_signing_bytes(
    conv_id: &ConversationId,
    sender_id: &DeviceId,
    target_id: &DeviceId,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(114);
    out.extend_from_slice(b"blinkim.gremove.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(target_id.as_bytes());
    out
}

