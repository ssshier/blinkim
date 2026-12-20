//! `blink-core`: Pure-Rust domain models, 64-bit Hybrid Logical Clock (HLC),
//! message state machine, wire protocol types, and incremental event bus models.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use uuid::Uuid;

pub const PROTOCOL_VERSION: u16 = 2;
/// Default encrypted file transfer chunk size (1 MiB).
pub const DEFAULT_CHUNK_SIZE: usize = 1024 * 1024;
/// Maximum number of chunk indices accepted in a single `BlobFrame::RequestChunks`.
pub const MAX_REQUEST_CHUNKS_PER_FRAME: usize = 64;
/// Maximum number of historical group epoch keys retained per group (bounds memory & limits forward-secrecy window).
pub const MAX_RETAINED_GROUP_EPOCHS: usize = 16;
/// Maximum number of `SelfCluster` roster entries (active + tombstones) exchanged in one sync frame.
pub const MAX_SELF_CLUSTER_ROSTER_ENTRIES: usize = 128;
pub const MDNS_SERVICE_TYPE: &str = "_blinkim._udp.local.";
pub const DEFAULT_AUTO_DOWNLOAD_LIMIT: u64 = 5 * 1024 * 1024; // 5 MiB
pub const CLIPBOARD_INLINE_LIMIT: u64 = 10 * 1024 * 1024; // 10 MiB
/// Max inline UTF-8 byte length preserved in `MessageBody::Clipboard::preview_text`.
/// Payloads larger than this (up to `CLIPBOARD_INLINE_LIMIT`) also store the full
/// bytes as a managed `text/plain` blob so nothing is silently lost.
pub const CLIPBOARD_PREVIEW_MAX_BYTES: usize = 64 * 1024; // 64 KiB

#[derive(Debug, Error)]
pub enum BlinkError {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("pairing error: {0}")]
    Pairing(String),
    #[error("clipboard error: {0}")]
    Clipboard(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("internal error: {0}")]
    Internal(String),
}

pub type BlinkResult<T> = Result<T, BlinkError>;

/// 32-byte global unique device identifier: `BLAKE3(ed25519_public_key)`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub [u8; 32]);

impl DeviceId {
    pub fn from_ed25519_pub(pub_key: &[u8; 32]) -> Self {
        Self(*blake3::hash(pub_key).as_bytes())
    }

    pub fn from_slice(bytes: &[u8]) -> BlinkResult<Self> {
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| BlinkError::InvalidArgument("DeviceId must be 32 bytes".into()))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn from_hex(s: &str) -> BlinkResult<Self> {
        let bytes = hex::decode(s.trim())
            .map_err(|_| BlinkError::InvalidArgument("invalid DeviceId hex".into()))?;
        Self::from_slice(&bytes)
    }

    /// 8-character human-readable short fingerprint, e.g. `A7F3-92C1`.
    pub fn short_fingerprint(&self) -> String {
        let h = hex::encode_upper(&self.0[..4]);
        format!("{}-{}", &h[0..4], &h[4..8])
    }
}

impl fmt::Debug for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceId({})", self.short_fingerprint())
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.short_fingerprint())
    }
}

/// 32-byte conversation identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConversationId(pub [u8; 32]);

impl ConversationId {
    /// Deterministic 1v1 Chat ID: `blake3("chat" || sort(device_a, device_b))`.
    pub fn direct_chat(a: DeviceId, b: DeviceId) -> Self {
        let (first, second) = if a.0 <= b.0 { (a.0, b.0) } else { (b.0, a.0) };
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"chat");
        hasher.update(&first);
        hasher.update(&second);
        Self(*hasher.finalize().as_bytes())
    }

    /// Group conversation ID derived from a fresh UUIDv7.
    pub fn new_group() -> Self {
        let uuid = Uuid::now_v7();
        let mut bytes = [0u8; 32];
        bytes[..16].copy_from_slice(uuid.as_bytes());
        bytes[16..].copy_from_slice(&blake3::hash(uuid.as_bytes()).as_bytes()[..16]);
        Self(bytes)
    }

    /// Shared Self-Cluster conversation ID derived from cluster secret/seed.
    pub fn self_cluster(seed: &[u8]) -> Self {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"self_cluster");
        hasher.update(seed);
        Self(*hasher.finalize().as_bytes())
    }

    pub fn from_slice(bytes: &[u8]) -> BlinkResult<Self> {
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| BlinkError::InvalidArgument("ConversationId must be 32 bytes".into()))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

impl fmt::Debug for ConversationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ConvId({})", &self.to_hex()[..8])
    }
}

/// 16-byte UUIDv7 message identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MessageId(pub [u8; 16]);

impl MessageId {
    pub fn new() -> Self {
        Self(*Uuid::now_v7().as_bytes())
    }

    pub fn from_slice(bytes: &[u8]) -> BlinkResult<Self> {
        let arr: [u8; 16] = bytes
            .try_into()
            .map_err(|_| BlinkError::InvalidArgument("MessageId must be 16 bytes".into()))?;
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

impl Default for MessageId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for MessageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MsgId({})", &self.to_hex()[..8])
    }
}

/// 64-bit Hybrid Logical Clock timestamp:
/// upper 48 bits = physical milliseconds since Unix epoch,
/// lower 16 bits = monotonic logical counter.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct HlcTimestamp(pub u64);

impl HlcTimestamp {
    pub const COUNTER_MASK: u64 = 0xFFFF;
    pub const MAX_WALL_MS: u64 = (1u64 << 48) - 1;

    pub fn new(wall_ms: u64, counter: u16) -> Self {
        let clamped_ms = wall_ms & Self::MAX_WALL_MS;
        Self((clamped_ms << 16) | (counter as u64))
    }

    pub fn wall_ms(self) -> u64 {
        self.0 >> 16
    }

    pub fn counter(self) -> u16 {
        (self.0 & Self::COUNTER_MASK) as u16
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }
}

/// Thread-safe Hybrid Logical Clock generator.
#[derive(Debug)]
pub struct HlcClock {
    last: Mutex<HlcTimestamp>,
}

impl HlcClock {
    pub fn new() -> Self {
        Self {
            last: Mutex::new(HlcTimestamp::new(current_wall_ms(), 0)),
        }
    }

    pub fn with_initial(initial: HlcTimestamp) -> Self {
        Self {
            last: Mutex::new(initial),
        }
    }

    pub fn now(&self) -> HlcTimestamp {
        self.now_with_wall(current_wall_ms())
    }

    pub fn now_with_wall(&self, physical_ms: u64) -> HlcTimestamp {
        let mut last = self.last.lock();
        let last_ms = last.wall_ms();
        let next = if physical_ms > last_ms {
            HlcTimestamp::new(physical_ms, 0)
        } else if last.counter() < u16::MAX {
            HlcTimestamp::new(last_ms, last.counter() + 1)
        } else {
            HlcTimestamp::new(last_ms + 1, 0)
        };
        *last = next;
        next
    }

    pub fn receive(&self, remote: HlcTimestamp) -> HlcTimestamp {
        self.receive_with_wall(remote, current_wall_ms())
    }

    /// Maximum forward skew accepted from a remote HLC timestamp (1 hour).
    pub const MAX_DRIFT_MS: u64 = 3_600_000;
    /// Highest 48-bit wall_ms whose encoded 64-bit HLC remains non-negative as SQLite `i64`.
    const MAX_SIGNED_WALL_MS: u64 = (i64::MAX as u64) >> 16;

    pub fn receive_with_wall(&self, remote: HlcTimestamp, physical_ms: u64) -> HlcTimestamp {
        let mut last = self.last.lock();
        let safe_physical = physical_ms.min(Self::MAX_SIGNED_WALL_MS);
        let last_ms = last.wall_ms();
        let remote_ms = remote.wall_ms();
        let max_allowed_remote = safe_physical
            .saturating_add(Self::MAX_DRIFT_MS)
            .min(Self::MAX_SIGNED_WALL_MS);
        let clamped_remote_ms = remote_ms.min(max_allowed_remote);
        let remote_unclamped = clamped_remote_ms == remote_ms;
        let max_ms = safe_physical.max(last_ms).max(clamped_remote_ms);

        let next = if max_ms == last_ms && max_ms == clamped_remote_ms {
            let remote_c = if remote_unclamped { remote.counter() } else { 0 };
            let next_c = last.counter().max(remote_c).saturating_add(1);
            HlcTimestamp::new(max_ms, next_c)
        } else if max_ms == last_ms {
            HlcTimestamp::new(max_ms, last.counter().saturating_add(1))
        } else if max_ms == clamped_remote_ms {
            let next_c = if remote_unclamped {
                remote.counter().saturating_add(1)
            } else {
                0
            };
            HlcTimestamp::new(max_ms, next_c)
        } else {
            HlcTimestamp::new(max_ms, 0)
        };
        *last = next;
        next
    }

    pub fn latest(&self) -> HlcTimestamp {
        *self.last.lock()
    }
}

impl Default for HlcClock {
    fn default() -> Self {
        Self::new()
    }
}

pub fn current_wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TrustLevel {
    Unverified = 0,
    Verified = 1,
    SelfCluster = 2,
}

impl TrustLevel {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Verified,
            2 => Self::SelfCluster,
            _ => Self::Unverified,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlatformOs {
    Windows,
    MacOs,
    Linux,
    Ios,
    Android,
    Unknown,
}

impl PlatformOs {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Unknown
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Windows => "win",
            Self::MacOs => "mac",
            Self::Linux => "linux",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse_str(s: &str) -> Self {
        match s {
            "win" | "windows" => Self::Windows,
            "mac" | "macos" => Self::MacOs,
            "linux" => Self::Linux,
            "ios" => Self::Ios,
            "android" => Self::Android,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: DeviceId,
    pub nickname: String,
    pub ed25519_pub: [u8; 32],
    pub x25519_pub: [u8; 32],
    pub trust_level: TrustLevel,
    pub is_self: bool,
    pub os: PlatformOs,
    pub last_ip: Option<String>,
    pub port: u16,
    pub last_seen_at: u64,
    pub online: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ConversationType {
    Chat = 0,
    Group = 1,
    SelfCluster = 2,
}

impl ConversationType {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Group,
            2 => Self::SelfCluster,
            _ => Self::Chat,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MemberRole {
    Member = 0,
    Owner = 1,
}

impl MemberRole {
    pub fn from_i64(v: i64) -> Self {
        if v == 1 {
            Self::Owner
        } else {
            Self::Member
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConversationSummary {
    pub conv_id: ConversationId,
    pub conv_type: ConversationType,
    pub title: String,
    pub current_epoch: u64,
    pub pinned: bool,
    pub muted: bool,
    pub unread_count: u32,
    pub last_msg_hlc: HlcTimestamp,
    pub last_preview: Option<String>,
    pub updated_at: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum MsgType {
    Text = 0,
    Image = 1,
    File = 2,
    Clipboard = 3,
    System = 4,
}

impl MsgType {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Image,
            2 => Self::File,
            3 => Self::Clipboard,
            4 => Self::System,
            _ => Self::Text,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum DeliveryState {
    Sending = 0,
    Sent = 1,
    Delivered = 2,
    Read = 3,
    Failed = 4,
}

impl DeliveryState {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Sent,
            2 => Self::Delivered,
            3 => Self::Read,
            4 => Self::Failed,
            _ => Self::Sending,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessageBody {
    Text {
        text: String,
        #[serde(default)]
        mentions: Vec<DeviceId>,
    },
    Image {
        file_name: String,
        size_bytes: u64,
        mime_type: String,
        blake3_hash: [u8; 32],
        #[serde(default)]
        thumbnail_b64: Option<String>,
        file_key: [u8; 32],
    },
    File {
        file_name: String,
        size_bytes: u64,
        mime_type: String,
        blake3_hash: [u8; 32],
        total_chunks: u32,
        file_key: [u8; 32],
    },
    Clipboard {
        content_type: ClipboardContentType,
        preview_text: String,
        blake3_hash: [u8; 32],
        #[serde(default)]
        blob_hash: Option<[u8; 32]>,
    },
    System {
        action: String,
        detail: String,
    },
    Recalled,
}

impl MessageBody {
    pub fn msg_type(&self) -> MsgType {
        match self {
            Self::Text { .. } | Self::Recalled => MsgType::Text,
            Self::Image { .. } => MsgType::Image,
            Self::File { .. } => MsgType::File,
            Self::Clipboard { .. } => MsgType::Clipboard,
            Self::System { .. } => MsgType::System,
        }
    }

    pub fn plain_text(&self) -> String {
        match self {
            Self::Text { text, .. } => text.clone(),
            Self::Image { file_name, .. } => format!("[图片] {file_name}"),
            Self::File { file_name, .. } => format!("[文件] {file_name}"),
            Self::Clipboard { preview_text, .. } => preview_text.clone(),
            Self::System { detail, .. } => detail.clone(),
            Self::Recalled => "[消息已撤回]".to_string(),
        }
    }

    /// Returns the blob BLAKE3 hash referenced by this message, if any.
    pub fn referenced_blob_hash(&self) -> Option<[u8; 32]> {
        match self {
            Self::Image { blake3_hash, .. } | Self::File { blake3_hash, .. } => Some(*blake3_hash),
            Self::Clipboard { blob_hash, .. } => *blob_hash,
            Self::Text { .. } | Self::System { .. } | Self::Recalled => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ClipboardContentType {
    Text = 0,
    Image = 1,
    FileRef = 2,
}

impl ClipboardContentType {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Image,
            2 => Self::FileRef,
            _ => Self::Text,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MessageView {
    pub msg_id: MessageId,
    pub conv_id: ConversationId,
    pub sender_id: DeviceId,
    pub hlc_ts: HlcTimestamp,
    pub epoch: u64,
    pub msg_type: MsgType,
    pub reply_to_id: Option<MessageId>,
    pub body: MessageBody,
    pub state: DeliveryState,
    pub edited_at: Option<u64>,
    pub deleted_at: Option<u64>,
    pub reactions: BTreeMap<String, Vec<DeviceId>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchHit {
    pub msg_id: MessageId,
    pub conv_id: ConversationId,
    pub snippet: String,
    pub hlc_ts: HlcTimestamp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlobRecord {
    pub blake3_hash: [u8; 32],
    pub file_name: String,
    pub size_bytes: u64,
    pub mime_type: String,
    pub local_path: Option<String>,
    pub received_chunks: u32,
    pub total_chunks: u32,
}

/// Summary of locally tracked blob storage (managed cache vs. user-owned external paths).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobStorageStats {
    pub total_blobs: u64,
    pub managed_blobs: u64,
    pub managed_bytes: u64,
    pub external_blobs: u64,
    pub external_bytes: u64,
    pub orphan_managed_blobs: u64,
    pub orphan_managed_bytes: u64,
}

/// Outcome counters returned by `run_blob_gc`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobGcReport {
    pub removed_orphan_blobs: u64,
    pub evicted_quota_blobs: u64,
    pub removed_part_files: u64,
    pub removed_thumb_files: u64,
    pub freed_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipboardItemRecord {
    pub item_id: [u8; 16],
    pub blake3_hash: [u8; 32],
    pub source_device: DeviceId,
    pub content_type: ClipboardContentType,
    pub preview_text: String,
    pub blob_hash: Option<[u8; 32]>,
    pub created_at: u64,
}

/// Hash algorithm supported by RFC 6238 TOTP entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TotpAlgorithm {
    #[default]
    Sha1 = 0,
    Sha256 = 1,
    Sha512 = 2,
}

impl TotpAlgorithm {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Sha256,
            2 => Self::Sha512,
            _ => Self::Sha1,
        }
    }

    pub fn parse_label(s: &str) -> BlinkResult<Self> {
        match s.trim().to_ascii_uppercase().replace('-', "").as_str() {
            "" | "SHA1" => Ok(Self::Sha1),
            "SHA256" => Ok(Self::Sha256),
            "SHA512" => Ok(Self::Sha512),
            other => Err(BlinkError::InvalidArgument(format!(
                "unsupported TOTP algorithm: {other}"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "SHA1",
            Self::Sha256 => "SHA256",
            Self::Sha512 => "SHA512",
        }
    }
}

/// Encrypted payload portion of a TOTP vault entry.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpEntryPayload {
    pub issuer: String,
    pub account: String,
    pub secret: Vec<u8>,
    #[serde(default)]
    pub algorithm: TotpAlgorithm,
    #[serde(default = "default_totp_digits")]
    pub digits: u8,
    #[serde(default = "default_totp_period")]
    pub period: u32,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub created_at_ms: i64,
}

fn default_totp_digits() -> u8 {
    6
}

fn default_totp_period() -> u32 {
    30
}

impl std::fmt::Debug for TotpEntryPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpEntryPayload")
            .field("issuer", &self.issuer)
            .field("account", &self.account)
            .field("secret", &"<redacted>")
            .field("algorithm", &self.algorithm)
            .field("digits", &self.digits)
            .field("period", &self.period)
            .field("pinned", &self.pinned)
            .field("sort_order", &self.sort_order)
            .finish()
    }
}

/// Full TOTP vault record with LWW CRDT version metadata and tombstone flag.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpEntry {
    pub id: [u8; 16],
    pub payload: TotpEntryPayload,
    pub updated_at: HlcTimestamp,
    pub updated_by: DeviceId,
    #[serde(default)]
    pub deleted: bool,
}

impl std::fmt::Debug for TotpEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpEntry")
            .field("id", &hex::encode(self.id))
            .field("payload", &self.payload)
            .field("updated_at", &self.updated_at)
            .field("updated_by", &self.updated_by)
            .field("deleted", &self.deleted)
            .finish()
    }
}

/// Secret-free projection of a TOTP entry rendered by desktop and mobile UIs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpCodeView {
    pub id: [u8; 16],
    pub issuer: String,
    pub account: String,
    pub note: String,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u32,
    pub pinned: bool,
    pub sort_order: i32,
    pub code: String,
    pub next_code: String,
    pub remaining_secs: u32,
}

/// Parsed `otpauth://totp/` preview returned prior to saving.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpParsedPreview {
    pub issuer: String,
    pub account: String,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u32,
    pub current_code: String,
    pub remaining_secs: u32,
    pub duplicate_entry_id: Option<[u8; 16]>,
    pub duplicate_label: Option<String>,
}

/// Compact version entry exchanged during stateless `SelfCluster` TOTP vault sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpVersionDigest {
    pub entry_id: [u8; 16],
    pub updated_hlc: HlcTimestamp,
    pub updated_by: DeviceId,
}

/// Summary returned by batch TOTP / encrypted `.blinkbackup` import operations.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpImportReport {
    pub imported: u32,
    pub skipped_duplicates: u32,
    pub skipped_invalid: u32,
    pub has_identity: bool,
}

/// Payload encoded inside a `blinkim://pair?v=1&...` one-tap QR pairing / direct-connect URI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingQrPayload {
    pub device_id: DeviceId,
    pub addr: String,
    pub pin: String,
    pub allow_self: bool,
    pub device_name: String,
}

fn percent_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode_component(input: &str) -> BlinkResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                if i + 2 >= bytes.len() {
                    return Err(BlinkError::InvalidArgument(
                        "truncated percent-encoding in URI".into(),
                    ));
                }
                let hi = (bytes[i + 1] as char)
                    .to_digit(16)
                    .ok_or_else(|| BlinkError::InvalidArgument("invalid percent-encoding".into()))?;
                let lo = (bytes[i + 2] as char)
                    .to_digit(16)
                    .ok_or_else(|| BlinkError::InvalidArgument("invalid percent-encoding".into()))?;
                out.push(((hi << 4) | lo) as u8);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out)
        .map_err(|_| BlinkError::InvalidArgument("non-UTF8 percent-encoded URI component".into()))
}

impl PairingQrPayload {
    /// Encode as `blinkim://pair?v=1&id=<hex>&addr=<ip:port>&pin=<6-digit>&self=<0|1>&name=<encoded>`.
    pub fn to_uri(&self) -> BlinkResult<String> {
        let parsed_addr: std::net::SocketAddr = self
            .addr
            .trim()
            .parse()
            .map_err(|_| BlinkError::InvalidArgument(format!("invalid pairing addr: {}", self.addr)))?;
        if parsed_addr.port() == 0 {
            return Err(BlinkError::InvalidArgument(
                "pairing addr port must be non-zero".into(),
            ));
        }
        let pin = self.pin.trim();
        if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BlinkError::InvalidArgument(
                "pairing PIN must be exactly 6 digits".into(),
            ));
        }
        let mut uri = format!(
            "blinkim://pair?v=1&id={}&addr={}&pin={}&self={}",
            self.device_id.to_hex(),
            percent_encode_component(&parsed_addr.to_string()),
            pin,
            if self.allow_self { "1" } else { "0" }
        );
        let name = self.device_name.trim();
        if !name.is_empty() {
            uri.push_str("&name=");
            uri.push_str(&percent_encode_component(name));
        }
        Ok(uri)
    }

    /// Parse and validate a `blinkim://pair?v=1&...` URI.
    pub fn parse_uri(uri: &str) -> BlinkResult<Self> {
        let trimmed = uri.trim();
        let query = trimmed
            .strip_prefix("blinkim://pair?")
            .ok_or_else(|| BlinkError::InvalidArgument("URI must start with blinkim://pair?".into()))?;
        let mut version: Option<String> = None;
        let mut id_hex: Option<String> = None;
        let mut addr_str: Option<String> = None;
        let mut pin_str: Option<String> = None;
        let mut allow_self = false;
        let mut device_name = String::new();

        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair
                .split_once('=')
                .ok_or_else(|| BlinkError::InvalidArgument("malformed query parameter".into()))?;
            let decoded = percent_decode_component(v)?;
            match k {
                "v" => version = Some(decoded),
                "id" => id_hex = Some(decoded),
                "addr" => addr_str = Some(decoded),
                "pin" => pin_str = Some(decoded),
                "self" => {
                    allow_self = matches!(decoded.as_str(), "1" | "true" | "TRUE" | "yes");
                }
                "name" => device_name = decoded,
                _ => {}
            }
        }

        if version.as_deref() != Some("1") {
            return Err(BlinkError::InvalidArgument(format!(
                "unsupported pairing QR version: {}",
                version.unwrap_or_else(|| "<missing>".into())
            )));
        }
        let device_id = DeviceId::from_hex(
            id_hex
                .as_deref()
                .ok_or_else(|| BlinkError::InvalidArgument("missing pairing device id".into()))?,
        )?;
        let addr_raw = addr_str
            .ok_or_else(|| BlinkError::InvalidArgument("missing pairing addr".into()))?;
        let parsed_addr: std::net::SocketAddr = addr_raw
            .trim()
            .parse()
            .map_err(|_| BlinkError::InvalidArgument(format!("invalid pairing addr: {addr_raw}")))?;
        if parsed_addr.port() == 0 {
            return Err(BlinkError::InvalidArgument(
                "pairing addr port must be non-zero".into(),
            ));
        }
        let pin = pin_str
            .ok_or_else(|| BlinkError::InvalidArgument("missing pairing pin".into()))?;
        if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BlinkError::InvalidArgument(
                "pairing PIN must be exactly 6 digits".into(),
            ));
        }
        Ok(Self {
            device_id,
            addr: parsed_addr.to_string(),
            pin,
            allow_self,
            device_name,
        })
    }
}

/// Wire protocol frames multiplexed over QUIC Control stream.
/// Membership record exchanged between `SelfCluster` peers for automatic pairwise linking and
/// HLC-ordered revocation tombstones (prevents removed devices from resurrecting on reconnect).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfClusterRosterEntry {
    pub device_id: DeviceId,
    pub nickname: String,
    pub ed25519_pub: [u8; 32],
    pub x25519_pub: [u8; 32],
    pub os: PlatformOs,
    pub last_ip: Option<String>,
    pub port: u16,
    pub updated_hlc: HlcTimestamp,
    pub revoked: bool,
    pub actor_device_id: DeviceId,
}

/// Policy governing automatic acceptance of incoming Quick Drop transfers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum QuickDropReceivePolicy {
    #[default]
    AutoAcceptSelf = 0,
    AutoAcceptAll = 1,
    AlwaysAsk = 2,
}

impl QuickDropReceivePolicy {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::AutoAcceptAll,
            2 => Self::AlwaysAsk,
            _ => Self::AutoAcceptSelf,
        }
    }
}

/// Transfer direction for a Quick Drop session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum QuickDropDirection {
    Sending = 0,
    Receiving = 1,
}

/// Lifecycle status of a Quick Drop session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum QuickDropStatus {
    PendingOffer = 0,
    Transferring = 1,
    Completed = 2,
    Declined = 3,
    Cancelled = 4,
    Failed = 5,
}

/// Metadata for a single file inside a Quick Drop offer (supports nested folder trees).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickDropFileMeta {
    /// 32-byte chunk transfer identifier (equals full BLAKE3 hash when `blake3_verified` is true,
    /// or a deterministic synthetic stream ID for large files in streaming mode).
    pub transfer_id: [u8; 32],
    /// Normalized `/`-separated relative path (e.g. `photo.jpg` or `project/src/main.rs`).
    pub relative_path: String,
    pub size_bytes: u64,
    pub mime_type: String,
    pub total_chunks: u32,
    pub file_key: [u8; 32],
    /// `true` when `transfer_id` is the exact BLAKE3 content hash; `false` for streaming large-file mode.
    #[serde(default)]
    pub blake3_verified: bool,
}

/// UI-facing snapshot of an active or recent Quick Drop session (kept in memory only; never in IM DB).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickDropSessionView {
    pub session_id: [u8; 16],
    pub peer_id: DeviceId,
    pub peer_name: String,
    pub peer_trust: TrustLevel,
    pub direction: QuickDropDirection,
    pub status: QuickDropStatus,
    pub files: Vec<QuickDropFileMeta>,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub completed_files: u32,
    pub save_dir: Option<String>,
    pub saved_paths: Vec<String>,
    pub error: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_chat_id_is_symmetric() {
        let a = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let b = DeviceId::from_ed25519_pub(&[2u8; 32]);
        assert_eq!(
            ConversationId::direct_chat(a, b),
            ConversationId::direct_chat(b, a)
        );
        assert_eq!(a.short_fingerprint().len(), 9);
        assert_eq!(&a.short_fingerprint()[4..5], "-");
    }

    #[test]
    fn hlc_preserves_monotonicity_and_causality() {
        let clock = HlcClock::with_initial(HlcTimestamp::new(1_000, 0));
        let t1 = clock.now_with_wall(1_000);
        let t2 = clock.now_with_wall(1_000);
        assert!(t2 > t1);
        assert_eq!(t2.wall_ms(), 1_000);
        assert_eq!(t2.counter(), t1.counter() + 1);

        let remote = HlcTimestamp::new(1_500, 7);
        let merged = clock.receive_with_wall(remote, 1_000);
        assert!(merged > remote);
        assert_eq!(merged.wall_ms(), 1_500);
        assert_eq!(merged.counter(), 8);
    }

    #[test]
    fn hlc_clamps_future_drift_and_signed_limit() {
        let wall = 10_000_000u64;
        let clock = HlcClock::with_initial(HlcTimestamp::new(wall, 0));
        let far_future = HlcTimestamp::new(wall + HlcClock::MAX_DRIFT_MS + 999_999, 42);
        let merged = clock.receive_with_wall(far_future, wall);
        assert_eq!(merged.wall_ms(), wall + HlcClock::MAX_DRIFT_MS);
        assert_eq!(merged.counter(), 0);
        assert!(merged.as_u64() <= i64::MAX as u64);

        let high_bit = HlcTimestamp::new((1u64 << 48) - 1, u16::MAX);
        let merged_cap = clock.receive_with_wall(high_bit, (1u64 << 48) - 1);
        assert_eq!(merged_cap.wall_ms(), HlcClock::MAX_SIGNED_WALL_MS);
        assert!(merged_cap.as_u64() <= i64::MAX as u64);
    }

    #[test]
    fn pairing_qr_uri_roundtrip_and_validation() {
        let dev_id = DeviceId::from_ed25519_pub(&[0xAB; 32]);
        let payload = PairingQrPayload {
            device_id: dev_id,
            addr: "192.168.10.24:42420".into(),
            pin: "042819".into(),
            allow_self: true,
            device_name: "泽克的 MacBook Pro".into(),
        };
        let uri = payload.to_uri().unwrap();
        assert!(uri.starts_with("blinkim://pair?v=1&"));
        let parsed = PairingQrPayload::parse_uri(&uri).unwrap();
        assert_eq!(parsed, payload);

        // IPv6 address roundtrip
        let v6 = PairingQrPayload {
            device_id: dev_id,
            addr: "[::1]:54321".into(),
            pin: "999000".into(),
            allow_self: false,
            device_name: "Office Linux".into(),
        };
        let v6_uri = v6.to_uri().unwrap();
        assert_eq!(PairingQrPayload::parse_uri(&v6_uri).unwrap(), v6);

        // Reject invalid scheme, version, pin, port 0, and malformed id
        assert!(PairingQrPayload::parse_uri("https://example.com").is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace("v=1", "v=2")).is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace("pin=042819", "pin=1234")).is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace("42420", "0")).is_err());
        assert!(PairingQrPayload::parse_uri(&uri.replace(&dev_id.to_hex(), "deadbeef")).is_err());
    }
}
