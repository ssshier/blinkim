use crate::ids::{ConversationId, DeviceId, HlcTimestamp, MessageId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

