//! `blink-core`: Pure-Rust domain models, 64-bit Hybrid Logical Clock (HLC),
//! message state machine, wire protocol types, and incremental event bus models.

pub mod backup;
pub mod chat;
pub mod device;
pub mod error;
pub mod html_markdown;
#[cfg(test)]
mod html_markdown_tests;
pub mod ids;
pub mod markdown;
pub mod protocol;
pub mod quick_drop;
pub mod totp;
pub mod updater;

pub use backup::*;
pub use chat::*;
pub use device::*;
pub use error::*;
pub use html_markdown::*;
pub use ids::*;
pub use markdown::*;
pub use protocol::*;
pub use quick_drop::*;
pub use totp::*;
pub use updater::*;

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

