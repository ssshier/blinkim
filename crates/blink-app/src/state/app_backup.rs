//! Dialog state for application-level encrypted backup & restore.

use blink_core::AppBackupSummary;
use std::path::PathBuf;

pub(crate) struct AppBackupState {
    pub tab: u8,
    pub passphrase: String,
    pub passphrase_confirm: String,
    pub include_identity: bool,
    pub include_clipboard: bool,
    pub include_blobs: bool,
    pub selected_path: Option<PathBuf>,
    pub summary: Option<AppBackupSummary>,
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
