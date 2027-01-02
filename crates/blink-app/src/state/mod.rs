//! Application state, deferred UI actions, `BlinkEvent` subscription draining, and formatting helpers.

use crate::theme::DshAccent;
use blink_core::{
    BlinkEvent, BlinkResult, BlobRecord, ClipboardItemRecord, ConversationId,
    ConversationSummary, DeviceId, DeviceInfo, MessageId, MessageView,
    TotpCodeView,
};
use blink_i18n::{I18n, Locale};
use blink_sdk::{BlinkClient, BlinkConfig, DesktopAdapters, MemoryAdapters, PlatformAdapters};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{mpsc as std_mpsc, Arc};
use std::time::{Duration, Instant};


mod app_backup;
mod chat;
mod events;
mod formatters;
mod media;
mod os_helpers;
mod quick_drop_and_qr;
mod transfer;
pub(crate) mod updater;
mod webdav;
#[cfg(test)]
mod tests;

pub(crate) use updater::CURRENT_VERSION;

pub use transfer::TransferStat;
pub(crate) use transfer::update_transfer_stat;
#[cfg(test)]
pub(crate) use transfer::TRANSFER_CHUNK_BYTES;

pub(crate) use formatters::{
    clip_text_stats, current_local_day_and_year, file_extension_badge,
    file_type_icon_kind,
    format_bytes, format_clip_meta, format_eta, format_hlc_date, format_hlc_time,
    format_sender_parts, format_speed, hlc_day_key, is_image_extension, os_icon, short_initial,
    should_group_messages, CLIP_COLLAPSE_CHARS, CLIP_COLLAPSE_LINES,
};
pub use media::decode_thumbnail_for_bench;
pub(crate) use media::fit_image_size;
pub(crate) use os_helpers::{open_external_url, open_in_file_manager, read_system_clipboard_files};
pub(crate) use quick_drop_and_qr::{
    format_totp_code, is_pairing_qr_uri, parse_totp_batch_uris,
};

const MAX_IMAGE_CACHE_BYTES: usize = 128 * 1024 * 1024;
const MAX_IMAGE_CACHE_ENTRIES: usize = 256;
const MAX_IMAGE_DECODE_DIM: u32 = 2048;
const THUMB_MAX_DIM: u32 = 768;
const THUMB_JPEG_QUALITY: u8 = 78;
pub(crate) const MESSAGE_PAGE_SIZE: usize = 100;
const MAX_LOADED_MESSAGES: usize = 2000;
const BLOB_PROGRESS_REFRESH_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavView {
    Chat,
    Devices,
    Clipboard,
    QuickDrop,
    Totp,
    WebDav,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerTab {
    Files,
    Clipboard,
    Security,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipFilter {
    All,
    TextCode,
    Files,
}

impl ClipFilter {
    pub(crate) fn matches(self, content_type: blink_core::ClipboardContentType) -> bool {
        match self {
            ClipFilter::All => true,
            ClipFilter::TextCode => content_type == blink_core::ClipboardContentType::Text,
            ClipFilter::Files => content_type != blink_core::ClipboardContentType::Text,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Transfer,
    Storage,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SavedScroll {
    Bottom,
    Offset(f32),
}

#[derive(Clone, Debug)]
pub struct PendingAttachment {
    pub path: std::path::PathBuf,
    pub name: String,
    pub size_bytes: u64,
    pub is_image: bool,
}

#[derive(Clone, Debug)]
pub struct ImagePreviewState {
    pub blake3_hash: [u8; 32],
    pub title: String,
    pub local_path: Option<std::path::PathBuf>,
    pub is_clipboard_image: bool,
}

pub(crate) type FileDownloadRequest = (DeviceId, [u8; 32], String, u64, u32, [u8; 32]);

#[derive(Clone, Debug)]
pub(crate) struct ComposerPasteAction {
    pub prev_composer: String,
    pub clip_image_png: Option<Vec<u8>>,
    pub clip_plain: Option<String>,
    pub shift_held: bool,
}

#[derive(Default)]
pub(crate) struct UiActions {
    pub select_conv: Option<ConversationId>,
    pub toggle_pin_conv: Option<(ConversationId, bool)>,
    pub delete_conv: Option<ConversationId>,
    pub leave_group: Option<ConversationId>,
    pub rotate_group_key: Option<ConversationId>,
    pub remove_group_member: Option<(ConversationId, DeviceId)>,
    pub open_forward_msg: Option<MessageId>,
    pub open_react_picker: Option<MessageId>,
    pub forward_msg_to: Option<(MessageId, ConversationId)>,
    pub open_peer_chat: Option<DeviceId>,
    pub remove_device: Option<DeviceId>,
    pub start_pair_peer: Option<DeviceId>,
    pub confirm_pair: Option<(DeviceId, bool)>,
    pub cancel_pair: bool,
    pub request_self_upgrade: Option<DeviceId>,
    pub respond_self_upgrade: Option<(DeviceId, bool)>,
    pub cancel_self_upgrade: Option<DeviceId>,
    pub trigger_send: bool,
    pub request_clip_confirmation: bool,
    pub send_clip: Option<ConversationId>,
    pub handle_composer_paste: Option<ComposerPasteAction>,
    pub remove_attachment: Option<(ConversationId, usize)>,
    pub forward_clip_text: Option<(Option<[u8; 32]>, String)>,
    pub copy_text: Option<String>,
    pub copy_clip_blob: Option<([u8; 32], String)>,
    pub sync_keys: bool,
    pub toggle_clip_msg: Option<MessageId>,
    pub toggle_clip_item: Option<[u8; 16]>,
    pub recall_msg: Option<MessageId>,
    pub react_msg: Option<(MessageId, String)>,
    pub set_reply: Option<(MessageId, String)>,
    pub open_cmd_palette: bool,
    pub open_new_dialog: bool,
    pub open_devices_nav: bool,
    pub open_invite_dialog: bool,
    pub invite_group_members: Option<(ConversationId, Vec<DeviceId>)>,
    pub set_dark_mode: Option<bool>,
    pub set_accent: Option<DshAccent>,
    pub set_font_scale: Option<crate::theme::FontScale>,
    pub set_locale: Option<Locale>,
    pub set_auto_sync_clip: Option<bool>,
    pub set_notifications: Option<bool>,
    pub set_close_to_bg: Option<bool>,
    pub set_launch_at_login: Option<bool>,
    pub set_os_share_menu: Option<bool>,
    pub connect_manual: bool,
    pub clear_toast: bool,
    pub open_path: Option<std::path::PathBuf>,
    pub open_url: Option<String>,
    pub download_file: Option<FileDownloadRequest>,
    pub cancel_download: Option<[u8; 32]>,
    pub run_blob_gc: bool,
    pub open_image_preview: Option<ImagePreviewState>,
    pub copy_image_blob: Option<[u8; 32]>,
    pub download_clip_image: Option<(DeviceId, [u8; 32])>,
    pub copy_totp_code: Option<([u8; 16], String)>,
    pub toggle_pin_totp: Option<([u8; 16], bool)>,
    pub open_totp_add: bool,
    pub open_totp_edit: Option<[u8; 16]>,
    pub open_totp_delete: Option<([u8; 16], String)>,
    pub sync_totp_now: bool,
    pub open_pairing_qr: bool,
    pub open_totp_backup: bool,
    pub open_app_backup: bool,
}

pub struct BlinkApp {
    pub client: Arc<BlinkClient>,
    pub(crate) event_rx: tokio::sync::broadcast::Receiver<BlinkEvent>,
    pub i18n: I18n,
    pub nav: NavView,
    pub drawer_open: bool,
    pub drawer_tab: DrawerTab,
    pub clip_filter: ClipFilter,
    pub settings_tab: SettingsTab,
    pub dark_mode: bool,
    pub accent: DshAccent,
    pub font_scale: crate::theme::FontScale,
    pub auto_sync_clip: bool,
    pub active_conv: Option<ConversationId>,
    pub pending_clip: Option<ConversationId>,
    pub conversations: Vec<ConversationSummary>,
    pub discovered_devices: Vec<DeviceInfo>,
    pub messages: Vec<MessageView>,
    pub has_more_messages: bool,
    pub blobs: Vec<BlobRecord>,
    pub clipboard_items: Vec<ClipboardItemRecord>,
    pub expanded_clip_msgs: HashSet<MessageId>,
    pub expanded_clip_items: HashSet<[u8; 16]>,
    pub active_members: Vec<DeviceId>,
    pub composer_text: String,
    pub(crate) pending_attachments: std::collections::HashMap<ConversationId, Vec<PendingAttachment>>,
    pub search_query: String,
    pub clip_search_query: String,
    pub(crate) palette: crate::palette::Palette,
    pub reply_to: Option<(MessageId, String)>,
    pub new_group_title: String,
    pub new_group_selected: std::collections::HashSet<DeviceId>,
    pub invite_group_selected: std::collections::HashSet<DeviceId>,
    pub manual_peer_addr: String,
    pub device_name_input: String,
    pub pairing_target: Option<DeviceId>,
    pub pairing_pin_display: String,
    pub pairing_pin_input: String,
    pub incoming_self_upgrade: Option<DeviceId>,
    pub outgoing_self_upgrade: Option<DeviceId>,
    /// Pending notice. Consume it once so even identical notices restart the timer.
    pub toast_msg: Option<String>,
    pub(crate) active_toast: Option<(String, Instant)>,
    pub image_cache: std::collections::HashMap<[u8; 32], Option<cpui::Bitmap>>,
    pub(crate) image_cache_last_used: HashMap<[u8; 32], u64>,
    pub(crate) image_cache_tick: u64,
    pub(crate) image_cache_sizes: HashMap<[u8; 32], usize>,
    pub(crate) image_cache_bytes: usize,
    pub(crate) pending_image_decodes: HashSet<[u8; 32]>,
    pub(crate) preview_bitmap_cache: Option<([u8; 32], cpui::Bitmap)>,
    pub(crate) pending_preview_decode: Option<[u8; 32]>,
    pub(crate) image_decode_tx: std_mpsc::Sender<([u8; 32], bool, Option<cpui::Bitmap>)>,
    pub(crate) image_decode_rx: std_mpsc::Receiver<([u8; 32], bool, Option<cpui::Bitmap>)>,
    pub(crate) send_result_tx: std_mpsc::Sender<(ConversationId, Result<(), PathBuf>)>,
    pub(crate) send_result_rx: std_mpsc::Receiver<(ConversationId, Result<(), PathBuf>)>,
    pub(crate) blob_cache: HashMap<[u8; 32], Option<BlobRecord>>,
    pub(crate) last_blob_progress_refresh: Option<Instant>,
    pub(crate) storage_stats: Option<blink_core::BlobStorageStats>,
    pub(crate) storage_stats_refreshed_at: Option<Instant>,
    pub transfer_stats: std::collections::HashMap<[u8; 32], TransferStat>,
    pub active_downloads: std::collections::HashSet<[u8; 32]>,
    pub preview_image: Option<ImagePreviewState>,
    pub preview_zoom: f32,
    pub forward_msg_id: Option<MessageId>,
    pub react_picker_msg: Option<MessageId>,
    pub(crate) prefs_file: Option<std::path::PathBuf>,
    pub notifications_enabled: bool,
    pub close_to_background: bool,
    pub launch_at_login: bool,
    pub os_share_menu_installed: bool,
    pub(crate) pending_os_share_paths: Vec<PathBuf>,
    pub(crate) os_share_dialog_requested: bool,
    pub auto_check_updates: bool,
    pub dismissed_update_version: Option<String>,
    pub(crate) updater: updater::DesktopUpdaterState,
    pub(crate) pending_restart_for_update: bool,
    pub drafts: std::collections::HashMap<ConversationId, String>,
    pub(crate) typing_peers:
        std::collections::HashMap<ConversationId, std::collections::HashMap<DeviceId, Instant>>,
    pub(crate) last_typing_sent: Option<(ConversationId, Instant)>,
    pub(crate) window_focused: bool,
    pub(crate) last_badge_count: Option<u32>,
    pub(crate) pending_attention: bool,
    pub(crate) waker_started: bool,
    pub(crate) ui_waker: Option<cpui::Waker>,
    pub(crate) conv_scroll: std::collections::HashMap<ConversationId, SavedScroll>,
    pub(crate) scroll_to_bottom_conv: Option<ConversationId>,
    pub(crate) pending_prepend_anchor: Option<(ConversationId, f32, f32)>,
    pub(crate) last_chat_scroll_metrics: Option<(ConversationId, f32, f32)>,
    pub(crate) chat_away_from_bottom: bool,
    pub(crate) chat_unread_below: u32,
    pub(crate) totp_codes: Vec<TotpCodeView>,
    pub(crate) totp_last_tick_sec: u64,
    pub(crate) totp_search_query: String,
    pub(crate) totp_masked: bool,
    pub(crate) totp_copied_id: Option<([u8; 16], Instant)>,
    pub(crate) totp_edit_id: Option<[u8; 16]>,
    pub(crate) totp_form_issuer: String,
    pub(crate) totp_form_account: String,
    pub(crate) totp_form_secret: String,
    pub(crate) totp_form_note: String,
    pub(crate) totp_form_algorithm: u8,
    pub(crate) totp_form_digits: u8,
    pub(crate) totp_form_period: u32,
    pub(crate) totp_delete_target: Option<([u8; 16], String)>,
    pub(crate) pairing_qr_uri: Option<String>,
    pub(crate) pairing_qr_addr: Option<String>,
    pub(crate) pairing_qr_bitmap: Option<cpui::Bitmap>,
    pub(crate) pairing_qr_allow_self: bool,
    pub(crate) totp_backup_uri_input: String,
    pub(crate) app_backup: app_backup::AppBackupState,
    pub(crate) last_backup_dir: Option<String>,
    pub(crate) quick_drop_target: Option<DeviceId>,
    pub(crate) quick_drop_sessions: Vec<blink_core::QuickDropSessionView>,
    pub(crate) quick_drop_result_tx: std_mpsc::Sender<Result<(), String>>,
    pub(crate) quick_drop_result_rx: std_mpsc::Receiver<Result<(), String>>,
    pub(crate) webdav: webdav::WebDavState,
    #[cfg(test)]
    pub(crate) last_chat_scroll: Option<cpui::ScrollMetrics>,
}

impl BlinkApp {
    pub(crate) fn update_toast(&mut self, now: Instant) -> Option<Duration> {
        if let Some(message) = self.toast_msg.take() {
            self.active_toast = Some((message, now + Duration::from_secs(3)));
        }
        let (_, deadline) = self.active_toast.as_ref()?;
        if *deadline <= now {
            self.active_toast = None;
            return None;
        }
        Some(*deadline - now)
    }

    pub fn initialize(config: BlinkConfig) -> BlinkResult<Self> {
        let is_memory = config.data_dir == ":memory:";
        let prefs_file = crate::desktop_prefs::prefs_path(&config.data_dir);
        let prefs = crate::desktop_prefs::DesktopPrefs::load(prefs_file.as_deref());
        let adapters: Arc<dyn PlatformAdapters> = if is_memory {
            Arc::new(MemoryAdapters::default())
        } else {
            Arc::new(DesktopAdapters::new(&config.data_dir))
        };
        let client_config = config.clone();
        let client = BlinkClient::start(config, adapters)?;
        if prefs.auto_sync_clip {
            client.set_auto_clipboard_sync(true);
        }

        let event_rx = client.subscribe_channel();
        let conversations = client.list_conversations()?;
        let active_conv = conversations.first().map(|c| c.conv_id);
        let drafts = prefs.parsed_drafts();
        let composer_text = active_conv
            .and_then(|cid| drafts.get(&cid).cloned())
            .unwrap_or_default();
        let (image_decode_tx, image_decode_rx) = std_mpsc::channel();
        let (send_result_tx, send_result_rx) = std_mpsc::channel();
        let (quick_drop_result_tx, quick_drop_result_rx) = std_mpsc::channel();
        let mut app = Self {
            device_name_input: client.device_name(),
            client,
            event_rx,
            i18n: I18n::new(prefs.parsed_locale()),
            nav: NavView::Chat,
            drawer_open: false,
            drawer_tab: DrawerTab::Files,
            clip_filter: ClipFilter::All,
            settings_tab: SettingsTab::General,
            dark_mode: prefs.dark_mode,
            accent: prefs.parsed_accent(),
            font_scale: prefs.parsed_font_scale(),
            auto_sync_clip: prefs.auto_sync_clip,
            pending_clip: None,
            active_conv,
            conversations,
            discovered_devices: Vec::new(),
            messages: Vec::new(),
            has_more_messages: false,
            blobs: Vec::new(),
            clipboard_items: Vec::new(),
            expanded_clip_msgs: HashSet::new(),
            expanded_clip_items: HashSet::new(),
            active_members: Vec::new(),
            composer_text,
            pending_attachments: std::collections::HashMap::new(),
            search_query: String::new(),
            clip_search_query: String::new(),
            palette: Default::default(),
            reply_to: None,
            new_group_title: String::new(),
            new_group_selected: std::collections::HashSet::new(),
            invite_group_selected: std::collections::HashSet::new(),
            manual_peer_addr: String::new(),
            pairing_target: None,
            pairing_pin_display: String::new(),
            pairing_pin_input: String::new(),
            incoming_self_upgrade: None,
            outgoing_self_upgrade: None,
            toast_msg: None,
            active_toast: None,
            image_cache: std::collections::HashMap::new(),
            image_cache_last_used: HashMap::new(),
            image_cache_tick: 0,
            image_cache_sizes: HashMap::new(),
            image_cache_bytes: 0,
            pending_image_decodes: HashSet::new(),
            preview_bitmap_cache: None,
            pending_preview_decode: None,
            image_decode_tx,
            image_decode_rx,
            send_result_tx,
            send_result_rx,
            blob_cache: HashMap::new(),
            last_blob_progress_refresh: None,
            storage_stats: None,
            storage_stats_refreshed_at: None,
            transfer_stats: std::collections::HashMap::new(),
            active_downloads: std::collections::HashSet::new(),
            preview_image: None,
            preview_zoom: 1.0,
            forward_msg_id: None,
            react_picker_msg: None,
            prefs_file: prefs_file.clone(),
            notifications_enabled: prefs.notifications_enabled,
            close_to_background: prefs.close_to_background,
            launch_at_login: prefs.launch_at_login,
            os_share_menu_installed: !is_memory && crate::desktop_os::share_menu::is_os_share_menu_installed(),
            pending_os_share_paths: Vec::new(),
            os_share_dialog_requested: false,
            auto_check_updates: prefs.auto_check_updates,
            dismissed_update_version: prefs.dismissed_update_version.clone(),
            updater: updater::DesktopUpdaterState::default(),
            pending_restart_for_update: false,
            drafts,
            typing_peers: std::collections::HashMap::new(),
            last_typing_sent: None,
            window_focused: true,
            last_badge_count: None,
            pending_attention: false,
            waker_started: false,
            ui_waker: None,
            conv_scroll: std::collections::HashMap::new(),
            scroll_to_bottom_conv: None,
            pending_prepend_anchor: None,
            last_chat_scroll_metrics: None,
            chat_away_from_bottom: false,
            chat_unread_below: 0,
            totp_codes: Vec::new(),
            totp_last_tick_sec: 0,
            totp_search_query: String::new(),
            totp_masked: false,
            totp_copied_id: None,
            totp_edit_id: None,
            totp_form_issuer: String::new(),
            totp_form_account: String::new(),
            totp_form_secret: String::new(),
            totp_form_note: String::new(),
            totp_form_algorithm: 0,
            totp_form_digits: 6,
            totp_form_period: 30,
            totp_delete_target: None,
            pairing_qr_uri: None,
            pairing_qr_addr: None,
            pairing_qr_bitmap: None,
            pairing_qr_allow_self: true,
            totp_backup_uri_input: String::new(),
            app_backup: app_backup::AppBackupState {
                client_config: Some(client_config),
                ..app_backup::AppBackupState::default()
            },
            last_backup_dir: prefs.last_backup_dir.clone(),
            quick_drop_target: None,
            quick_drop_sessions: Vec::new(),
            quick_drop_result_tx,
            quick_drop_result_rx,
            webdav: webdav::WebDavState::from_prefs(&prefs.webdav),
            #[cfg(test)]
            last_chat_scroll: None,
        };
        // Conversations were already loaded above; skip duplicating the initial query.
        app.refresh_scoped(false, true, true, true, true);
        app.refresh_totp();
        app.refresh_quick_drop();
        app.init_updater(is_memory);
        if !is_memory && app.webdav.enabled {
            app.start_webdav();
        }
        Ok(app)
    }

}
