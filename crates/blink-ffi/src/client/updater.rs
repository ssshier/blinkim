use crate::client::FfiBlinkClient;
use crate::enums::{FfiBlinkError, FfiUpdateStateKind};
use crate::records::{FfiPendingUpdate, FfiUpdateReleaseInfo, FfiUpdateStatusSnapshot};
use blink_core::{PendingUpdateRecord, UpdateReleaseInfo, UpdateStatus};

pub(crate) fn map_release_info(info: &UpdateReleaseInfo) -> FfiUpdateReleaseInfo {
    FfiUpdateReleaseInfo {
        version: info.version.clone(),
        published_at: info.published_at.clone(),
        release_notes: info.release_notes.clone(),
        download_url: info.download_url.clone(),
        sha256_hex: info.sha256_hex.clone(),
        size_bytes: info.size_bytes,
        version_code: info.version_code,
    }
}

pub(crate) fn map_pending_update(rec: &PendingUpdateRecord) -> FfiPendingUpdate {
    FfiPendingUpdate {
        version: rec.version.clone(),
        version_code: rec.version_code,
        platform: rec.platform.into(),
        artifact_path: rec.artifact_path.clone(),
        sha256_hex: rec.sha256_hex.clone(),
        size_bytes: rec.size_bytes,
        attempts: rec.attempts,
        created_at_ms: rec.created_at_ms,
        last_error: rec.last_error.clone(),
    }
}

pub(crate) fn map_update_status(status: &UpdateStatus) -> FfiUpdateStatusSnapshot {
    match status {
        UpdateStatus::Idle => FfiUpdateStatusSnapshot {
            kind: FfiUpdateStateKind::Idle,
            manual: false,
            info: None,
            pending: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            error_message: None,
        },
        UpdateStatus::Checking { manual } => FfiUpdateStatusSnapshot {
            kind: FfiUpdateStateKind::Checking,
            manual: *manual,
            info: None,
            pending: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            error_message: None,
        },
        UpdateStatus::Available { info } => FfiUpdateStatusSnapshot {
            kind: FfiUpdateStateKind::Available,
            manual: false,
            info: Some(map_release_info(info)),
            pending: None,
            downloaded_bytes: 0,
            total_bytes: info.size_bytes,
            error_message: None,
        },
        UpdateStatus::Downloading {
            info,
            downloaded_bytes,
            total_bytes,
        } => FfiUpdateStatusSnapshot {
            kind: FfiUpdateStateKind::Downloading,
            manual: false,
            info: Some(map_release_info(info)),
            pending: None,
            downloaded_bytes: *downloaded_bytes,
            total_bytes: *total_bytes,
            error_message: None,
        },
        UpdateStatus::ReadyToInstall { info, pending } => FfiUpdateStatusSnapshot {
            kind: FfiUpdateStateKind::ReadyToInstall,
            manual: false,
            info: Some(map_release_info(info)),
            pending: Some(map_pending_update(pending)),
            downloaded_bytes: pending.size_bytes,
            total_bytes: pending.size_bytes,
            error_message: None,
        },
        UpdateStatus::Failed { manual, message } => FfiUpdateStatusSnapshot {
            kind: FfiUpdateStateKind::Failed,
            manual: *manual,
            info: None,
            pending: None,
            downloaded_bytes: 0,
            total_bytes: 0,
            error_message: Some(message.clone()),
        },
    }
}

#[uniffi::export]
impl FfiBlinkClient {
    pub fn get_update_status(&self) -> FfiUpdateStatusSnapshot {
        map_update_status(&self.inner.get_update_status())
    }

    pub fn get_pending_update(&self) -> Option<FfiPendingUpdate> {
        self.inner.get_pending_update().map(|r| map_pending_update(&r))
    }

    pub fn set_update_manifest_url(&self, url: Option<String>) {
        self.inner.set_update_manifest_url(url);
    }

    pub fn set_update_locale(&self, locale: String) {
        self.inner.set_update_locale(locale);
    }

    pub fn cleanup_updates_on_startup(
        &self,
        current_version: String,
        current_version_code: Option<u32>,
    ) {
        self.inner
            .cleanup_updates_on_startup(&current_version, current_version_code);
    }

    pub fn check_for_updates(
        &self,
        manual: bool,
        current_version: String,
        current_version_code: Option<u32>,
    ) -> Result<(), FfiBlinkError> {
        Ok(self
            .inner
            .check_for_updates(manual, current_version, current_version_code)?)
    }

    pub fn start_update_download(&self) -> Result<(), FfiBlinkError> {
        Ok(self.inner.start_update_download()?)
    }

    pub fn cancel_update_download(&self) {
        self.inner.cancel_update_download();
    }

    pub fn prepare_verified_update_install(
        &self,
        current_version: String,
        current_version_code: Option<u32>,
    ) -> Result<FfiPendingUpdate, FfiBlinkError> {
        let rec = self
            .inner
            .prepare_verified_update_install(&current_version, current_version_code)?;
        Ok(map_pending_update(&rec))
    }

    pub fn record_update_install_error(&self, err: String) {
        self.inner.record_update_install_error(&err);
    }

    pub fn clear_pending_update(&self) {
        self.inner.clear_pending_update();
    }
}
