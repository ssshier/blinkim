//! Desktop auto-update state, lifecycle hooks, and graceful install handoff.

use super::BlinkApp;
use crate::desktop_os;
use crate::desktop_os::updater::{can_self_install, launch_platform_update, InstallLaunchOutcome};
use blink_core::UpdateStatus;

pub(crate) const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
pub(crate) struct DesktopUpdaterState {
    pub status: UpdateStatus,
    pub manual_check_pending: bool,
    pub up_to_date_checked: bool,
    pub dialog_open_requested: bool,
    pub dialog_close_requested: bool,
    pub ready_prompted_version: Option<String>,
    pub install_handed_off: bool,
}

/// Parses concise in-app release notes into clean display lines, stripping bullet markers
/// and any stray Markdown heading lines (`#`, `###`) so dialogs never show raw Markdown tokens.
pub(crate) fn release_note_lines(raw: &str) -> Vec<&str> {
    raw.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let item = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .or_else(|| trimmed.strip_prefix("• "))
                .unwrap_or(trimmed)
                .trim();
            if item.is_empty() {
                None
            } else {
                Some(item)
            }
        })
        .collect()
}

impl BlinkApp {
    pub(crate) fn init_updater(&mut self, is_memory: bool) {
        if let Some(url) = std::env::var("BLINK_UPDATE_MANIFEST_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                option_env!("BLINK_UPDATE_MANIFEST_URL")
                    .map(str::to_string)
                    .filter(|s| !s.trim().is_empty())
            })
        {
            self.client.set_update_manifest_url(Some(url));
        }
        self.client
            .set_update_locale(self.i18n.locale().tag().to_string());
        self.client
            .cleanup_updates_on_startup(CURRENT_VERSION, None);
        self.updater.status = self.client.get_update_status();
        if let UpdateStatus::ReadyToInstall { ref info, .. } = self.updater.status {
            if self.dismissed_update_version.as_deref() != Some(info.version.as_str()) {
                self.updater.ready_prompted_version = Some(info.version.clone());
                self.updater.dialog_open_requested = true;
            }
        }
        if self.auto_check_updates
            && !is_memory
            && !matches!(self.updater.status, UpdateStatus::ReadyToInstall { .. })
        {
            let _ = self
                .client
                .check_for_updates(false, CURRENT_VERSION.to_string(), None);
        }
    }

    pub(crate) fn handle_update_status_changed(&mut self, status: UpdateStatus) {
        let prev = std::mem::replace(&mut self.updater.status, status.clone());
        let was_manual = self.updater.manual_check_pending
            || matches!(prev, UpdateStatus::Checking { manual: true });
        match status {
            UpdateStatus::Checking { manual } => {
                self.updater.manual_check_pending = manual;
                if manual {
                    self.updater.up_to_date_checked = false;
                }
            }
            UpdateStatus::Idle => {
                self.updater.manual_check_pending = false;
                self.updater.dialog_open_requested = false;
                if was_manual {
                    self.updater.up_to_date_checked = true;
                    self.toast_msg = Some(self.i18n.t("update-status-up-to-date"));
                }
            }
            UpdateStatus::Available { info } => {
                self.updater.manual_check_pending = false;
                self.updater.up_to_date_checked = false;
                let not_dismissed =
                    self.dismissed_update_version.as_deref() != Some(info.version.as_str());
                if was_manual || (not_dismissed && !matches!(prev, UpdateStatus::Available { .. })) {
                    self.updater.dialog_open_requested = true;
                }
            }
            UpdateStatus::Downloading { .. } => {
                self.updater.manual_check_pending = false;
                self.updater.up_to_date_checked = false;
            }
            UpdateStatus::ReadyToInstall { info, .. } => {
                self.updater.manual_check_pending = false;
                self.updater.up_to_date_checked = false;
                let newly_ready =
                    self.updater.ready_prompted_version.as_deref() != Some(info.version.as_str());
                if newly_ready {
                    self.updater.ready_prompted_version = Some(info.version);
                    self.updater.dialog_open_requested = true;
                }
            }
            UpdateStatus::Failed { manual, message } => {
                self.updater.manual_check_pending = false;
                self.updater.up_to_date_checked = false;
                if manual {
                    self.toast_msg = Some(
                        self.i18n
                            .t_vars("update-status-failed", &[("err", message.as_str())]),
                    );
                }
            }
        }
    }

    pub(crate) fn open_update_dialog(&mut self) {
        self.updater.dialog_open_requested = true;
    }

    pub(crate) fn has_update_attention_dot(&self) -> bool {
        matches!(
            self.updater.status,
            UpdateStatus::Available { .. } | UpdateStatus::ReadyToInstall { .. }
        )
    }

    pub(crate) fn update_attention_version(&self) -> Option<&str> {
        match &self.updater.status {
            UpdateStatus::Available { info } | UpdateStatus::ReadyToInstall { info, .. } => {
                Some(info.version.as_str())
            }
            _ => None,
        }
    }

    pub(crate) fn trigger_manual_update_check(&mut self) {
        self.updater.manual_check_pending = true;
        self.updater.up_to_date_checked = false;
        if let Err(err) = self
            .client
            .check_for_updates(true, CURRENT_VERSION.to_string(), None)
        {
            self.updater.manual_check_pending = false;
            let msg = err.to_string();
            self.toast_msg = Some(self.i18n.t_vars("update-status-failed", &[("err", &msg)]));
        }
    }

    pub(crate) fn trigger_update_download(&mut self) {
        if let Err(err) = self.client.start_update_download() {
            let msg = err.to_string();
            self.toast_msg = Some(self.i18n.t_vars("update-status-failed", &[("err", &msg)]));
        }
    }

    pub(crate) fn trigger_cancel_update_download(&mut self) {
        self.client.cancel_update_download();
    }

    pub(crate) fn dismiss_update_for_later(&mut self) {
        let is_ready = matches!(self.updater.status, UpdateStatus::ReadyToInstall { .. });
        if let Some(ver) = self.update_attention_version().map(str::to_string) {
            self.dismissed_update_version = Some(ver);
            self.save_prefs();
        }
        self.updater.dialog_close_requested = true;
        if is_ready {
            self.toast_msg = Some(self.i18n.t("update-later-toast"));
        }
    }

    pub(crate) fn handle_update_dialog_dismissed(&mut self) {
        if let UpdateStatus::Available { ref info } = self.updater.status {
            if self.dismissed_update_version.as_deref() != Some(info.version.as_str()) {
                self.dismissed_update_version = Some(info.version.clone());
                self.save_prefs();
            }
        }
    }

    pub(crate) fn trigger_restart_to_update(&mut self) {
        if self.updater.install_handed_off {
            return;
        }
        let rec = match self
            .client
            .prepare_verified_update_install(CURRENT_VERSION, None)
        {
            Ok(rec) => rec,
            Err(err) => {
                let msg = err.to_string();
                self.updater.status = self.client.get_update_status();
                self.toast_msg = Some(self.i18n.t_vars("update-status-failed", &[("err", &msg)]));
                return;
            }
        };

        if !can_self_install() {
            match launch_platform_update(&rec, true) {
                Ok(InstallLaunchOutcome::FallbackOpenFolder(dir)) => {
                    let dir_str = dir.to_string_lossy().into_owned();
                    self.toast_msg = Some(
                        self.i18n
                            .t_vars("update-toast-manual-install", &[("dir", dir_str.as_str())]),
                    );
                }
                Ok(InstallLaunchOutcome::HandedOff) => {
                    self.updater.install_handed_off = true;
                    self.pending_restart_for_update = true;
                }
                Err(err) => {
                    self.client.record_update_install_error(&err);
                    self.toast_msg =
                        Some(self.i18n.t_vars("update-status-failed", &[("err", &err)]));
                }
            }
            return;
        }

        if let Some(mut srv) = self.webdav.server.take() {
            srv.stop();
        }
        self.client.shutdown();
        desktop_os::shutdown_tray();

        match launch_platform_update(&rec, true) {
            Ok(InstallLaunchOutcome::HandedOff) => {
                self.updater.install_handed_off = true;
                self.pending_restart_for_update = true;
                if let Some(waker) = &self.ui_waker {
                    waker.wake();
                }
            }
            Ok(InstallLaunchOutcome::FallbackOpenFolder(dir)) => {
                let dir_str = dir.to_string_lossy().into_owned();
                self.toast_msg = Some(
                    self.i18n
                        .t_vars("update-toast-manual-install", &[("dir", dir_str.as_str())]),
                );
            }
            Err(err) => {
                self.client.record_update_install_error(&err);
                self.toast_msg = Some(self.i18n.t_vars("update-status-failed", &[("err", &err)]));
            }
        }
    }

    /// On normal application quit, silently hands off a staged update when `attempts == 0`.
    pub(crate) fn apply_pending_update_on_exit(&mut self) {
        if self.updater.install_handed_off || !can_self_install() {
            return;
        }
        let Some(pending) = self.client.get_pending_update() else {
            return;
        };
        if pending.attempts != 0 {
            return;
        }
        let Ok(rec) = self
            .client
            .prepare_verified_update_install(CURRENT_VERSION, None)
        else {
            return;
        };
        if let Some(mut srv) = self.webdav.server.take() {
            srv.stop();
        }
        self.client.shutdown();
        desktop_os::shutdown_tray();
        match launch_platform_update(&rec, false) {
            Ok(InstallLaunchOutcome::HandedOff) => {
                self.updater.install_handed_off = true;
            }
            Ok(InstallLaunchOutcome::FallbackOpenFolder(_)) => {}
            Err(err) => {
                self.client.record_update_install_error(&err);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blink_core::{PendingUpdateRecord, UpdatePlatform, UpdateReleaseInfo};
    use blink_sdk::BlinkConfig;

    fn test_app() -> BlinkApp {
        BlinkApp::initialize(BlinkConfig {
            data_dir: ":memory:".to_string(),
            device_name: "UpdaterTest".to_string(),
            listen_port: 0,
            enable_lan_discovery: false,
            ..Default::default()
        })
        .expect("init memory BlinkApp")
    }

    fn sample_info() -> UpdateReleaseInfo {
        UpdateReleaseInfo {
            version: "0.9.0".to_string(),
            published_at: "2026-12-30T00:00:00Z".to_string(),
            release_notes: "Faster LAN transfers".to_string(),
            download_url: "https://example.invalid/blink.zip".to_string(),
            sha256_hex: "a".repeat(64),
            size_bytes: 1024,
            version_code: None,
        }
    }

    #[test]
    fn status_transitions_raise_expected_toasts_and_dot() {
        let mut app = test_app();
        assert!(!app.has_update_attention_dot());

        app.handle_update_status_changed(UpdateStatus::Checking { manual: true });
        app.handle_update_status_changed(UpdateStatus::Idle);
        assert!(app.updater.up_to_date_checked);
        assert_eq!(
            app.toast_msg.as_deref(),
            Some(app.i18n.t("update-status-up-to-date").as_str())
        );

        app.toast_msg = None;
        app.handle_update_status_changed(UpdateStatus::Failed {
            manual: true,
            message: "offline".to_string(),
        });
        assert!(app.toast_msg.as_deref().unwrap_or("").contains("offline"));

        app.handle_update_status_changed(UpdateStatus::Available {
            info: sample_info(),
        });
        assert!(app.has_update_attention_dot());
        assert_eq!(app.update_attention_version(), Some("0.9.0"));
        assert!(app.updater.dialog_open_requested);

        app.updater.dialog_open_requested = false;
        app.dismiss_update_for_later();
        assert_eq!(app.dismissed_update_version.as_deref(), Some("0.9.0"));
        assert!(app.updater.dialog_close_requested);

        // Same version on next background check should not auto-pop again.
        app.updater.dialog_open_requested = false;
        app.handle_update_status_changed(UpdateStatus::Idle);
        app.handle_update_status_changed(UpdateStatus::Available {
            info: sample_info(),
        });
        assert!(!app.updater.dialog_open_requested);

        // Newer version auto-pops once.
        let mut newer = sample_info();
        newer.version = "0.9.1".to_string();
        app.handle_update_status_changed(UpdateStatus::Idle);
        app.handle_update_status_changed(UpdateStatus::Available { info: newer });
        assert!(app.updater.dialog_open_requested);

        let info = sample_info();
        let pending = PendingUpdateRecord {
            version: info.version.clone(),
            version_code: None,
            platform: UpdatePlatform::MacosArm64,
            artifact_path: "/tmp/nonexistent.zip".to_string(),
            sha256_hex: info.sha256_hex.clone(),
            size_bytes: info.size_bytes,
            attempts: 0,
            created_at_ms: 0,
            last_error: None,
        };
        app.updater.dialog_open_requested = false;
        app.handle_update_status_changed(UpdateStatus::ReadyToInstall { info, pending });
        assert!(app.has_update_attention_dot());
        assert!(app.updater.dialog_open_requested);

        let notes = release_note_lines("### Features\n- First fix\n• Second item\n");
        assert_eq!(notes, vec!["First fix", "Second item"]);
        app.client.shutdown();
    }
}
