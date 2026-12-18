//! Application state, deferred UI actions, `BlinkEvent` subscription draining, and formatting helpers.

use crate::icons::BlinkIcon;
use crate::theme::DshAccent;
use blink_core::{
    current_wall_ms, BlinkEvent, BlinkResult, BlobRecord, ClipboardItemRecord, ConversationId,
    ConversationSummary, DeviceId, DeviceInfo, MessageBody, MessageId, MessageView, PlatformOs,
    TotpCodeView,
};
use blink_i18n::{I18n, Locale};
use blink_sdk::{BlinkClient, BlinkConfig, DesktopAdapters, MemoryAdapters, PlatformAdapters};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::TryRecvError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavView {
    Chat,
    Devices,
    Clipboard,
    Totp,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Language,
    Transport,
    Identity,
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

/// Matches `blink_crypto::DEFAULT_CHUNK_SIZE` (512 KiB) for live transfer rate estimates.
pub(crate) const TRANSFER_CHUNK_BYTES: u64 = 512 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct TransferStat {
    pub received_chunks: u32,
    pub total_chunks: u32,
    pub last_chunks: u32,
    pub last_at: std::time::Instant,
    pub bytes_per_sec: Option<f64>,
}

pub(crate) fn update_transfer_stat(
    prev: Option<&TransferStat>,
    received_chunks: u32,
    total_chunks: u32,
    now: std::time::Instant,
) -> TransferStat {
    match prev {
        Some(p) => {
            let dt = now.saturating_duration_since(p.last_at).as_secs_f64();
            if dt >= 0.15 && received_chunks > p.last_chunks {
                let delta_bytes = (received_chunks - p.last_chunks) as u64 * TRANSFER_CHUNK_BYTES;
                let inst = delta_bytes as f64 / dt;
                let smoothed = match p.bytes_per_sec {
                    Some(old) => old * 0.6 + inst * 0.4,
                    None => inst,
                };
                TransferStat {
                    received_chunks,
                    total_chunks,
                    last_chunks: received_chunks,
                    last_at: now,
                    bytes_per_sec: Some(smoothed),
                }
            } else {
                TransferStat {
                    received_chunks,
                    total_chunks,
                    last_chunks: p.last_chunks,
                    last_at: p.last_at,
                    bytes_per_sec: p.bytes_per_sec,
                }
            }
        }
        None => TransferStat {
            received_chunks,
            total_chunks,
            last_chunks: received_chunks,
            last_at: now,
            bytes_per_sec: None,
        },
    }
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
    pub handle_composer_paste: Option<(String, Option<Vec<u8>>)>,
    pub remove_attachment: Option<(ConversationId, usize)>,
    pub forward_clip_text: Option<String>,
    pub copy_text: Option<String>,
    pub recall_msg: Option<MessageId>,
    pub react_msg: Option<(MessageId, String)>,
    pub set_reply: Option<(MessageId, String)>,
    pub open_cmd_palette: bool,
    pub open_new_dialog: bool,
    pub open_invite_dialog: bool,
    pub invite_group_members: Option<(ConversationId, Vec<DeviceId>)>,
    pub set_dark_mode: Option<bool>,
    pub set_accent: Option<DshAccent>,
    pub set_locale: Option<Locale>,
    pub set_auto_sync_clip: Option<bool>,
    pub set_notifications: Option<bool>,
    pub set_close_to_bg: Option<bool>,
    pub set_launch_at_login: Option<bool>,
    pub connect_manual: bool,
    pub clear_toast: bool,
    pub open_path: Option<std::path::PathBuf>,
    pub download_file: Option<(DeviceId, [u8; 32], String, u64, u32, [u8; 32])>,
    pub open_image_preview: Option<ImagePreviewState>,
    pub copy_image_blob: Option<[u8; 32]>,
    pub download_clip_image: Option<(DeviceId, [u8; 32])>,
    pub copy_totp_code: Option<([u8; 16], String)>,
    pub toggle_pin_totp: Option<([u8; 16], bool)>,
    pub open_totp_add: bool,
    pub open_totp_edit: Option<[u8; 16]>,
    pub open_totp_delete: Option<([u8; 16], String)>,
    pub sync_totp_now: bool,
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
    pub auto_sync_clip: bool,
    pub active_conv: Option<ConversationId>,
    pub pending_clip: Option<ConversationId>,
    pub conversations: Vec<ConversationSummary>,
    pub discovered_devices: Vec<DeviceInfo>,
    pub messages: Vec<MessageView>,
    pub blobs: Vec<BlobRecord>,
    pub clipboard_items: Vec<ClipboardItemRecord>,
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
    pub transfer_stats: std::collections::HashMap<[u8; 32], TransferStat>,
    pub active_downloads: std::collections::HashSet<[u8; 32]>,
    pub preview_image: Option<ImagePreviewState>,
    pub preview_zoom: f32,
    pub forward_msg_id: Option<MessageId>,
    pub(crate) prefs_file: Option<std::path::PathBuf>,
    pub notifications_enabled: bool,
    pub close_to_background: bool,
    pub launch_at_login: bool,
    pub drafts: std::collections::HashMap<ConversationId, String>,
    pub(crate) typing_peers:
        std::collections::HashMap<ConversationId, std::collections::HashMap<DeviceId, Instant>>,
    pub(crate) last_typing_sent: Option<(ConversationId, Instant)>,
    pub(crate) window_focused: bool,
    pub(crate) last_badge_count: Option<u32>,
    pub(crate) pending_attention: bool,
    pub(crate) waker_started: bool,
    pub(crate) conv_scroll: std::collections::HashMap<ConversationId, SavedScroll>,
    pub(crate) scroll_to_bottom_conv: Option<ConversationId>,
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
        let mut app = Self {
            device_name_input: client.device_name(),
            client,
            event_rx,
            i18n: I18n::new(prefs.parsed_locale()),
            nav: NavView::Chat,
            drawer_open: true,
            drawer_tab: DrawerTab::Files,
            clip_filter: ClipFilter::All,
            settings_tab: SettingsTab::Appearance,
            dark_mode: prefs.dark_mode,
            accent: prefs.parsed_accent(),
            auto_sync_clip: prefs.auto_sync_clip,
            pending_clip: None,
            active_conv,
            conversations,
            discovered_devices: Vec::new(),
            messages: Vec::new(),
            blobs: Vec::new(),
            clipboard_items: Vec::new(),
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
            transfer_stats: std::collections::HashMap::new(),
            active_downloads: std::collections::HashSet::new(),
            preview_image: None,
            preview_zoom: 1.0,
            forward_msg_id: None,
            prefs_file,
            notifications_enabled: prefs.notifications_enabled,
            close_to_background: cfg!(target_os = "macos") && prefs.close_to_background,
            launch_at_login: prefs.launch_at_login,
            drafts,
            typing_peers: std::collections::HashMap::new(),
            last_typing_sent: None,
            window_focused: true,
            last_badge_count: None,
            pending_attention: false,
            waker_started: false,
            conv_scroll: std::collections::HashMap::new(),
            scroll_to_bottom_conv: None,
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
            #[cfg(test)]
            last_chat_scroll: None,
        };
        app.refresh();
        Ok(app)
    }

    /// Non-blocking drain of `BlinkClient` broadcast events to keep UI synchronized in real time.
    pub fn drain_events(&mut self) -> bool {
        let mut dirty = false;
        let mut need_convs = false;
        let mut need_msgs = false;
        let mut need_devices = false;
        let mut need_blobs = false;
        let mut need_clipboard = false;
        let mut pending_notifs: Vec<(ConversationId, DeviceId, String)> = Vec::new();
        let self_id = self.client.self_device_id();
        loop {
            match self.event_rx.try_recv() {
                Ok(ev) => {
                    dirty = true;
                    match ev {
                        BlinkEvent::DeviceDiscovered(dev) => {
                            need_devices = true;
                            let chat = ConversationId::direct_chat(self_id, dev.device_id);
                            need_convs |= self
                                .conversations
                                .iter()
                                .any(|c| c.conv_id == chat && c.title != dev.nickname);
                        }
                        BlinkEvent::DeviceOffline(_) => {
                            need_devices = true;
                        }
                        BlinkEvent::DeviceRemoved(device_id) => {
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            need_devices = true;
                            need_convs = true;
                        }
                        BlinkEvent::PairingRequested { device_id } => {
                            need_devices = true;
                            self.pairing_target = Some(device_id);
                            self.pairing_pin_display.clear();
                            self.pairing_pin_input.clear();
                            self.toast_msg = Some(format!(
                                "SPAKE2 pairing request from {}",
                                device_id.short_fingerprint()
                            ));
                        }
                        BlinkEvent::PairingFailed { device_id } => {
                            need_devices = true;
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                                self.toast_msg = Some(self.i18n.t("toast-pair-failed"));
                            }
                        }
                        BlinkEvent::SelfUpgradeRequested { device_id } => {
                            need_devices = true;
                            self.incoming_self_upgrade = Some(device_id);
                            self.toast_msg = Some(self.i18n.t("toast-self-upgrade-requested"));
                        }
                        BlinkEvent::SelfUpgradeDeclined { device_id } => {
                            need_devices = true;
                            let mut cleared = false;
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                                cleared = true;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                                cleared = true;
                            }
                            if cleared {
                                self.toast_msg = Some(self.i18n.t("toast-self-upgrade-declined"));
                            }
                        }
                        BlinkEvent::SelfClusterAutoLinked {
                            device_id,
                            device_name,
                            via_device_id: _,
                            via_device_name,
                        } => {
                            need_devices = true;
                            need_convs = true;
                            need_msgs = true;
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                            }
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            self.refresh_totp();
                            self.toast_msg = Some(self.i18n.t_vars(
                                "toast-self-cluster-auto-linked",
                                &[("voucher", &via_device_name), ("device", &device_name)],
                            ));
                        }
                        BlinkEvent::SelfClusterMemberRevoked {
                            device_id,
                            device_name,
                            via_device_id: _,
                            via_device_name,
                        } => {
                            need_devices = true;
                            need_convs = true;
                            need_msgs = true;
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                            }
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            self.toast_msg = Some(self.i18n.t_vars(
                                "toast-self-cluster-revoked",
                                &[("voucher", &via_device_name), ("device", &device_name)],
                            ));
                        }
                        BlinkEvent::DeviceVerified {
                            device_id,
                            trust_level,
                        } => {
                            need_devices = true;
                            need_convs = true;
                            need_msgs = true;
                            let was_upgrade = self.incoming_self_upgrade == Some(device_id)
                                || self.outgoing_self_upgrade == Some(device_id);
                            if self.incoming_self_upgrade == Some(device_id) {
                                self.incoming_self_upgrade = None;
                            }
                            if self.outgoing_self_upgrade == Some(device_id) {
                                self.outgoing_self_upgrade = None;
                            }
                            if trust_level == blink_core::TrustLevel::SelfCluster {
                                self.refresh_totp();
                            }
                            if self.pairing_target == Some(device_id) {
                                self.pairing_target = None;
                                self.pairing_pin_display.clear();
                                self.pairing_pin_input.clear();
                                let target = match trust_level {
                                    blink_core::TrustLevel::SelfCluster => {
                                        self.client.self_conversation_id()
                                    }
                                    _ => ConversationId::direct_chat(self_id, device_id),
                                };
                                self.select_conversation(target);
                                self.nav = NavView::Chat;
                                self.toast_msg = Some(match trust_level {
                                    blink_core::TrustLevel::SelfCluster => {
                                        self.i18n.t("toast-pair-self")
                                    }
                                    _ => self.i18n.t("toast-pair-trusted"),
                                });
                            } else if was_upgrade
                                && trust_level == blink_core::TrustLevel::SelfCluster
                            {
                                self.toast_msg = Some(self.i18n.t("toast-self-upgrade-success"));
                            }
                        }
                        BlinkEvent::ConversationUpdated(_) => {
                            need_convs = true;
                            need_msgs = true;
                        }
                        BlinkEvent::ConversationDeleted(cid) => {
                            self.conv_scroll.remove(&cid);
                            self.pending_attachments.remove(&cid);
                            self.typing_peers.remove(&cid);
                            if self.drafts.remove(&cid).is_some() {
                                self.save_prefs();
                            }
                            if self.scroll_to_bottom_conv == Some(cid) {
                                self.scroll_to_bottom_conv = None;
                            }
                            if self.active_conv == Some(cid) {
                                self.active_conv = None;
                                self.composer_text.clear();
                            }
                            need_convs = true;
                            need_msgs = true;
                        }
                        BlinkEvent::MessageReceived(msg) => {
                            if let Some(peers) = self.typing_peers.get_mut(&msg.conv_id) {
                                peers.remove(&msg.sender_id);
                                if peers.is_empty() {
                                    self.typing_peers.remove(&msg.conv_id);
                                }
                            }
                            need_convs = true;
                            if self.active_conv == Some(msg.conv_id) {
                                need_msgs = true;
                            }
                            if matches!(
                                msg.body,
                                MessageBody::File { .. }
                                    | MessageBody::Image { .. }
                                    | MessageBody::Clipboard { .. }
                            ) {
                                need_blobs = true;
                            }
                            if msg.sender_id != self_id
                                && !matches!(
                                    msg.body,
                                    MessageBody::System { .. } | MessageBody::Recalled
                                )
                            {
                                let viewing = self.window_focused
                                    && self.nav == NavView::Chat
                                    && self.active_conv == Some(msg.conv_id);
                                if !viewing {
                                    if !self.window_focused {
                                        self.pending_attention = true;
                                    }
                                    if self.notifications_enabled && self.prefs_file.is_some() {
                                        pending_notifs.push((
                                            msg.conv_id,
                                            msg.sender_id,
                                            notification_preview(&msg.body),
                                        ));
                                    }
                                }
                            }
                        }
                        BlinkEvent::TypingIndicator {
                            conv_id,
                            sender_id,
                            is_typing,
                        } => {
                            if sender_id != self_id {
                                if is_typing {
                                    self.typing_peers
                                        .entry(conv_id)
                                        .or_default()
                                        .insert(sender_id, Instant::now() + Duration::from_secs(4));
                                } else if let Some(peers) = self.typing_peers.get_mut(&conv_id) {
                                    peers.remove(&sender_id);
                                    if peers.is_empty() {
                                        self.typing_peers.remove(&conv_id);
                                    }
                                }
                            }
                        }
                        BlinkEvent::MessageStateChanged { conv_id, .. }
                        | BlinkEvent::MessageRecalled { conv_id, .. }
                        | BlinkEvent::ReactionUpdated { conv_id, .. } => {
                            need_convs = true;
                            if self.active_conv == Some(conv_id) {
                                need_msgs = true;
                            }
                        }
                        BlinkEvent::ClipboardSynced(_) => {
                            need_clipboard = true;
                        }
                        BlinkEvent::TotpVaultUpdated => {
                            self.refresh_totp();
                        }
                        BlinkEvent::TransferProgress {
                            blake3_hash,
                            received_chunks,
                            total_chunks,
                        } => {
                            if total_chunks > 0 && received_chunks >= total_chunks {
                                self.transfer_stats.remove(&blake3_hash);
                                self.active_downloads.remove(&blake3_hash);
                                if matches!(self.image_cache.get(&blake3_hash), Some(None)) {
                                    self.image_cache.remove(&blake3_hash);
                                }
                                need_msgs = true;
                            } else {
                                let next = update_transfer_stat(
                                    self.transfer_stats.get(&blake3_hash),
                                    received_chunks,
                                    total_chunks,
                                    std::time::Instant::now(),
                                );
                                self.transfer_stats.insert(blake3_hash, next);
                            }
                            need_blobs = true;
                        }
                    }
                }
                Err(TryRecvError::Lagged(_)) => {
                    dirty = true;
                    need_convs = true;
                    need_msgs = true;
                    need_devices = true;
                    need_blobs = true;
                    need_clipboard = true;
                    self.refresh_totp();
                }
                Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            }
        }
        if dirty {
            self.refresh_scoped(
                need_convs,
                need_msgs,
                need_devices,
                need_blobs,
                need_clipboard,
            );
        }
        for (conv_id, sender_id, body) in pending_notifs {
            let muted = self
                .conversations
                .iter()
                .find(|c| c.conv_id == conv_id)
                .map(|c| c.muted)
                .unwrap_or(false);
            if !muted {
                let title = self.notification_title_for(conv_id, sender_id);
                crate::desktop_os::send_os_notification(conv_id, &title, &body);
            }
        }
        dirty
    }

    pub fn refresh(&mut self) {
        self.refresh_scoped(true, true, true, true, true);
        self.refresh_totp();
    }

    pub(crate) fn refresh_totp(&mut self) {
        let now_sec = current_wall_ms() / 1000;
        self.totp_codes = self.client.list_totp_codes(now_sec);
        self.totp_last_tick_sec = now_sec;
    }

    fn refresh_scoped(
        &mut self,
        convs: bool,
        mut msgs: bool,
        devices: bool,
        blobs: bool,
        clipboard: bool,
    ) {
        if convs {
            if let Ok(list) = self.client.list_conversations() {
                self.conversations = list;
            }
            if !self
                .active_conv
                .map(|id| self.conversations.iter().any(|c| c.conv_id == id))
                .unwrap_or(false)
            {
                self.active_conv = self.conversations.first().map(|c| c.conv_id);
                self.composer_text = self
                    .active_conv
                    .and_then(|id| self.drafts.get(&id).cloned())
                    .unwrap_or_default();
                msgs = true;
            }
        }
        if devices {
            self.discovered_devices = self.client.list_discovered_devices();
        }
        if blobs {
            if let Ok(b) = self.client.list_blobs(50) {
                self.blobs = b;
            }
        }
        if clipboard {
            if let Ok(c) = self.client.list_clipboard_items(50) {
                self.clipboard_items = c;
            }
        }
        if msgs {
            if let Some(cid) = self.active_conv {
                if let Ok(list) = self.client.list_messages(cid, None, 200) {
                    self.messages = list;
                }
                if let Ok(mems) = self.client.list_conversation_members(cid) {
                    self.active_members = mems;
                }
            } else {
                self.messages.clear();
                self.active_members.clear();
            }
        }
        if convs || msgs {
            self.palette.message_hits = None;
            self.mark_active_conversation_read();
        }
    }

    pub(crate) fn save_prefs(&self) {
        let prefs = crate::desktop_prefs::DesktopPrefs {
            dark_mode: self.dark_mode,
            accent: self.accent.id().to_string(),
            locale: self.i18n.locale().tag().to_string(),
            auto_sync_clip: self.auto_sync_clip,
            notifications_enabled: self.notifications_enabled,
            close_to_background: self.close_to_background,
            launch_at_login: self.launch_at_login,
            drafts: crate::desktop_prefs::DesktopPrefs::encode_drafts(&self.drafts),
        };
        prefs.save(self.prefs_file.as_deref());
    }

    pub(crate) fn select_conversation(&mut self, conv_id: ConversationId) {
        if self.active_conv == Some(conv_id) {
            return;
        }
        self.sync_active_draft();
        self.stop_typing_if_needed();
        self.active_conv = Some(conv_id);
        self.composer_text = self.drafts.get(&conv_id).cloned().unwrap_or_default();
        self.reply_to = None;
        self.pending_clip = None;
    }

    pub(crate) fn open_conversation_from_notification(&mut self, conv_id: ConversationId) {
        self.nav = NavView::Chat;
        self.preview_image = None;
        self.forward_msg_id = None;
        self.pending_attention = false;
        self.select_conversation(conv_id);
        self.scroll_to_bottom_conv = Some(conv_id);
        self.refresh_scoped(true, true, false, false, false);
        if self.prefs_file.is_some() {
            crate::desktop_os::clear_conversation_notifications(conv_id);
        }
    }

    pub(crate) fn sync_active_draft(&mut self) {
        let Some(cid) = self.active_conv else {
            return;
        };
        let changed = match crate::desktop_prefs::normalize_draft(&self.composer_text) {
            Some(val) => {
                let diff = self.drafts.get(&cid).map(|s| s != &val).unwrap_or(true);
                if diff {
                    self.drafts.insert(cid, val);
                }
                diff
            }
            None => self.drafts.remove(&cid).is_some(),
        };
        if changed {
            self.save_prefs();
        }
    }

    pub(crate) fn notify_typing_activity(&mut self) {
        let Some(cid) = self.active_conv else {
            return;
        };
        if self
            .conversations
            .iter()
            .any(|c| c.conv_id == cid && c.conv_type == blink_core::ConversationType::SelfCluster)
        {
            return;
        }
        if self.composer_text.trim().is_empty() {
            self.stop_typing_if_needed();
            return;
        }
        let now = Instant::now();
        let should_send = match self.last_typing_sent {
            Some((prev, at)) if prev == cid => {
                now.saturating_duration_since(at) >= Duration::from_secs(2)
            }
            _ => true,
        };
        if should_send {
            self.last_typing_sent = Some((cid, now));
            let _ = self.client.send_typing(cid, true);
        }
    }

    pub(crate) fn stop_typing_if_needed(&mut self) {
        if let Some((cid, _)) = self.last_typing_sent.take() {
            let _ = self.client.send_typing(cid, false);
        }
    }

    pub(crate) fn prune_expired_typing(&mut self, now: Instant) -> Option<Duration> {
        let mut earliest: Option<Duration> = None;
        self.typing_peers.retain(|_, peers| {
            peers.retain(|_, deadline| {
                if *deadline <= now {
                    return false;
                }
                let rem = deadline.saturating_duration_since(now);
                earliest = Some(match earliest {
                    Some(cur) => cur.min(rem),
                    None => rem,
                });
                true
            });
            !peers.is_empty()
        });
        earliest
    }

    pub(crate) fn is_conv_typing(&self, conv_id: ConversationId) -> bool {
        self.typing_peers
            .get(&conv_id)
            .is_some_and(|peers| !peers.is_empty())
    }

    pub(crate) fn total_unread_count(&self) -> u32 {
        self.conversations
            .iter()
            .filter(|c| !c.muted)
            .map(|c| c.unread_count)
            .sum()
    }

    pub(crate) fn notification_title_for(
        &self,
        conv_id: ConversationId,
        sender_id: DeviceId,
    ) -> String {
        let sender_name = self
            .discovered_devices
            .iter()
            .find(|d| d.device_id == sender_id)
            .map(|d| d.nickname.clone())
            .unwrap_or_else(|| sender_id.short_fingerprint());
        match self.conversations.iter().find(|c| c.conv_id == conv_id) {
            Some(conv) if conv.conv_type == blink_core::ConversationType::Group => {
                format!("{} · {}", conv.title, sender_name)
            }
            Some(conv) if !conv.title.is_empty() => conv.title.clone(),
            _ => sender_name,
        }
    }

    /// Automatically clears unread badge when the user is viewing the active conversation.
    pub(crate) fn mark_active_conversation_read(&mut self) {
        if !self.window_focused || self.nav != NavView::Chat {
            return;
        }
        let Some(cid) = self.active_conv else {
            return;
        };
        let Some(conv) = self.conversations.iter_mut().find(|c| c.conv_id == cid) else {
            return;
        };
        if conv.unread_count == 0 {
            return;
        }
        let up_to_hlc = self
            .messages
            .last()
            .map(|m| m.hlc_ts)
            .unwrap_or(conv.last_msg_hlc);
        if self.client.mark_read(cid, up_to_hlc).is_ok() {
            conv.unread_count = 0;
            if self.prefs_file.is_some() {
                crate::desktop_os::clear_conversation_notifications(cid);
            }
        }
    }

    /// Spawns a single background listener that wakes `cpui` immediately whenever a `BlinkEvent` arrives.
    pub(crate) fn ensure_event_waker(&mut self, waker: cpui::Waker) {
        if self.waker_started {
            return;
        }
        self.waker_started = true;
        if self.prefs_file.is_some() {
            crate::desktop_os::register_notification_waker(waker.clone());
        }
        let mut rx = self.client.subscribe_channel();
        std::thread::Builder::new()
            .name("blink-ui-waker".into())
            .spawn(move || loop {
                match rx.blocking_recv() {
                    Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        // Coalesce burst events already queued in the channel into a single UI wake.
                        while matches!(rx.try_recv(), Ok(_) | Err(TryRecvError::Lagged(_))) {}
                        waker.wake();
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            })
            .ok();
    }

    pub(crate) fn request_scroll_to_bottom(&mut self, conv_id: ConversationId) {
        self.conv_scroll.insert(conv_id, SavedScroll::Bottom);
        self.scroll_to_bottom_conv = Some(conv_id);
    }

    pub fn send_composer(&mut self) {
        let text = self.composer_text.trim().to_string();
        if let Some(cid) = self.active_conv {
            let mut attachments = self.pending_attachments.remove(&cid).unwrap_or_default();
            if text.is_empty() && attachments.is_empty() {
                return;
            }
            let mut sent = false;
            attachments.retain(|att| {
                let ok = att
                    .path
                    .to_str()
                    .is_some_and(|s| self.client.send_file(cid, s).is_ok());
                sent |= ok;
                !ok
            });
            if sent {
                self.toast_msg = Some(self.i18n.t("toast-file-sent"));
            }
            if !text.is_empty() {
                let reply_id = self.reply_to.as_ref().map(|(id, _)| *id);
                if text == "/clip" {
                    match self.client.push_clipboard(cid) {
                        Ok(_) => {
                            sent = true;
                            self.toast_msg = Some(self.i18n.t("toast-clip-pushed"));
                        }
                        Err(e) => self.toast_msg = Some(format!("Clipboard error: {e}")),
                    }
                } else if self.client.send_text(cid, text, reply_id, vec![]).is_ok() {
                    sent = true;
                }
            }
            if !attachments.is_empty() {
                self.pending_attachments.insert(cid, attachments);
                self.toast_msg = Some(self.i18n.t("toast-attachment-failed"));
            }
            self.composer_text.clear();
            self.reply_to = None;
            self.sync_active_draft();
            self.stop_typing_if_needed();
            if sent {
                self.request_scroll_to_bottom(cid);
            }
            self.refresh();
        }
    }

    pub(crate) fn stage_file(&mut self, path: std::path::PathBuf) {
        let Some(cid) = self.active_conv else { return };
        let Ok(metadata) = path.metadata() else {
            self.toast_msg = Some(self.i18n.t("toast-attachment-unavailable"));
            return;
        };
        if !metadata.is_file() || path.to_str().is_none() {
            self.toast_msg = Some(self.i18n.t("toast-attachment-unavailable"));
            return;
        }
        let attachments = self.pending_attachments.entry(cid).or_default();
        if attachments.iter().any(|a| a.path == path) {
            return;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        let size_bytes = metadata.len();
        let is_image = is_image_extension(&path);
        attachments.push(PendingAttachment {
            path,
            name,
            size_bytes,
            is_image,
        });
    }

    pub(crate) fn stage_pasted_image(&mut self, png_bytes: &[u8]) {
        if png_bytes.is_empty() {
            return;
        }
        let dir = self.client.downloads_dir().join("pasted");
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let name = format!("pasted_{ts}.png");
        let path = dir.join(name);
        if std::fs::write(&path, png_bytes).is_ok() {
            self.stage_file(path);
        }
    }

    pub(crate) fn filtered_conversations(&self) -> Vec<ConversationSummary> {
        let q = self.search_query.trim().to_lowercase();
        self.conversations
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.title.to_lowercase().contains(&q)
                    || c.last_preview
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            })
            .cloned()
            .collect()
    }

    pub(crate) fn copy_preview_image(&mut self, hash: &[u8; 32]) -> BlinkResult<()> {
        // The clipboard adapter accepts PNG, even for JPEG and TIFF attachments.
        let image = self
            .get_or_load_bitmap(hash)
            .as_ref()
            .and_then(cpui::ClipboardImage::from_bitmap)
            .ok_or_else(|| blink_core::BlinkError::Clipboard("image unavailable".into()))?;
        self.client.write_clipboard_image_png(image.png())
    }

    pub(crate) fn get_or_load_bitmap(&mut self, blake3_hash: &[u8; 32]) -> Option<cpui::Bitmap> {
        if let Some(cached) = self.image_cache.get(blake3_hash) {
            return cached.clone();
        }
        let blob = self.client.find_blob(blake3_hash).ok().flatten()?;
        if blob.received_chunks < blob.total_chunks {
            return None;
        }
        let local_path = blob.local_path?;
        let bytes = std::fs::read(&local_path).ok()?;
        let bmp = decode_bitmap_from_bytes(&bytes);
        self.image_cache.insert(*blake3_hash, bmp.clone());
        bmp
    }
}

fn decode_bitmap_from_bytes(bytes: &[u8]) -> Option<cpui::Bitmap> {
    if bytes.is_empty() {
        return None;
    }
    if let Ok(bmp) = cpui::Bitmap::from_png(bytes) {
        return Some(bmp);
    }
    if let Ok(bmp) = cpui::Bitmap::from_jpeg(bytes) {
        return Some(bmp);
    }
    if bytes.starts_with(b"GIF8") {
        if let Some(bmp) = decode_gif_first_frame(bytes) {
            return Some(bmp);
        }
    }
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    cpui::Bitmap::from_rgba(w, h, rgba.into_raw())
}

fn decode_gif_first_frame(bytes: &[u8]) -> Option<cpui::Bitmap> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = opts.read_info(std::io::Cursor::new(bytes)).ok()?;
    let frame = decoder.read_next_frame().ok()??;
    let (w, h) = (frame.width as u32, frame.height as u32);
    if w == 0 || h == 0 {
        return None;
    }
    cpui::Bitmap::from_rgba(w, h, frame.buffer.to_vec())
}

pub(crate) fn fit_image_size(src_w: u32, src_h: u32, max_w: f32, max_h: f32) -> (f32, f32) {
    if src_w == 0 || src_h == 0 {
        return (max_w.min(200.0), max_h.min(150.0));
    }
    let scale = (max_w / src_w as f32).min(max_h / src_h as f32).min(1.0);
    (
        (src_w as f32 * scale).round().max(1.0),
        (src_h as f32 * scale).round().max(1.0),
    )
}

fn notification_preview(body: &MessageBody) -> String {
    match body {
        MessageBody::Text { text, .. } => text.clone(),
        MessageBody::Image { file_name, .. } => format!("[Image] {file_name}"),
        MessageBody::File { file_name, .. } => format!("[File] {file_name}"),
        MessageBody::Clipboard { preview_text, .. } => {
            if preview_text.trim().is_empty() {
                "[Clipboard]".to_string()
            } else {
                preview_text.clone()
            }
        }
        MessageBody::System { detail, .. } => detail.clone(),
        MessageBody::Recalled => String::new(),
    }
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.2} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec.max(0.0))
    }
}

pub(crate) fn file_extension_badge(file_name: &str) -> String {
    let ext = std::path::Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .trim();
    if (1..=4).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        ext.to_ascii_uppercase()
    } else {
        "?".to_string()
    }
}

/// Consecutive messages from the same sender within 5 minutes share one avatar/header group.
pub(crate) const MESSAGE_GROUP_WINDOW_MS: u64 = 5 * 60 * 1000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + (d - 1) as u64;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Returns the system's local UTC offset in seconds (east-positive) at `unix_secs`,
/// accounting for DST at that instant, or `0` (UTC) if unavailable.
pub(crate) fn local_utc_offset_secs(unix_secs: i64) -> i64 {
    #[cfg(any(all(unix, target_pointer_width = "64"), windows))]
    {
        #[repr(C)]
        struct CTm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            // Trailing padding for platform-specific fields (e.g. tm_gmtoff, tm_zone on Unix).
            _pad: [usize; 8],
        }

        let mut out = CTm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            _pad: [0; 8],
        };

        #[cfg(all(unix, target_pointer_width = "64"))]
        let ok = {
            extern "C" {
                fn localtime_r(timep: *const i64, result: *mut CTm) -> *mut CTm;
            }
            // SAFETY: Both pointers are valid and aligned; `CTm` starts with the 9 ISO C `int`
            // fields of `struct tm` and reserves ample trailing padding for Unix extensions.
            unsafe { !localtime_r(&unix_secs, &mut out).is_null() }
        };

        #[cfg(windows)]
        let ok = {
            extern "C" {
                fn _localtime64_s(result: *mut CTm, timep: *const i64) -> i32;
            }
            // SAFETY: Both pointers are valid and aligned; `_localtime64_s` writes ISO C `tm`.
            unsafe { _localtime64_s(&mut out, &unix_secs) == 0 }
        };

        if !ok {
            return 0;
        }
        let year = i64::from(out.tm_year) + 1900;
        let month = i64::from(out.tm_mon) + 1;
        let day = i64::from(out.tm_mday);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return 0;
        }
        let local_days = days_from_civil(year, month, day);
        let local_secs = local_days
            .saturating_mul(86_400)
            .saturating_add(i64::from(out.tm_hour) * 3_600)
            .saturating_add(i64::from(out.tm_min) * 60)
            .saturating_add(i64::from(out.tm_sec.clamp(0, 59)));
        let offset = local_secs.saturating_sub(unix_secs);
        if (-14 * 3_600..=14 * 3_600).contains(&offset) {
            offset
        } else {
            0
        }
    }
    #[cfg(not(any(all(unix, target_pointer_width = "64"), windows)))]
    {
        let _ = unix_secs;
        0
    }
}

#[inline]
fn wall_ms_to_shifted_secs(wall_ms: u64, offset_secs: i64) -> i64 {
    ((wall_ms / 1000) as i64).saturating_add(offset_secs)
}

pub(crate) fn format_hlc_time_with_offset(wall_ms: u64, offset_secs: i64) -> String {
    if wall_ms == 0 {
        return String::new();
    }
    let secs = wall_ms_to_shifted_secs(wall_ms, offset_secs).rem_euclid(86_400);
    let h = secs / 3_600;
    let m = (secs % 3_600) / 60;
    format!("{h:02}:{m:02}")
}

pub(crate) fn format_hlc_time(wall_ms: u64) -> String {
    if wall_ms == 0 {
        return String::new();
    }
    format_hlc_time_with_offset(wall_ms, local_utc_offset_secs((wall_ms / 1000) as i64))
}

pub(crate) fn hlc_day_key_with_offset(wall_ms: u64, offset_secs: i64) -> Option<i64> {
    (wall_ms > 0).then(|| wall_ms_to_shifted_secs(wall_ms, offset_secs).div_euclid(86_400))
}

pub(crate) fn hlc_day_key(wall_ms: u64) -> Option<i64> {
    if wall_ms == 0 {
        return None;
    }
    hlc_day_key_with_offset(wall_ms, local_utc_offset_secs((wall_ms / 1000) as i64))
}

pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + i64::from(m <= 2), m, d)
}

pub(crate) fn current_local_day_and_year() -> (i64, i64) {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let day = hlc_day_key(ms).unwrap_or(0);
    let (year, _, _) = civil_from_days(day);
    (day, year)
}

pub(crate) fn format_hlc_date_with_offset(
    wall_ms: u64,
    offset_secs: i64,
    locale: Locale,
    current_year: i64,
) -> Option<String> {
    let day = hlc_day_key_with_offset(wall_ms, offset_secs)?;
    let (year, month, dom) = civil_from_days(day);
    let text = match locale {
        Locale::ZhCn | Locale::JaJp => {
            if year == current_year {
                format!("{month}月{dom}日")
            } else {
                format!("{year}年{month}月{dom}日")
            }
        }
        Locale::KoKr => {
            if year == current_year {
                format!("{month}월 {dom}일")
            } else {
                format!("{year}년 {month}월 {dom}일")
            }
        }
        Locale::EnUs => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let m_str = MONTHS
                .get((month.saturating_sub(1)) as usize)
                .copied()
                .unwrap_or("");
            if year == current_year {
                format!("{m_str} {dom}")
            } else {
                format!("{m_str} {dom}, {year}")
            }
        }
    };
    Some(text)
}

pub(crate) fn format_hlc_date(wall_ms: u64, locale: Locale, current_year: i64) -> Option<String> {
    if wall_ms == 0 {
        return None;
    }
    format_hlc_date_with_offset(
        wall_ms,
        local_utc_offset_secs((wall_ms / 1000) as i64),
        locale,
        current_year,
    )
}

#[cfg(test)]
pub(crate) fn should_group_messages_with_offset(
    prev_sender: DeviceId,
    prev_wall_ms: u64,
    prev_is_system: bool,
    curr_sender: DeviceId,
    curr_wall_ms: u64,
    curr_is_system: bool,
    offset_secs: i64,
) -> bool {
    if prev_is_system || curr_is_system || prev_sender != curr_sender {
        return false;
    }
    if hlc_day_key_with_offset(prev_wall_ms, offset_secs)
        != hlc_day_key_with_offset(curr_wall_ms, offset_secs)
    {
        return false;
    }
    curr_wall_ms.abs_diff(prev_wall_ms) <= MESSAGE_GROUP_WINDOW_MS
}

pub(crate) fn should_group_messages(
    prev_sender: DeviceId,
    prev_wall_ms: u64,
    prev_is_system: bool,
    curr_sender: DeviceId,
    curr_wall_ms: u64,
    curr_is_system: bool,
) -> bool {
    if prev_is_system || curr_is_system || prev_sender != curr_sender {
        return false;
    }
    if hlc_day_key(prev_wall_ms) != hlc_day_key(curr_wall_ms) {
        return false;
    }
    curr_wall_ms.abs_diff(prev_wall_ms) <= MESSAGE_GROUP_WINDOW_MS
}

/// Returns `(primary_label, optional_code_label)` without repeating the fingerprint when no distinct name exists.
pub(crate) fn format_sender_parts<'a>(
    name: &'a str,
    fingerprint: &'a str,
) -> (&'a str, Option<&'a str>) {
    let trimmed = name.trim();
    let fp = fingerprint.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(fp) {
        (fp, None)
    } else if fp.is_empty() {
        (trimmed, None)
    } else {
        (trimmed, Some(fp))
    }
}

#[allow(dead_code)]
pub(crate) fn file_type_icon(file_name: &str) -> BlinkIcon {
    let path = std::path::Path::new(file_name);
    if is_image_extension(path) {
        return BlinkIcon::Image;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "zip" | "tar" | "gz" | "tgz" | "7z" | "rar" | "bz2" | "xz" | "dmg" => {
            BlinkIcon::FileArchive
        }
        "rs" | "kt" | "java" | "swift" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c"
        | "cpp" | "h" | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "sh" => {
            BlinkIcon::FileCode
        }
        "pdf" | "txt" | "md" | "doc" | "docx" | "rtf" | "csv" | "log" => BlinkIcon::FileText,
        _ => BlinkIcon::File,
    }
}

pub(crate) fn os_icon(os: PlatformOs) -> BlinkIcon {
    match os {
        PlatformOs::MacOs | PlatformOs::Linux => BlinkIcon::Laptop,
        PlatformOs::Windows | PlatformOs::Unknown => BlinkIcon::Monitor,
        PlatformOs::Android | PlatformOs::Ios => BlinkIcon::Smartphone,
    }
}

pub(crate) fn short_initial(title: &str) -> String {
    title
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "B".into())
}

pub(crate) fn is_image_extension(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "svg" | "tiff"
    )
}

/// Reads file paths currently on the OS clipboard (e.g., files copied in Finder / Explorer).
pub(crate) fn read_system_clipboard_files() -> Vec<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let script = "ObjC.import('AppKit'); var pb = $.NSPasteboard.generalPasteboard; var items = pb.pasteboardItems; var out = []; if (items && items.count) { for (var i = 0; i < items.count; i++) { var s = items.objectAtIndex(i).stringForType('public.file-url'); if (s && s.js) { var u = $.NSURL.URLWithString(s); var fp = u ? (u.filePathURL || u) : null; if (fp && fp.path && fp.path.js) out.push(fp.path.js); } } } out.join('\\n');";
        if let Ok(output) = std::process::Command::new("osascript")
            .args(["-l", "JavaScript", "-e", script])
            .output()
        {
            if output.status.success() {
                return String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(std::path::PathBuf::from)
                    .filter(|p| p.is_file())
                    .collect();
            }
        }
        Vec::new()
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-Clipboard -Format FileDropList | ForEach-Object { $_.FullName }",
            ])
            .output()
        {
            if output.status.success() {
                return String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(std::path::PathBuf::from)
                    .filter(|p| p.is_file())
                    .collect();
            }
        }
        Vec::new()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let raw = std::process::Command::new("wl-paste")
            .args(["--type", "text/uri-list"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .or_else(|| {
                std::process::Command::new("xclip")
                    .args(["-selection", "clipboard", "-t", "text/uri-list", "-o"])
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
            });
        let Some(output) = raw else {
            return Vec::new();
        };
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter_map(|l| l.strip_prefix("file://"))
            .map(|p| std::path::PathBuf::from(percent_decode_path(p)))
            .filter(|p| p.is_file())
            .collect()
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn open_in_file_manager(path: &std::path::Path) {
    let target = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    let _ = std::fs::create_dir_all(target);
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(target).spawn();
    #[cfg(target_os = "macos")]
    {
        if path.is_file() {
            let _ = std::process::Command::new("open").args(["-R"]).arg(path).spawn();
        } else {
            let _ = std::process::Command::new("open").arg(target).spawn();
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(target).spawn();
}

#[cfg(test)]
mod preview_tests {
    use super::*;

    #[test]
    fn preview_fits_portrait_panorama_and_small_images() {
        assert_eq!(fit_image_size(712, 468, 280.0, 220.0), (280.0, 184.0));
        assert_eq!(fit_image_size(400, 672, 452.0, 520.0), (310.0, 520.0));
        assert_eq!(fit_image_size(3200, 80, 280.0, 220.0), (280.0, 7.0));
        assert_eq!(fit_image_size(8, 6, 280.0, 220.0), (8.0, 6.0));
    }

    #[test]
    fn preview_rejects_invalid_image_data() {
        assert!(decode_bitmap_from_bytes(&[]).is_none());
        assert!(decode_bitmap_from_bytes(b"not a PNG").is_none());
        assert!(decode_bitmap_from_bytes(b"\x89PNG\r\n\x1a\n").is_none());
    }

    #[test]
    fn jpeg_preview_copies_decoded_pixels_as_png() {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode(&[75; 3 * 8 * 16], 8, 16, image::ExtendedColorType::Rgb8)
            .unwrap();
        assert!(is_image_extension(std::path::Path::new("portrait.JPEG")));
        let bitmap = decode_bitmap_from_bytes(&bytes).unwrap();
        assert_eq!(bitmap.size(), (8, 16));
        let config = BlinkConfig {
            data_dir: ":memory:".into(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let mut app = BlinkApp::initialize(config.clone()).unwrap();
        let adapter = Arc::new(MemoryAdapters::default());
        app.client.shutdown();
        app.client = BlinkClient::start(config, adapter.clone()).unwrap();
        let hash = [42; 32];
        app.image_cache.insert(hash, Some(bitmap.clone()));
        app.copy_preview_image(&hash).unwrap();
        let png = adapter.get_clipboard_image().unwrap();
        let copied = cpui::Bitmap::from_png(&png).unwrap();
        assert_eq!(copied.size(), bitmap.size());
        assert_eq!(copied.rgba(), bitmap.rgba());
        app.client.shutdown();
    }

    #[test]
    fn message_grouping_respects_sender_window_day_and_system() {
        let a = DeviceId::from_slice(&[1; 32]).unwrap();
        let b = DeviceId::from_slice(&[2; 32]).unwrap();
        let base = 1_765_400_000_000u64;
        assert!(should_group_messages_with_offset(
            a,
            base,
            false,
            a,
            base + 60_000,
            false,
            0,
        ));
        assert!(should_group_messages_with_offset(
            a,
            base,
            false,
            a,
            base + MESSAGE_GROUP_WINDOW_MS,
            false,
            0,
        ));
        assert!(!should_group_messages_with_offset(
            a,
            base,
            false,
            a,
            base + MESSAGE_GROUP_WINDOW_MS + 1,
            false,
            0,
        ));
        assert!(!should_group_messages_with_offset(
            a,
            base,
            false,
            b,
            base + 1_000,
            false,
            0,
        ));
        assert!(!should_group_messages_with_offset(
            a,
            base,
            true,
            a,
            base + 1_000,
            false,
            0,
        ));
        assert!(!should_group_messages_with_offset(
            a,
            base,
            false,
            a,
            base + 1_000,
            true,
            0,
        ));
        // Crossing midnight breaks grouping in UTC, while staying grouped at UTC+8 (08:00 local).
        let before_utc_midnight = (base / 86_400_000 + 1) * 86_400_000 - 1_000;
        assert!(!should_group_messages_with_offset(
            a,
            before_utc_midnight,
            false,
            a,
            before_utc_midnight + 2_000,
            false,
            0,
        ));
        assert!(should_group_messages_with_offset(
            a,
            before_utc_midnight,
            false,
            a,
            before_utc_midnight + 2_000,
            false,
            8 * 3_600,
        ));
        // Crossing local midnight at UTC+8 (16:00 UTC) breaks grouping.
        let before_utc8_midnight = before_utc_midnight - 8 * 3_600 * 1_000;
        assert!(!should_group_messages_with_offset(
            a,
            before_utc8_midnight,
            false,
            a,
            before_utc8_midnight + 2_000,
            false,
            8 * 3_600,
        ));
    }

    #[test]
    fn sender_parts_and_date_formatting() {
        assert_eq!(
            format_sender_parts("MacBook Pro", "A1B2-C3D4"),
            ("MacBook Pro", Some("A1B2-C3D4"))
        );
        assert_eq!(format_sender_parts("  ", "A1B2-C3D4"), ("A1B2-C3D4", None));
        assert_eq!(
            format_sender_parts("a1b2-c3d4", "A1B2-C3D4"),
            ("A1B2-C3D4", None)
        );
        assert_eq!(short_initial("macbook"), "M");
        assert_eq!(short_initial("  张三"), "张");
        assert_eq!(civil_from_days(20_432), (2025, 12, 10));
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2025, 12, 10), 20_432);
        assert_eq!(format_hlc_date(0, Locale::ZhCn, 2026), None);
        assert_eq!(format_hlc_time(0), "");
        // 2025-12-10T00:00:00Z across UTC, UTC+8, and UTC-8.
        let dec10_utc_ms = 20_432 * 86_400_000u64;
        assert_eq!(format_hlc_time_with_offset(dec10_utc_ms, 0), "00:00");
        assert_eq!(format_hlc_time_with_offset(dec10_utc_ms, 8 * 3_600), "08:00");
        assert_eq!(format_hlc_time_with_offset(dec10_utc_ms, -8 * 3_600), "16:00");
        assert_eq!(
            format_hlc_date_with_offset(dec10_utc_ms, 0, Locale::ZhCn, 2025),
            Some("12月10日".into())
        );
        assert_eq!(
            format_hlc_date_with_offset(dec10_utc_ms, -8 * 3_600, Locale::ZhCn, 2025),
            Some("12月9日".into())
        );
        // Year rollover: 2025-12-31T20:30:00Z -> 2026-01-01 04:30 at UTC+8.
        let nye_utc_ms = (days_from_civil(2025, 12, 31) as u64) * 86_400_000 + (20 * 3_600 + 30 * 60) * 1_000;
        assert_eq!(format_hlc_time_with_offset(nye_utc_ms, 8 * 3_600), "04:30");
        assert_eq!(
            format_hlc_date_with_offset(nye_utc_ms, 8 * 3_600, Locale::ZhCn, 2025),
            Some("2026年1月1日".into())
        );
        assert_eq!(
            format_hlc_date_with_offset(nye_utc_ms, 8 * 3_600, Locale::EnUs, 2025),
            Some("Jan 1, 2026".into())
        );
        // Smoke check local UTC offset lies within valid IANA bounds.
        let offset = local_utc_offset_secs((dec10_utc_ms / 1_000) as i64);
        assert!((-14 * 3_600..=14 * 3_600).contains(&offset));
        assert_eq!(offset % 900, 0);
        assert_eq!(file_type_icon("archive.zip"), BlinkIcon::FileArchive);
        assert_eq!(file_type_icon("main.rs"), BlinkIcon::FileCode);
        assert_eq!(file_type_icon("report.pdf"), BlinkIcon::FileText);
        assert_eq!(file_type_icon("photo.png"), BlinkIcon::Image);
        assert_eq!(file_extension_badge("Winc-0.3.601.dmg"), "DMG");
        assert_eq!(file_extension_badge("archive.zip"), "ZIP");
        assert_eq!(file_extension_badge("README"), "?");
        assert_eq!(file_extension_badge("file.verylong"), "?");
        assert_eq!(format_speed(500.0), "500 B/s");
        assert_eq!(format_speed(2048.0), "2.0 KB/s");
        assert_eq!(format_speed(17.64 * 1024.0 * 1024.0), "17.64 MB/s");
        let t0 = std::time::Instant::now();
        let s0 = update_transfer_stat(None, 2, 10, t0);
        assert!(s0.bytes_per_sec.is_none());
        let s1 = update_transfer_stat(Some(&s0), 4, 10, t0 + std::time::Duration::from_secs(1));
        assert!((s1.bytes_per_sec.unwrap() - (2 * TRANSFER_CHUNK_BYTES) as f64).abs() < 1.0);
    }

    #[test]
    fn decodes_webp_and_gif_bitmaps() {
        let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([24, 128, 220, 255]));
        let dyn_img = image::DynamicImage::ImageRgba8(img);

        let mut webp_buf = std::io::Cursor::new(Vec::new());
        dyn_img.write_to(&mut webp_buf, image::ImageFormat::WebP).unwrap();
        let webp_bmp = decode_bitmap_from_bytes(&webp_buf.into_inner()).expect("decode webp");
        assert_eq!(webp_bmp.size(), (4, 3));

        let mut gif_buf = Vec::new();
        {
            let palette = [24u8, 128, 220, 0, 0, 0];
            let mut encoder = gif::Encoder::new(&mut gif_buf, 4, 3, &palette).unwrap();
            let frame = gif::Frame::from_indexed_pixels(4, 3, &[0u8; 12], None);
            encoder.write_frame(&frame).unwrap();
        }
        let gif_bmp = decode_bitmap_from_bytes(&gif_buf).expect("decode gif");
        assert_eq!(gif_bmp.size(), (4, 3));
    }
}

pub(crate) fn format_totp_code(code: &str) -> String {
    match code.len() {
        6 => format!("{} {}", &code[..3], &code[3..]),
        8 => format!("{} {}", &code[..4], &code[4..]),
        _ => code.to_string(),
    }
}
