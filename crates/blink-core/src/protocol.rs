use crate::backup::AppRestoreReport;
use crate::chat::{ClipboardItemRecord, ConversationSummary, DeliveryState, MessageView};
use crate::device::{DeviceInfo, PlatformOs, SelfClusterRosterEntry, TrustLevel};
use crate::ids::{ConversationId, DeviceId, HlcTimestamp, MessageId};
use crate::quick_drop::{QuickDropFileMeta, QuickDropSessionView};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ControlFrame {
    Heartbeat {
        device_id: DeviceId,
        nickname: String,
        ed25519_pub: [u8; 32],
        x25519_pub: [u8; 32],
        os: PlatformOs,
        listen_port: u16,
        #[serde(default)]
        signature: Vec<u8>,
    },
    Typing {
        conv_id: ConversationId,
        sender_id: DeviceId,
        is_typing: bool,
    },
    DeliveryAck {
        conv_id: ConversationId,
        msg_id: MessageId,
        new_hlc: HlcTimestamp,
    },
    ReadReceipt {
        conv_id: ConversationId,
        reader_id: DeviceId,
        up_to_hlc: HlcTimestamp,
    },
    /// Gossip State Vector Sync: request events strictly newer than `latest_hlc`.
    SyncHello {
        from_device: DeviceId,
        conv_id: ConversationId,
        latest_hlc: HlcTimestamp,
    },
    /// Batch encrypted catch-up frames returned in response to `SyncHello`.
    MissingEvents {
        conv_id: ConversationId,
        frames: Vec<EncryptedMessageEnvelope>,
    },
    /// Encrypted Group Epoch key distribution over 1v1 E2EE channel.
    GroupKeyDist {
        sender_id: DeviceId,
        conv_id: ConversationId,
        title: String,
        epoch: u64,
        members: Vec<DeviceId>,
        nonce: [u8; 24],
        wrapped_key: Vec<u8>,
        #[serde(default)]
        signature: Vec<u8>,
    },
    /// Remote message recall tombstone sync.
    MessageRecall {
        conv_id: ConversationId,
        msg_id: MessageId,
        sender_id: DeviceId,
        #[serde(default)]
        signature: Vec<u8>,
    },
    /// Remote emoji reaction sync.
    ReactionAdd {
        conv_id: ConversationId,
        msg_id: MessageId,
        emoji: String,
        sender_id: DeviceId,
        #[serde(default)]
        signature: Vec<u8>,
    },
    PairingInit {
        from_device: DeviceId,
        spake_msg: Vec<u8>,
    },
    PairingResponse {
        from_device: DeviceId,
        spake_msg: Vec<u8>,
        confirm_mac: [u8; 32],
        #[serde(default)]
        mark_as_self: bool,
    },
    // Appended to preserve bincode discriminants. V1 pairing is retired.
    PairingStart {
        from_device: DeviceId,
        spake_msg: Vec<u8>,
    },
    PairingProof {
        from_device: DeviceId,
        spake_msg: Vec<u8>,
        proof: [u8; 32],
        request_self: bool,
    },
    PairingFinish {
        from_device: DeviceId,
        proof: Option<[u8; 32]>,
        agreed_self: bool,
    },
    SignedDeliveryAck {
        recipient: DeviceId,
        conv_id: ConversationId,
        msg_id: MessageId,
        new_hlc: HlcTimestamp,
        signature: Vec<u8>,
    },
    GroupMemberLeft {
        conv_id: ConversationId,
        sender_id: DeviceId,
        #[serde(default)]
        signature: Vec<u8>,
    },
    GroupMemberRemoved {
        conv_id: ConversationId,
        sender_id: DeviceId,
        target_id: DeviceId,
        #[serde(default)]
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: request latest group epoch key from a member.
    GroupKeySyncRequest {
        conv_id: ConversationId,
        sender_id: DeviceId,
        have_epoch: u64,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: encrypted TOTP version summary request (`SelfCluster` only).
    TotpVaultSyncReq {
        sender_id: DeviceId,
        recipient_id: DeviceId,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: encrypted TOTP entry batch (`SelfCluster` only).
    TotpVaultSync {
        sender_id: DeviceId,
        recipient_id: DeviceId,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: signed request to upgrade a `Verified` peer to `SelfCluster`.
    SelfUpgradeRequest {
        from_device: DeviceId,
        to_device: DeviceId,
        nonce: [u8; 16],
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: signed accept/decline (or initiator cancel) for `SelfUpgradeRequest`.
    SelfUpgradeResponse {
        from_device: DeviceId,
        to_device: DeviceId,
        nonce: [u8; 16],
        accepted: bool,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: signed `SelfCluster` membership & revocation sync.
    SelfClusterRoster {
        from_device: DeviceId,
        to_device: DeviceId,
        want_reply: bool,
        entries: Vec<SelfClusterRosterEntry>,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: direct Quick Drop transfer offer.
    QuickDropOffer {
        session_id: [u8; 16],
        sender_id: DeviceId,
        sender_name: String,
        files: Vec<QuickDropFileMeta>,
        total_bytes: u64,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: accept/decline response for Quick Drop.
    QuickDropResponse {
        session_id: [u8; 16],
        responder_id: DeviceId,
        accepted: bool,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: cancel an in-flight Quick Drop session.
    QuickDropCancel {
        session_id: [u8; 16],
        sender_id: DeviceId,
        signature: Vec<u8>,
    },
    /// Appended at end to preserve bincode discriminants: notify sender that receiver completed Quick Drop.
    QuickDropComplete {
        session_id: [u8; 16],
        receiver_id: DeviceId,
        signature: Vec<u8>,
    },
}

/// Signed & encrypted message envelope transmitted over Message/Clipboard stream.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EncryptedMessageEnvelope {
    pub msg_id: MessageId,
    pub conv_id: ConversationId,
    pub sender_id: DeviceId,
    pub hlc_ts: HlcTimestamp,
    pub epoch: u64,
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
    pub signature: Vec<u8>,
}

/// Blob transfer request/chunk frames over Blob stream (with resume support).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum BlobFrame {
    RequestChunk {
        requester_id: DeviceId,
        blake3_hash: [u8; 32],
        chunk_index: u32,
        file_key: [u8; 32],
    },
    ChunkData {
        blake3_hash: [u8; 32],
        chunk_index: u32,
        total_chunks: u32,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
    },
    Complete {
        blake3_hash: [u8; 32],
    },
    /// Batched chunk pull request (capped at `MAX_REQUEST_CHUNKS_PER_FRAME` indices).
    RequestChunks {
        requester_id: DeviceId,
        blake3_hash: [u8; 32],
        chunk_indices: Vec<u32>,
        file_key: [u8; 32],
    },
    /// Notify the peer that an in-flight download for `blake3_hash` was cancelled.
    Cancel {
        blake3_hash: [u8; 32],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLifecycleState {
    Foreground,
    Background,
    Suspended,
}

/// Incremental UI/SDK events pushed to subscribers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum BlinkEvent {
    DeviceDiscovered(DeviceInfo),
    DeviceOffline(DeviceId),
    DeviceRemoved(DeviceId),
    PairingRequested {
        device_id: DeviceId,
    },
    PairingFailed {
        device_id: DeviceId,
    },
    DeviceVerified {
        device_id: DeviceId,
        trust_level: TrustLevel,
    },
    ConversationUpdated(ConversationSummary),
    ConversationDeleted(ConversationId),
    MessageReceived(MessageView),
    MessageStateChanged {
        conv_id: ConversationId,
        msg_id: MessageId,
        state: DeliveryState,
    },
    MessageRecalled {
        conv_id: ConversationId,
        msg_id: MessageId,
    },
    ReactionUpdated {
        conv_id: ConversationId,
        msg_id: MessageId,
        emoji: String,
        sender_id: DeviceId,
    },
    ClipboardSynced(ClipboardItemRecord),
    TransferProgress {
        blake3_hash: [u8; 32],
        received_chunks: u32,
        total_chunks: u32,
    },
    TypingIndicator {
        conv_id: ConversationId,
        sender_id: DeviceId,
        is_typing: bool,
    },
    TotpVaultUpdated,
    SelfUpgradeRequested {
        device_id: DeviceId,
    },
    SelfUpgradeDeclined {
        device_id: DeviceId,
    },
    SelfClusterAutoLinked {
        device_id: DeviceId,
        device_name: String,
        via_device_id: DeviceId,
        via_device_name: String,
    },
    SelfClusterMemberRevoked {
        device_id: DeviceId,
        device_name: String,
        via_device_id: DeviceId,
        via_device_name: String,
    },
    QuickDropOffered(QuickDropSessionView),
    QuickDropUpdated(QuickDropSessionView),
    AppBackupRestored {
        report: AppRestoreReport,
    },
    UpdateStatusChanged {
        status: crate::updater::UpdateStatus,
    },
}

