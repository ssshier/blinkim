//! `blink-ffi`: UniFFI bindings exporting Kotlin Coroutines & Swift async/await APIs
//! directly from `blink-sdk`.

mod client;
mod enums;
mod events;
mod mappers;
mod records;

uniffi::setup_scaffolding!();

pub use client::FfiBlinkClient;
pub use enums::{
    FfiAppLifecycleState, FfiBlinkError, FfiClipboardContentType, FfiConversationType,
    FfiDeliveryState, FfiMsgType, FfiQuickDropDirection, FfiQuickDropReceivePolicy,
    FfiQuickDropStatus, FfiTotpAlgorithm, FfiTrustLevel,
};
pub use events::{FfiBlinkEvent, FfiBlinkEventListener, FfiPlatformAdapters};
pub use records::{
    FfiBlinkConfig, FfiBlobGcReport, FfiBlobRecord, FfiBlobStorageStats, FfiClipboardItemRecord,
    FfiConversationSummary, FfiDeviceInfo, FfiImageAttachment, FfiMessageView,
    FfiQuickDropFileMeta, FfiQuickDropSessionView, FfiSearchHit, FfiTotpCodeView,
    FfiTotpImportReport, FfiTotpParsedPreview,
};
