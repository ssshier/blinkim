//! Quick Drop sending orchestration, pairing QR rendering, and TOTP URI helpers.

use super::{BlinkApp, MAX_LOADED_MESSAGES, MESSAGE_PAGE_SIZE};
use blink_core::DeviceId;
use std::path::PathBuf;

impl BlinkApp {
    pub(crate) fn resolve_quick_drop_target(&mut self, self_id: DeviceId) -> Option<DeviceId> {
        let peers = crate::views::quick_drop::sorted_online_quick_drop_peers(
            &self.discovered_devices,
            self_id,
        );
        if let Some(sel) = self.quick_drop_target {
            if peers.iter().any(|d| d.device_id == sel) {
                return Some(sel);
            }
        }
        let first = peers.first().map(|d| d.device_id);
        self.quick_drop_target = first;
        first
    }

    pub(crate) fn spawn_send_quick_drop(&mut self, target: DeviceId, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let path_strings: Vec<String> = paths
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let client = self.client.clone();
        let tx = self.quick_drop_result_tx.clone();
        let waker = self.ui_waker.clone();
        self.toast_msg = Some(self.i18n.t("qd-sent-toast"));
        std::thread::spawn(move || {
            let res = client
                .send_quick_drop(target, path_strings)
                .map(|_| ())
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    pub(super) fn refresh_scoped(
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
                for rec in &b {
                    self.blob_cache.insert(rec.blake3_hash, Some(rec.clone()));
                }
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
                let want = self
                    .messages
                    .len().clamp(MESSAGE_PAGE_SIZE, MAX_LOADED_MESSAGES);
                if let Ok(mut list) = self.client.list_messages(cid, None, (want + 1) as u32) {
                    if list.len() > want {
                        let extra = list.len() - want;
                        list.drain(0..extra);
                        self.has_more_messages = true;
                    } else {
                        self.has_more_messages = false;
                    }
                    self.messages = list;
                }
                if let Ok(mems) = self.client.list_conversation_members(cid) {
                    self.active_members = mems;
                }
                self.prime_blob_cache_for_messages();
            } else {
                self.messages.clear();
                self.has_more_messages = false;
                self.active_members.clear();
            }
        }
        if convs || msgs {
            self.palette.message_hits = None;
            self.mark_active_conversation_read();
        }
    }

}

impl BlinkApp {
    pub(crate) fn regenerate_pairing_qr(&mut self) {
        match self.client.create_pairing_qr(None, self.pairing_qr_allow_self) {
            Ok(uri) => {
                self.pairing_qr_addr = blink_sdk::PairingQrPayload::parse_uri(&uri)
                    .ok()
                    .map(|p| p.addr);
                self.pairing_qr_bitmap = render_qr_bitmap(&uri, 240);
                self.pairing_qr_uri = Some(uri);
            }
            Err(e) => {
                self.pairing_qr_uri = None;
                self.pairing_qr_addr = None;
                self.pairing_qr_bitmap = None;
                self.toast_msg = Some(e.to_string());
            }
        }
    }

    pub(crate) fn clear_pairing_qr(&mut self) {
        self.client.cancel_pairing_qr();
        self.pairing_qr_uri = None;
        self.pairing_qr_addr = None;
        self.pairing_qr_bitmap = None;
    }
}

pub(crate) fn is_pairing_qr_uri(input: &str) -> bool {
    let trimmed = input.trim();
    trimmed.len() >= 14 && trimmed[..14].eq_ignore_ascii_case("blinkim://pair")
}

pub(crate) fn parse_totp_batch_uris(input: &str) -> (Vec<String>, Vec<String>) {
    let mut migrations = Vec::new();
    let mut uris = Vec::new();
    for token in input.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if lower.starts_with("otpauth-migration://") {
            migrations.push(token.to_string());
        } else if lower.starts_with("otpauth://") {
            uris.push(token.to_string());
        }
    }
    (migrations, uris)
}

pub(crate) fn render_qr_bitmap(data: &str, target_px: u32) -> Option<cpui::Bitmap> {
    let code = qrcode::QrCode::new(data.as_bytes()).ok()?;
    let width = code.width();
    let quiet = 4usize;
    let total_modules = width + quiet * 2;
    let scale = (target_px as usize / total_modules).max(2);
    let img_px = total_modules * scale;
    let mut rgba = vec![255u8; img_px * img_px * 4];
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                let px_x = (x + quiet) * scale;
                let px_y = (y + quiet) * scale;
                for dy in 0..scale {
                    let row_start = ((px_y + dy) * img_px + px_x) * 4;
                    for dx in 0..scale {
                        let idx = row_start + dx * 4;
                        rgba[idx] = 17;
                        rgba[idx + 1] = 24;
                        rgba[idx + 2] = 39;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
    }
    cpui::Bitmap::from_rgba(img_px as u32, img_px as u32, rgba)
}

pub(crate) fn format_totp_code(code: &str) -> String {
    match code.len() {
        6 => format!("{} {}", &code[..3], &code[3..]),
        8 => format!("{} {}", &code[..4], &code[4..]),
        _ => code.to_string(),
    }
}
