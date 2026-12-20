use crate::device::TrustLevel;
use crate::ids::DeviceId;
use serde::{Deserialize, Serialize};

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

