//! Cross-platform application auto-update manager shared by Desktop and Android.
//!
//! Coordinates the 6-state machine (`Idle`, `Checking`, `Available`, `Downloading`,
//! `ReadyToInstall`, `Failed`), background manifest checks, streaming downloads,
//! TOCTOU SHA-256 re-verification before install, startup cleanup, and circuit-breaker.

mod http;
mod storage;
#[cfg(test)]
mod tests;

use crate::BlinkClient;
use blink_core::{
    current_wall_ms, is_newer_release, BlinkError, BlinkEvent, BlinkResult, PendingUpdateRecord,
    UpdatePlatform, UpdateReleaseInfo, UpdateStatus, DEFAULT_UPDATE_MANIFEST_URL,
    MAX_UPDATE_INSTALL_ATTEMPTS,
};
use blink_crypto::update_sig::{sha256_file_hex, BUILTIN_TRUSTED_UPDATE_KEYS};
use parking_lot::Mutex;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::broadcast;

pub(crate) struct UpdaterManager {
    data_dir: String,
    events_tx: broadcast::Sender<BlinkEvent>,
    state: Mutex<UpdaterInner>,
    download_cancel: Mutex<Option<Arc<AtomicBool>>>,
    op_active: AtomicBool,
}

struct UpdaterInner {
    status: UpdateStatus,
    manifest_url: String,
    locale: String,
    platform_override: Option<UpdatePlatform>,
    trusted_keys: Vec<(String, [u8; 32])>,
    allow_insecure_http: bool,
}

impl UpdaterManager {
    pub(crate) fn new(data_dir: String, events_tx: broadcast::Sender<BlinkEvent>) -> Self {
        let trusted_keys = BUILTIN_TRUSTED_UPDATE_KEYS
            .iter()
            .map(|(k, v)| ((*k).to_string(), *v))
            .collect();
        Self {
            data_dir,
            events_tx,
            state: Mutex::new(UpdaterInner {
                status: UpdateStatus::Idle,
                manifest_url: DEFAULT_UPDATE_MANIFEST_URL.to_string(),
                locale: "zh-CN".to_string(),
                platform_override: None,
                trusted_keys,
                allow_insecure_http: false,
            }),
            download_cancel: Mutex::new(None),
            op_active: AtomicBool::new(false),
        }
    }

    fn set_status(&self, status: UpdateStatus) {
        self.state.lock().status = status.clone();
        let _ = self.events_tx.send(BlinkEvent::UpdateStatusChanged { status });
    }

    fn effective_platform(&self) -> Option<UpdatePlatform> {
        self.state
            .lock()
            .platform_override
            .or_else(UpdatePlatform::current_host)
    }

    pub(crate) fn status(&self) -> UpdateStatus {
        self.state.lock().status.clone()
    }

    pub(crate) fn pending(&self) -> Option<PendingUpdateRecord> {
        storage::read_pending_from_disk(&self.data_dir)
    }

    pub(crate) fn set_manifest_url(&self, url: Option<String>) {
        let mut inner = self.state.lock();
        inner.manifest_url = url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| DEFAULT_UPDATE_MANIFEST_URL.to_string());
    }

    pub(crate) fn set_locale(&self, locale: String) {
        if !locale.trim().is_empty() {
            self.state.lock().locale = locale;
        }
    }

    #[cfg(test)]
    pub(crate) fn configure_for_tests(
        &self,
        manifest_url: String,
        platform: UpdatePlatform,
        trusted_keys: Vec<(String, [u8; 32])>,
    ) {
        let mut inner = self.state.lock();
        inner.manifest_url = manifest_url;
        inner.platform_override = Some(platform);
        inner.trusted_keys = trusted_keys;
        inner.allow_insecure_http = true;
    }

    pub(crate) fn cleanup_on_startup(
        &self,
        current_version: &str,
        current_version_code: Option<u32>,
    ) {
        let Some(pending_path) = storage::pending_json_path(&self.data_dir) else {
            return;
        };
        if !pending_path.exists() {
            storage::cleanup_unreferenced_files(&self.data_dir, None);
            return;
        }
        let Some(rec) = storage::read_pending_from_disk(&self.data_dir) else {
            storage::remove_pending_and_artifact(&self.data_dir, None);
            storage::cleanup_unreferenced_files(&self.data_dir, None);
            return;
        };
        let artifact = PathBuf::from(&rec.artifact_path);
        let already_applied =
            !is_newer_release(current_version, current_version_code, &rec.version, rec.version_code);
        let exceeded_attempts = rec.attempts >= MAX_UPDATE_INSTALL_ATTEMPTS;
        let missing_artifact = !artifact.is_file();

        if already_applied || exceeded_attempts || missing_artifact {
            storage::remove_pending_and_artifact(&self.data_dir, Some(&rec));
            storage::cleanup_unreferenced_files(&self.data_dir, None);
            if matches!(self.status(), UpdateStatus::ReadyToInstall { .. }) {
                self.set_status(UpdateStatus::Idle);
            }
            return;
        }

        storage::cleanup_unreferenced_files(&self.data_dir, Some(&artifact));
        let info = UpdateReleaseInfo {
            version: rec.version.clone(),
            published_at: String::new(),
            release_notes: String::new(),
            download_url: String::new(),
            sha256_hex: rec.sha256_hex.clone(),
            size_bytes: rec.size_bytes,
            version_code: rec.version_code,
        };
        self.set_status(UpdateStatus::ReadyToInstall { info, pending: rec });
    }

    pub(crate) fn clear_pending(&self) {
        let rec = storage::read_pending_from_disk(&self.data_dir);
        storage::remove_pending_and_artifact(&self.data_dir, rec.as_ref());
        storage::cleanup_unreferenced_files(&self.data_dir, None);
        self.set_status(UpdateStatus::Idle);
    }

    pub(crate) fn record_install_error(&self, err: &str) {
        if let Some(mut rec) = storage::read_pending_from_disk(&self.data_dir) {
            rec.last_error = Some(err.to_string());
            let _ = storage::write_pending_atomic(&self.data_dir, &rec);
        }
    }

    /// Re-verify `pending.json` and the staged artifact's SHA-256 immediately before handing
    /// off to the platform installer (TOCTOU + anti-downgrade + attempts circuit-breaker).
    pub(crate) fn prepare_verified_install(
        &self,
        current_version: &str,
        current_version_code: Option<u32>,
    ) -> BlinkResult<PendingUpdateRecord> {
        let mut rec = storage::read_pending_from_disk(&self.data_dir)
            .ok_or_else(|| BlinkError::NotFound("no pending update available".into()))?;
        if rec.attempts >= MAX_UPDATE_INSTALL_ATTEMPTS {
            storage::remove_pending_and_artifact(&self.data_dir, Some(&rec));
            self.set_status(UpdateStatus::Idle);
            return Err(BlinkError::InvalidArgument(
                "update skipped after repeated install failures".into(),
            ));
        }
        if !is_newer_release(
            current_version,
            current_version_code,
            &rec.version,
            rec.version_code,
        ) {
            storage::remove_pending_and_artifact(&self.data_dir, Some(&rec));
            self.set_status(UpdateStatus::Idle);
            return Err(BlinkError::InvalidArgument(
                "staged update is not newer than current version".into(),
            ));
        }
        let artifact = PathBuf::from(&rec.artifact_path);
        if !artifact.is_file() {
            storage::remove_pending_and_artifact(&self.data_dir, Some(&rec));
            self.set_status(UpdateStatus::Idle);
            return Err(BlinkError::NotFound("staged update file missing".into()));
        }
        let (actual_sha, actual_size) = sha256_file_hex(&artifact)?;
        if actual_size != rec.size_bytes
            || !actual_sha.eq_ignore_ascii_case(&rec.sha256_hex)
        {
            storage::remove_pending_and_artifact(&self.data_dir, Some(&rec));
            self.set_status(UpdateStatus::Failed {
                manual: true,
                message: "staged update failed integrity verification".into(),
            });
            return Err(BlinkError::Crypto(
                "staged update SHA-256 verification failed".into(),
            ));
        }
        rec.attempts = rec.attempts.saturating_add(1);
        storage::write_pending_atomic(&self.data_dir, &rec)?;
        Ok(rec)
    }

    pub(crate) fn cancel_download(&self) {
        if let Some(flag) = self.download_cancel.lock().as_ref() {
            flag.store(true, Ordering::Release);
        }
    }
}

impl BlinkClient {
    pub fn get_update_status(&self) -> UpdateStatus {
        self.updater.status()
    }

    pub fn get_pending_update(&self) -> Option<PendingUpdateRecord> {
        self.updater.pending()
    }

    pub fn set_update_manifest_url(&self, url: Option<String>) {
        self.updater.set_manifest_url(url);
    }

    pub fn set_update_locale(&self, locale: String) {
        self.updater.set_locale(locale);
    }

    pub fn cleanup_updates_on_startup(
        &self,
        current_version: &str,
        current_version_code: Option<u32>,
    ) {
        self.updater
            .cleanup_on_startup(current_version, current_version_code);
    }

    pub fn clear_pending_update(&self) {
        self.updater.clear_pending();
    }

    pub fn record_update_install_error(&self, err: &str) {
        self.updater.record_install_error(err);
    }

    pub fn prepare_verified_update_install(
        &self,
        current_version: &str,
        current_version_code: Option<u32>,
    ) -> BlinkResult<PendingUpdateRecord> {
        self.updater
            .prepare_verified_install(current_version, current_version_code)
    }

    pub fn cancel_update_download(&self) {
        self.updater.cancel_download();
    }

    /// Asynchronously check `latest.json` + `latest.json.sig`.
    /// When `manual == false`, network/offline failures silently settle back to `Idle`.
    pub fn check_for_updates(
        &self,
        manual: bool,
        current_version: String,
        current_version_code: Option<u32>,
    ) -> BlinkResult<()> {
        let Some(platform) = self.updater.effective_platform() else {
            return Ok(());
        };
        if self
            .updater
            .op_active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Ok(());
        }

        let updater = self.updater.clone();
        let (manifest_url, locale, trusted_keys, allow_insecure_http) = {
            let inner = updater.state.lock();
            (
                inner.manifest_url.clone(),
                inner.locale.clone(),
                inner.trusted_keys.clone(),
                inner.allow_insecure_http,
            )
        };
        updater.set_status(UpdateStatus::Checking { manual });

        self.runtime.spawn_blocking(move || {
            let res = http::fetch_signed_manifest(&manifest_url, allow_insecure_http).and_then(
                |(manifest_bytes, sig_text)| {
                    storage::verify_and_extract_release(
                        &manifest_bytes,
                        &sig_text,
                        &trusted_keys,
                        platform,
                        &locale,
                        &current_version,
                        current_version_code,
                        allow_insecure_http,
                    )
                },
            );
            match res {
                Ok(Some(info)) => {
                    if let Some(pending) = storage::read_pending_from_disk(&updater.data_dir) {
                        if pending.version == info.version
                            && pending.sha256_hex.eq_ignore_ascii_case(&info.sha256_hex)
                            && pending.attempts < MAX_UPDATE_INSTALL_ATTEMPTS
                            && Path::new(&pending.artifact_path).is_file()
                        {
                            updater.set_status(UpdateStatus::ReadyToInstall { info, pending });
                            updater.op_active.store(false, Ordering::Release);
                            return;
                        }
                    }
                    updater.set_status(UpdateStatus::Available { info });
                }
                Ok(None) => updater.set_status(UpdateStatus::Idle),
                Err(err) => {
                    if manual {
                        updater.set_status(UpdateStatus::Failed {
                            manual: true,
                            message: err.to_string(),
                        });
                    } else {
                        updater.set_status(UpdateStatus::Idle);
                    }
                }
            }
            updater.op_active.store(false, Ordering::Release);
        });
        Ok(())
    }

    /// Download the currently `Available` update package in the background.
    pub fn start_update_download(&self) -> BlinkResult<()> {
        let Some(platform) = self.updater.effective_platform() else {
            return Err(BlinkError::InvalidArgument(
                "auto-update unsupported on this platform".into(),
            ));
        };
        let Some(updates_dir) = storage::updates_dir(&self.updater.data_dir) else {
            return Err(BlinkError::InvalidArgument(
                "auto-update unavailable in memory mode".into(),
            ));
        };
        let info = match self.updater.status() {
            UpdateStatus::Available { info } => info,
            UpdateStatus::Downloading { .. } | UpdateStatus::ReadyToInstall { .. } => return Ok(()),
            _ => {
                return Err(BlinkError::InvalidArgument(
                    "no available update to download".into(),
                ));
            }
        };
        if self
            .updater
            .op_active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Ok(());
        }

        let updater = self.updater.clone();
        let allow_insecure_http = updater.state.lock().allow_insecure_http;
        let cancel_flag = Arc::new(AtomicBool::new(false));
        *updater.download_cancel.lock() = Some(cancel_flag.clone());

        let file_name =
            storage::sanitize_artifact_filename(&info.version, &info.download_url, platform);
        let part_path = updates_dir.join(format!("{file_name}.part"));
        let final_path = updates_dir.join(&file_name);

        updater.set_status(UpdateStatus::Downloading {
            info: info.clone(),
            downloaded_bytes: 0,
            total_bytes: info.size_bytes,
        });

        self.runtime.spawn_blocking(move || {
            let info_for_progress = info.clone();
            let updater_progress = updater.clone();
            let download_res = http::download_artifact_to_part(
                &info.download_url,
                &part_path,
                info.size_bytes,
                allow_insecure_http,
                &cancel_flag,
                move |downloaded_bytes, total_bytes| {
                    updater_progress.set_status(UpdateStatus::Downloading {
                        info: info_for_progress.clone(),
                        downloaded_bytes,
                        total_bytes,
                    });
                },
            );

            match download_res {
                Ok((sha256_hex, size_bytes)) => {
                    if !sha256_hex.eq_ignore_ascii_case(&info.sha256_hex) {
                        let _ = fs::remove_file(&part_path);
                        updater.set_status(UpdateStatus::Failed {
                            manual: true,
                            message: "update package SHA-256 mismatch".into(),
                        });
                    } else if let Err(e) = fs::rename(&part_path, &final_path) {
                        let _ = fs::remove_file(&part_path);
                        updater.set_status(UpdateStatus::Failed {
                            manual: true,
                            message: format!("failed to stage update: {e}"),
                        });
                    } else {
                        let pending = PendingUpdateRecord {
                            version: info.version.clone(),
                            version_code: info.version_code,
                            platform,
                            artifact_path: final_path.to_string_lossy().to_string(),
                            sha256_hex,
                            size_bytes,
                            attempts: 0,
                            created_at_ms: current_wall_ms(),
                            last_error: None,
                        };
                        match storage::write_pending_atomic(&updater.data_dir, &pending) {
                            Ok(()) => {
                                storage::cleanup_unreferenced_files(
                                    &updater.data_dir,
                                    Some(&final_path),
                                );
                                updater.set_status(UpdateStatus::ReadyToInstall { info, pending });
                            }
                            Err(e) => {
                                let _ = fs::remove_file(&final_path);
                                updater.set_status(UpdateStatus::Failed {
                                    manual: true,
                                    message: e.to_string(),
                                });
                            }
                        }
                    }
                }
                Err(_) if cancel_flag.load(Ordering::Acquire) => {
                    let _ = fs::remove_file(&part_path);
                    updater.set_status(UpdateStatus::Available { info });
                }
                Err(e) => {
                    let _ = fs::remove_file(&part_path);
                    updater.set_status(UpdateStatus::Failed {
                        manual: true,
                        message: e.to_string(),
                    });
                }
            }

            *updater.download_cancel.lock() = None;
            updater.op_active.store(false, Ordering::Release);
        });
        Ok(())
    }
}
