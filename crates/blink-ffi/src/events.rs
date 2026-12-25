use crate::client::{map_restore_report, map_update_status};
use crate::enums::{FfiBlinkError, FfiDeliveryState, FfiTrustLevel};
use crate::mappers::{map_clip, map_conv, map_device, map_msg, map_quick_drop_session};
use crate::records::{
    FfiAppRestoreReport, FfiClipboardItemRecord, FfiConversationSummary, FfiDeviceInfo,
    FfiMessageView, FfiQuickDropSessionView, FfiUpdateStatusSnapshot,
};
use blink_core::BlinkEvent;
use blink_sdk::{BlinkClient, BlinkEventListener, PlatformAdapters};

#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiBlinkEvent {
    DeviceOffline {
        device_id: Vec<u8>,
    },
    DeviceDiscovered {
        device: FfiDeviceInfo,
    },
    PairingRequested {
        device_id: Vec<u8>,
        short_fingerprint: String,
    },
    PairingFailed {
        device_id: Vec<u8>,
    },
    DeviceVerified {
        device_id: Vec<u8>,
        trust_level: FfiTrustLevel,
    },
    ConversationUpdated {
        conversation: FfiConversationSummary,
    },
    MessageReceived {
        message: FfiMessageView,
    },
    MessageStateChanged {
        conv_id: Vec<u8>,
        msg_id: Vec<u8>,
        state: FfiDeliveryState,
    },
    MessageRecalled {
        conv_id: Vec<u8>,
        msg_id: Vec<u8>,
    },
    ReactionUpdated {
        conv_id: Vec<u8>,
        msg_id: Vec<u8>,
        emoji: String,
        sender_id: Vec<u8>,
    },
    ClipboardSynced {
        item: FfiClipboardItemRecord,
    },
    TransferProgress {
        blake3_hash: Vec<u8>,
        received_chunks: u32,
        total_chunks: u32,
    },
    TypingIndicator {
        conv_id: Vec<u8>,
        sender_id: Vec<u8>,
        is_typing: bool,
    },
    TotpVaultUpdated,
    SelfUpgradeRequested {
        device_id: Vec<u8>,
        short_fingerprint: String,
    },
    SelfUpgradeDeclined {
        device_id: Vec<u8>,
    },
    SelfClusterAutoLinked {
        device_id: Vec<u8>,
        device_name: String,
        via_device_id: Vec<u8>,
        via_device_name: String,
    },
    SelfClusterMemberRevoked {
        device_id: Vec<u8>,
        device_name: String,
        via_device_id: Vec<u8>,
        via_device_name: String,
    },
    QuickDropOffered {
        session: FfiQuickDropSessionView,
    },
    QuickDropUpdated {
        session: FfiQuickDropSessionView,
    },
    AppBackupRestored {
        report: FfiAppRestoreReport,
    },
    UpdateStatusChanged {
        status: FfiUpdateStatusSnapshot,
    },
}

#[uniffi::export(callback_interface)]
pub trait FfiPlatformAdapters: Send + Sync {
    fn load_identity_secret(&self) -> Option<Vec<u8>>;
    fn save_identity_secret(&self, bytes: Vec<u8>) -> Result<(), FfiBlinkError>;
    fn read_clipboard_text(&self) -> Result<String, FfiBlinkError>;
    fn write_clipboard_text(&self, text: String) -> Result<(), FfiBlinkError>;
}

#[uniffi::export(callback_interface)]
pub trait FfiBlinkEventListener: Send + Sync {
    fn on_event(&self, event: FfiBlinkEvent);
}

pub(crate) struct AdapterBridge(pub(crate) Box<dyn FfiPlatformAdapters>);

impl PlatformAdapters for AdapterBridge {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        self.0.load_identity_secret()
    }
    fn save_identity_secret(&self, bytes: &[u8]) -> blink_core::BlinkResult<()> {
        self.0
            .save_identity_secret(bytes.to_vec())
            .map_err(|e| blink_core::BlinkError::Storage(e.to_string()))
    }
    fn read_clipboard_text(&self) -> blink_core::BlinkResult<String> {
        self.0
            .read_clipboard_text()
            .map_err(|e| blink_core::BlinkError::Clipboard(e.to_string()))
    }
    fn write_clipboard_text(&self, text: &str) -> blink_core::BlinkResult<()> {
        self.0
            .write_clipboard_text(text.to_string())
            .map_err(|e| blink_core::BlinkError::Clipboard(e.to_string()))
    }
}

pub(crate) struct ListenerBridge(
    pub(crate) Box<dyn FfiBlinkEventListener>,
    pub(crate) std::sync::Weak<BlinkClient>,
);

impl BlinkEventListener for ListenerBridge {
    fn on_event(&self, event: BlinkEvent) {
        let mapped = match event {
            BlinkEvent::DeviceDiscovered(d) => {
                let Some(client) = self.1.upgrade() else {
                    return;
                };
                FfiBlinkEvent::DeviceDiscovered {
                    device: map_device(&d, client.self_device_id()),
                }
            }
            BlinkEvent::PairingRequested { device_id } => FfiBlinkEvent::PairingRequested {
                device_id: device_id.as_bytes().to_vec(),
                short_fingerprint: device_id.short_fingerprint(),
            },
            BlinkEvent::PairingFailed { device_id } => FfiBlinkEvent::PairingFailed {
                device_id: device_id.as_bytes().to_vec(),
            },
            BlinkEvent::DeviceVerified {
                device_id,
                trust_level,
            } => FfiBlinkEvent::DeviceVerified {
                device_id: device_id.as_bytes().to_vec(),
                trust_level: trust_level.into(),
            },
            BlinkEvent::ConversationUpdated(c) => FfiBlinkEvent::ConversationUpdated {
                conversation: map_conv(&c),
            },
            BlinkEvent::MessageReceived(m) => {
                let Some(client) = self.1.upgrade() else {
                    return;
                };
                FfiBlinkEvent::MessageReceived {
                    message: map_msg(&m, &client),
                }
            }
            BlinkEvent::MessageStateChanged {
                conv_id,
                msg_id,
                state,
            } => FfiBlinkEvent::MessageStateChanged {
                conv_id: conv_id.as_bytes().to_vec(),
                msg_id: msg_id.as_bytes().to_vec(),
                state: state.into(),
            },
            BlinkEvent::MessageRecalled { conv_id, msg_id } => FfiBlinkEvent::MessageRecalled {
                conv_id: conv_id.as_bytes().to_vec(),
                msg_id: msg_id.as_bytes().to_vec(),
            },
            BlinkEvent::ReactionUpdated {
                conv_id,
                msg_id,
                emoji,
                sender_id,
            } => FfiBlinkEvent::ReactionUpdated {
                conv_id: conv_id.as_bytes().to_vec(),
                msg_id: msg_id.as_bytes().to_vec(),
                emoji,
                sender_id: sender_id.as_bytes().to_vec(),
            },
            BlinkEvent::ClipboardSynced(item) => FfiBlinkEvent::ClipboardSynced {
                item: map_clip(&item),
            },
            BlinkEvent::TransferProgress {
                blake3_hash,
                received_chunks,
                total_chunks,
            } => FfiBlinkEvent::TransferProgress {
                blake3_hash: blake3_hash.to_vec(),
                received_chunks,
                total_chunks,
            },
            BlinkEvent::DeviceOffline(id) => FfiBlinkEvent::DeviceOffline {
                device_id: id.as_bytes().to_vec(),
            },
            BlinkEvent::TypingIndicator {
                conv_id,
                sender_id,
                is_typing,
            } => FfiBlinkEvent::TypingIndicator {
                conv_id: conv_id.as_bytes().to_vec(),
                sender_id: sender_id.as_bytes().to_vec(),
                is_typing,
            },
            BlinkEvent::TotpVaultUpdated => FfiBlinkEvent::TotpVaultUpdated,
            BlinkEvent::SelfUpgradeRequested { device_id } => FfiBlinkEvent::SelfUpgradeRequested {
                device_id: device_id.as_bytes().to_vec(),
                short_fingerprint: device_id.short_fingerprint(),
            },
            BlinkEvent::SelfUpgradeDeclined { device_id } => FfiBlinkEvent::SelfUpgradeDeclined {
                device_id: device_id.as_bytes().to_vec(),
            },
            BlinkEvent::SelfClusterAutoLinked {
                device_id,
                device_name,
                via_device_id,
                via_device_name,
            } => FfiBlinkEvent::SelfClusterAutoLinked {
                device_id: device_id.as_bytes().to_vec(),
                device_name,
                via_device_id: via_device_id.as_bytes().to_vec(),
                via_device_name,
            },
            BlinkEvent::SelfClusterMemberRevoked {
                device_id,
                device_name,
                via_device_id,
                via_device_name,
            } => FfiBlinkEvent::SelfClusterMemberRevoked {
                device_id: device_id.as_bytes().to_vec(),
                device_name,
                via_device_id: via_device_id.as_bytes().to_vec(),
                via_device_name,
            },
            BlinkEvent::QuickDropOffered(session) => FfiBlinkEvent::QuickDropOffered {
                session: map_quick_drop_session(&session),
            },
            BlinkEvent::QuickDropUpdated(session) => FfiBlinkEvent::QuickDropUpdated {
                session: map_quick_drop_session(&session),
            },
            BlinkEvent::AppBackupRestored { report } => FfiBlinkEvent::AppBackupRestored {
                report: map_restore_report(&report),
            },
            BlinkEvent::UpdateStatusChanged { status } => FfiBlinkEvent::UpdateStatusChanged {
                status: map_update_status(&status),
            },
            BlinkEvent::DeviceRemoved(_) | BlinkEvent::ConversationDeleted(_) => return,
        };
        self.0.on_event(mapped);
    }
}
