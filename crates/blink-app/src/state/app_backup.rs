//! Dialog state and safe engine-reload logic for application-level encrypted backup & restore.

use super::BlinkApp;
use blink_core::{AppBackupSummary, BlinkError, BlinkResult};
use blink_sdk::{
    inspect_app_backup_file, restore_app_backup_replace_identity, BlinkClient, BlinkConfig,
    DesktopAdapters, MemoryAdapters, PlatformAdapters,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) struct AppBackupState {
    pub tab: u8,
    pub passphrase: String,
    pub passphrase_confirm: String,
    pub include_identity: bool,
    pub include_clipboard: bool,
    pub include_blobs: bool,
    pub selected_path: Option<PathBuf>,
    pub summary: Option<AppBackupSummary>,
    pub client_config: Option<BlinkConfig>,
}

impl Default for AppBackupState {
    fn default() -> Self {
        Self {
            tab: 0,
            passphrase: String::new(),
            passphrase_confirm: String::new(),
            include_identity: true,
            include_clipboard: true,
            include_blobs: false,
            selected_path: None,
            summary: None,
            client_config: None,
        }
    }
}

impl AppBackupState {
    pub fn clear_secrets(&mut self) {
        self.passphrase.clear();
        self.passphrase_confirm.clear();
        self.selected_path = None;
        self.summary = None;
    }
}

/// Validates a backup archive and confirms it contains a device identity
/// **before** shutting down the live engine.
pub(crate) fn prevalidate_replace_backup(
    path: &Path,
    passphrase: &str,
    no_identity_err: &str,
) -> BlinkResult<AppBackupSummary> {
    let summary = inspect_app_backup_file(path, passphrase)?;
    if !summary.includes_identity {
        return Err(BlinkError::InvalidArgument(no_identity_err.to_string()));
    }
    Ok(summary)
}

impl BlinkApp {
    fn build_adapters(config: &BlinkConfig) -> Arc<dyn PlatformAdapters> {
        if config.data_dir == ":memory:" {
            Arc::new(MemoryAdapters::default())
        } else {
            Arc::new(DesktopAdapters::new(&config.data_dir))
        }
    }

    fn reload_client(&mut self, config: BlinkConfig) -> BlinkResult<()> {
        let adapters = Self::build_adapters(&config);
        let new_client = BlinkClient::start(config, adapters)?;
        if self.auto_sync_clip {
            new_client.set_auto_clipboard_sync(true);
        }
        new_client.set_update_locale(self.i18n.locale().tag().to_string());
        let new_rx = new_client.subscribe_channel();
        let conversations = new_client.list_conversations()?;
        let active_conv = conversations.first().map(|c| c.conv_id);
        let composer_text = active_conv
            .and_then(|cid| self.drafts.get(&cid).cloned())
            .unwrap_or_default();

        self.device_name_input = new_client.device_name();
        self.client = new_client;
        self.event_rx = new_rx;
        self.conversations = conversations;
        self.active_conv = active_conv;
        self.composer_text = composer_text;
        self.messages.clear();
        self.has_more_messages = false;
        self.blobs.clear();
        self.clipboard_items.clear();
        self.active_members.clear();
        self.discovered_devices.clear();
        self.image_cache.clear();
        self.image_cache_last_used.clear();
        self.image_cache_sizes.clear();
        self.image_cache_bytes = 0;
        self.pending_image_decodes.clear();
        self.preview_bitmap_cache = None;
        self.pending_preview_decode = None;
        self.preview_image = None;
        self.blob_cache.clear();
        self.storage_stats = None;
        self.storage_stats_refreshed_at = None;
        self.active_downloads.clear();
        self.transfer_stats.clear();
        self.typing_peers.clear();
        self.waker_started = false;
        if let Some(waker) = self.ui_waker.clone() {
            self.ensure_event_waker(waker);
        }
        self.refresh_scoped(false, true, true, true, true);
        self.refresh_totp();
        self.refresh_quick_drop();
        Ok(())
    }

    /// Pre-validates archive & identity, shuts down the live client, swaps on-disk
    /// data, and restarts the engine in place. Returns `Ok(true)` if hot-reloaded,
    /// or `Ok(false)` if the user must restart BlinkIM manually.
    pub(crate) fn replace_identity_and_reload(
        &mut self,
        path: &Path,
        passphrase: &str,
    ) -> Result<bool, String> {
        let no_id_err = self.i18n.t("app-backup-err-no-identity");
        prevalidate_replace_backup(path, passphrase, &no_id_err).map_err(|e| e.to_string())?;

        let data_dir = self.client.data_dir();
        let config = self
            .app_backup
            .client_config
            .clone()
            .unwrap_or_else(|| BlinkConfig {
                data_dir: data_dir.to_string_lossy().to_string(),
                ..Default::default()
            });
        let adapters = Self::build_adapters(&config);
        self.client.shutdown();
        if let Err(err) =
            restore_app_backup_replace_identity(&data_dir, path, passphrase, adapters)
        {
            // Attempt to revive the untouched pre-restore client so the app stays usable.
            let _ = self.reload_client(config);
            return Err(err.to_string());
        }
        Ok(self.reload_client(config).is_ok())
    }
}
