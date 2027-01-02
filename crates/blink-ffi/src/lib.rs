//! `blink-ffi`: UniFFI bindings exporting Kotlin Coroutines & Swift async/await APIs
//! directly from `blink-sdk`.

mod client;
mod enums;
mod events;
mod mappers;
mod markdown;
mod records;

uniffi::setup_scaffolding!();

pub use client::{
    ffi_default_app_backup_filename, ffi_restore_app_backup_replace_identity, FfiBlinkClient,
};
pub use markdown::{ffi_html_to_markdown, ffi_parse_markdown, FfiMdBlock, FfiMdSpan};
pub use enums::{
    FfiAppLifecycleState, FfiAppRestoreMode, FfiBlinkError, FfiClipboardContentType,
    FfiConversationType, FfiDeliveryState, FfiMsgType, FfiQuickDropDirection,
    FfiQuickDropReceivePolicy, FfiQuickDropStatus, FfiTotpAlgorithm, FfiTrustLevel,
    FfiUpdatePlatform, FfiUpdateStateKind,
};
pub use events::{FfiBlinkEvent, FfiBlinkEventListener, FfiPlatformAdapters};
pub use records::{
    FfiAppBackupOptions, FfiAppBackupSummary, FfiAppRestoreReport, FfiBlinkConfig,
    FfiBlobGcReport, FfiBlobRecord, FfiBlobStorageStats, FfiClipboardItemRecord,
    FfiConversationSummary, FfiDeviceInfo, FfiImageAttachment, FfiMessageView, FfiPendingUpdate,
    FfiQuickDropFileMeta, FfiQuickDropSessionView, FfiSearchHit, FfiTotpCodeView,
    FfiTotpImportReport, FfiTotpParsedPreview, FfiUpdateReleaseInfo, FfiUpdateStatusSnapshot,
};
