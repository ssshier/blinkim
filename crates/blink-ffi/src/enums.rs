use blink_core::{
    AppLifecycleState, AppRestoreMode, BlinkError, ClipboardContentType, ConversationType,
    DeliveryState, MsgType, QuickDropDirection, QuickDropReceivePolicy, QuickDropStatus,
    TotpAlgorithm, TrustLevel, UpdatePlatform,
};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiBlinkError {
    #[error("{reason}")]
    InvalidInput { reason: String },
    #[error("{reason}")]
    NotFound { reason: String },
    #[error("{reason}")]
    PermissionDenied { reason: String },
    #[error("{reason}")]
    Crypto { reason: String },
    #[error("{reason}")]
    Storage { reason: String },
    #[error("{reason}")]
    Network { reason: String },
    #[error("{reason}")]
    Pairing { reason: String },
    #[error("{reason}")]
    Clipboard { reason: String },
    #[error("{reason}")]
    Failure { reason: String },
}

impl From<BlinkError> for FfiBlinkError {
    fn from(e: BlinkError) -> Self {
        let reason = e.to_string();
        match e {
            BlinkError::InvalidArgument(_) => Self::InvalidInput { reason },
            BlinkError::NotFound(_) => Self::NotFound { reason },
            BlinkError::PermissionDenied(_) => Self::PermissionDenied { reason },
            BlinkError::Crypto(_) => Self::Crypto { reason },
            BlinkError::Storage(_) => Self::Storage { reason },
            BlinkError::Network(_) => Self::Network { reason },
            BlinkError::Pairing(_) => Self::Pairing { reason },
            BlinkError::Clipboard(_) => Self::Clipboard { reason },
            BlinkError::Internal(_) => Self::Failure { reason },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAppLifecycleState {
    Foreground,
    Background,
    Suspended,
}

impl From<FfiAppLifecycleState> for AppLifecycleState {
    fn from(value: FfiAppLifecycleState) -> Self {
        match value {
            FfiAppLifecycleState::Foreground => Self::Foreground,
            FfiAppLifecycleState::Background => Self::Background,
            FfiAppLifecycleState::Suspended => Self::Suspended,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, uniffi::Enum)]
pub enum FfiTrustLevel {
    Unverified,
    Verified,
    SelfCluster,
}

impl From<TrustLevel> for FfiTrustLevel {
    fn from(value: TrustLevel) -> Self {
        match value {
            TrustLevel::Unverified => Self::Unverified,
            TrustLevel::Verified => Self::Verified,
            TrustLevel::SelfCluster => Self::SelfCluster,
        }
    }
}

impl From<FfiTrustLevel> for TrustLevel {
    fn from(value: FfiTrustLevel) -> Self {
        match value {
            FfiTrustLevel::Unverified => Self::Unverified,
            FfiTrustLevel::Verified => Self::Verified,
            FfiTrustLevel::SelfCluster => Self::SelfCluster,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiConversationType {
    Chat,
    Group,
    SelfCluster,
}

impl From<ConversationType> for FfiConversationType {
    fn from(value: ConversationType) -> Self {
        match value {
            ConversationType::Chat => Self::Chat,
            ConversationType::Group => Self::Group,
            ConversationType::SelfCluster => Self::SelfCluster,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiMsgType {
    Text,
    Image,
    File,
    Clipboard,
    System,
}

impl From<MsgType> for FfiMsgType {
    fn from(value: MsgType) -> Self {
        match value {
            MsgType::Text => Self::Text,
            MsgType::Image => Self::Image,
            MsgType::File => Self::File,
            MsgType::Clipboard => Self::Clipboard,
            MsgType::System => Self::System,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDeliveryState {
    Sending,
    Sent,
    Delivered,
    Read,
    Failed,
}

impl From<DeliveryState> for FfiDeliveryState {
    fn from(value: DeliveryState) -> Self {
        match value {
            DeliveryState::Sending => Self::Sending,
            DeliveryState::Sent => Self::Sent,
            DeliveryState::Delivered => Self::Delivered,
            DeliveryState::Read => Self::Read,
            DeliveryState::Failed => Self::Failed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiClipboardContentType {
    Text,
    Image,
    FileRef,
}

impl From<ClipboardContentType> for FfiClipboardContentType {
    fn from(value: ClipboardContentType) -> Self {
        match value {
            ClipboardContentType::Text => Self::Text,
            ClipboardContentType::Image => Self::Image,
            ClipboardContentType::FileRef => Self::FileRef,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiTotpAlgorithm {
    Sha1,
    Sha256,
    Sha512,
}

impl From<TotpAlgorithm> for FfiTotpAlgorithm {
    fn from(value: TotpAlgorithm) -> Self {
        match value {
            TotpAlgorithm::Sha1 => Self::Sha1,
            TotpAlgorithm::Sha256 => Self::Sha256,
            TotpAlgorithm::Sha512 => Self::Sha512,
        }
    }
}

impl From<FfiTotpAlgorithm> for TotpAlgorithm {
    fn from(value: FfiTotpAlgorithm) -> Self {
        match value {
            FfiTotpAlgorithm::Sha1 => Self::Sha1,
            FfiTotpAlgorithm::Sha256 => Self::Sha256,
            FfiTotpAlgorithm::Sha512 => Self::Sha512,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiQuickDropReceivePolicy {
    AutoAcceptSelf,
    AutoAcceptAll,
    AlwaysAsk,
}

impl From<QuickDropReceivePolicy> for FfiQuickDropReceivePolicy {
    fn from(value: QuickDropReceivePolicy) -> Self {
        match value {
            QuickDropReceivePolicy::AutoAcceptSelf => Self::AutoAcceptSelf,
            QuickDropReceivePolicy::AutoAcceptAll => Self::AutoAcceptAll,
            QuickDropReceivePolicy::AlwaysAsk => Self::AlwaysAsk,
        }
    }
}

impl From<FfiQuickDropReceivePolicy> for QuickDropReceivePolicy {
    fn from(value: FfiQuickDropReceivePolicy) -> Self {
        match value {
            FfiQuickDropReceivePolicy::AutoAcceptSelf => Self::AutoAcceptSelf,
            FfiQuickDropReceivePolicy::AutoAcceptAll => Self::AutoAcceptAll,
            FfiQuickDropReceivePolicy::AlwaysAsk => Self::AlwaysAsk,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiQuickDropDirection {
    Sending,
    Receiving,
}

impl From<QuickDropDirection> for FfiQuickDropDirection {
    fn from(value: QuickDropDirection) -> Self {
        match value {
            QuickDropDirection::Sending => Self::Sending,
            QuickDropDirection::Receiving => Self::Receiving,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiQuickDropStatus {
    PendingOffer,
    Transferring,
    Completed,
    Declined,
    Cancelled,
    Failed,
}

impl From<QuickDropStatus> for FfiQuickDropStatus {
    fn from(value: QuickDropStatus) -> Self {
        match value {
            QuickDropStatus::PendingOffer => Self::PendingOffer,
            QuickDropStatus::Transferring => Self::Transferring,
            QuickDropStatus::Completed => Self::Completed,
            QuickDropStatus::Declined => Self::Declined,
            QuickDropStatus::Cancelled => Self::Cancelled,
            QuickDropStatus::Failed => Self::Failed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAppRestoreMode {
    ReplaceIdentity,
    MergeIntoCurrent,
}

impl From<AppRestoreMode> for FfiAppRestoreMode {
    fn from(value: AppRestoreMode) -> Self {
        match value {
            AppRestoreMode::ReplaceIdentity => Self::ReplaceIdentity,
            AppRestoreMode::MergeIntoCurrent => Self::MergeIntoCurrent,
        }
    }
}

impl From<FfiAppRestoreMode> for AppRestoreMode {
    fn from(value: FfiAppRestoreMode) -> Self {
        match value {
            FfiAppRestoreMode::ReplaceIdentity => Self::ReplaceIdentity,
            FfiAppRestoreMode::MergeIntoCurrent => Self::MergeIntoCurrent,
        }
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiUpdatePlatform {
    WindowsX64,
    MacosArm64,
    LinuxX64,
    AndroidUniversal,
}

impl From<UpdatePlatform> for FfiUpdatePlatform {
    fn from(value: UpdatePlatform) -> Self {
        match value {
            UpdatePlatform::WindowsX64 => Self::WindowsX64,
            UpdatePlatform::MacosArm64 => Self::MacosArm64,
            UpdatePlatform::LinuxX64 => Self::LinuxX64,
            UpdatePlatform::AndroidUniversal => Self::AndroidUniversal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FfiUpdateStateKind {
    Idle,
    Checking,
    Available,
    Downloading,
    ReadyToInstall,
    Failed,
}
