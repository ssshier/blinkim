use crate::client::FfiBlinkClient;
use crate::enums::FfiBlinkError;
use crate::events::{AdapterBridge, FfiPlatformAdapters};
use crate::records::{FfiAppBackupOptions, FfiAppBackupSummary, FfiAppRestoreReport};
use blink_core::{AppBackupScope, AppBackupSummary, AppRestoreReport};
use blink_sdk::{default_backup_filename, inspect_app_backup_file, restore_app_backup_replace_identity};
use std::path::Path;
use std::sync::Arc;

pub(crate) fn map_backup_summary(s: &AppBackupSummary) -> FfiAppBackupSummary {
    FfiAppBackupSummary {
        format_version: s.format_version,
        exported_at_ms: s.exported_at_ms,
        source_device_id: s.source_device_id.map(|id| id.as_bytes().to_vec()),
        source_nickname: s.source_nickname.clone(),
        source_os: s.source_os.map(|os| os.as_str().to_string()),
        includes_identity: s.includes_identity,
        includes_blobs: s.includes_blobs,
        device_count: s.device_count,
        conversation_count: s.conversation_count,
        message_count: s.message_count,
        totp_count: s.totp_count,
        clipboard_count: s.clipboard_count,
        blob_count: s.blob_count,
        blob_total_bytes: s.blob_total_bytes,
        archive_size_bytes: s.archive_size_bytes,
    }
}

pub(crate) fn map_restore_report(r: &AppRestoreReport) -> FfiAppRestoreReport {
    FfiAppRestoreReport {
        mode: r.mode.into(),
        identity_replaced: r.identity_replaced,
        devices_imported: r.devices_imported,
        conversations_imported: r.conversations_imported,
        messages_imported: r.messages_imported,
        totp_imported: r.totp_imported,
        totp_skipped_duplicates: r.totp_skipped_duplicates,
        clipboard_imported: r.clipboard_imported,
        blobs_restored: r.blobs_restored,
        restart_required: r.restart_required,
    }
}

#[uniffi::export]
impl FfiBlinkClient {
    pub fn export_app_backup_to_file(
        &self,
        output_path: String,
        passphrase: String,
        options: FfiAppBackupOptions,
    ) -> Result<FfiAppBackupSummary, FfiBlinkError> {
        let scope = AppBackupScope {
            include_identity: options.include_identity,
            include_blobs: options.include_blobs,
            include_clipboard: options.include_clipboard,
        };
        let summary = self
            .inner
            .export_app_backup_to_file(Path::new(&output_path), &passphrase, &scope)?;
        Ok(map_backup_summary(&summary))
    }

    pub fn inspect_app_backup_file(
        &self,
        input_path: String,
        passphrase: String,
    ) -> Result<FfiAppBackupSummary, FfiBlinkError> {
        let summary = inspect_app_backup_file(Path::new(&input_path), &passphrase)?;
        Ok(map_backup_summary(&summary))
    }

    pub fn merge_app_backup_file(
        &self,
        input_path: String,
        passphrase: String,
    ) -> Result<FfiAppRestoreReport, FfiBlinkError> {
        let report = self
            .inner
            .merge_app_backup_file(Path::new(&input_path), &passphrase)?;
        Ok(map_restore_report(&report))
    }
}

/// Offline full-identity restore (`ReplaceIdentity`). Must be called after `shutdown()`
/// and before starting a new `FfiBlinkClient`.
#[uniffi::export]
pub fn ffi_restore_app_backup_replace_identity(
    data_dir: String,
    archive_path: String,
    passphrase: String,
    adapters: Box<dyn FfiPlatformAdapters>,
) -> Result<FfiAppRestoreReport, FfiBlinkError> {
    let report = restore_app_backup_replace_identity(
        Path::new(&data_dir),
        Path::new(&archive_path),
        &passphrase,
        Arc::new(AdapterBridge(adapters)),
    )?;
    Ok(map_restore_report(&report))
}

/// Generate a collision-free UTC default `.blinkbackup` filename for file save pickers.
#[uniffi::export]
pub fn ffi_default_app_backup_filename(device_name: Option<String>, exported_at_ms: u64) -> String {
    default_backup_filename(device_name.as_deref(), exported_at_ms)
}
