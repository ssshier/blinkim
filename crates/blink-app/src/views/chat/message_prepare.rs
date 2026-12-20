//! Pre-resolves media, blob, file transfer, and clipboard state before entering layout closures.

use super::helpers::{FileDlState, MsgContextExtras};
use crate::state::{
    format_bytes, format_eta, format_speed, is_image_extension, BlinkApp, ImagePreviewState,
};
use std::path::PathBuf;
use blink_core::{ClipboardContentType, DeviceId, MessageBody, MessageView};

pub(super) struct PrepareLabels<'a> {
    pub image_loading: &'a str,
    pub clip_snapshot: &'a str,
}

pub(super) enum PreparedBody {
    BareImage {
        bmp: cpui::Bitmap,
        preview: ImagePreviewState,
    },
    FileCard {
        file_name: String,
        size_label: String,
        dl_state: FileDlState,
        download_args: (DeviceId, [u8; 32], String, u64, u32, [u8; 32]),
    },
    PendingImage {
        label: String,
        clip_download: Option<(DeviceId, [u8; 32])>,
    },
    ClipboardText {
        display: String,
        raw: String,
        is_empty: bool,
        full_blob_hash: Option<[u8; 32]>,
    },
    Recalled,
    Text,
}


impl BlinkApp {
    pub(super) fn prepare_message_body(
        &mut self,
        m: &MessageView,
        labels: &PrepareLabels<'_>,
    ) -> (PreparedBody, MsgContextExtras) {
        let mut ctx_extras = MsgContextExtras::default();
        let prepared = match &m.body {
            MessageBody::File {
                file_name,
                size_bytes,
                blake3_hash,
                total_chunks,
                file_key,
                ..
            } => {
                let blob_info = self.cached_blob(blake3_hash);
                let local_ready = blob_info.as_ref().and_then(|b| {
                    if b.total_chunks > 0 && b.received_chunks >= b.total_chunks {
                        b.local_path.clone().map(PathBuf::from)
                    } else {
                        None
                    }
                });
                let stat = self.transfer_stats.get(blake3_hash).copied();
                let is_active_dl = self.active_downloads.contains(blake3_hash);
                let dl_state = if let Some(lp) = local_ready.clone() {
                    FileDlState::Ready(lp)
                } else if let Some(st) = stat.filter(|s| s.total_chunks > 0) {
                    let received = st.received_chunks.min(st.total_chunks);
                    let pct = ((received as u64 * 100) / st.total_chunks as u64).min(99);
                    let frac = (received as f64 / st.total_chunks as f64).clamp(0.0, 0.99);
                    let recv_bytes =
                        ((*size_bytes as u128 * received as u128) / st.total_chunks as u128)
                            .min(*size_bytes as u128) as u64;
                    let eta_label = st.bytes_per_sec.filter(|&v| v > 1.0).map(|bps| {
                        let rem = size_bytes.saturating_sub(recv_bytes) as f64;
                        format_eta((rem / bps).ceil() as u64)
                    });
                    if is_active_dl {
                        FileDlState::Downloading {
                            pct,
                            frac,
                            recv_label: format_bytes(recv_bytes),
                            speed_label: st.bytes_per_sec.map(format_speed),
                            eta_label,
                        }
                    } else if received > 0 {
                            FileDlState::Paused {
                                pct,
                                frac,
                                recv_label: format_bytes(recv_bytes),
                            }
                        } else {
                            FileDlState::NotDownloaded
                        }
                    } else if let Some(b) = blob_info.as_ref().filter(|b| {
                        b.total_chunks > 0
                            && b.received_chunks > 0
                            && b.received_chunks < b.total_chunks
                    }) {
                        let received = b.received_chunks.min(b.total_chunks);
                        let pct = ((received as u64 * 100) / b.total_chunks as u64).min(99);
                        let frac = (received as f64 / b.total_chunks as f64).clamp(0.0, 0.99);
                        let recv_bytes =
                            ((*size_bytes as u128 * received as u128) / b.total_chunks as u128)
                                .min(*size_bytes as u128) as u64;
                        if is_active_dl {
                            FileDlState::Downloading {
                                pct,
                                frac,
                                recv_label: format_bytes(recv_bytes),
                                speed_label: None,
                                eta_label: None,
                            }
                        } else {
                            FileDlState::Paused {
                                pct,
                                frac,
                                recv_label: format_bytes(recv_bytes),
                            }
                        }
                    } else if is_active_dl {
                        FileDlState::Preparing
                    } else {
                        FileDlState::NotDownloaded
                    };
                    let is_img = is_image_extension(std::path::Path::new(file_name));
                    let decoded = if is_img && local_ready.is_some() {
                        self.get_or_load_bitmap(blake3_hash)
                    } else {
                        None
                    };
                    if let Some(bmp) = decoded {
                        ctx_extras.copy_image = Some(*blake3_hash);
                        ctx_extras.open_path = local_ready.clone();
                        PreparedBody::BareImage {
                            bmp,
                            preview: ImagePreviewState {
                                blake3_hash: *blake3_hash,
                                title: file_name.clone(),
                                local_path: local_ready,
                                is_clipboard_image: false,
                            },
                        }
                    } else {
                        let download_args = (
                            m.sender_id,
                            *blake3_hash,
                            file_name.clone(),
                            *size_bytes,
                            *total_chunks,
                            *file_key,
                        );
                        if let Some(ref lp) = local_ready {
                            ctx_extras.open_path = Some(lp.clone());
                        } else {
                            ctx_extras.download_file = Some(download_args.clone());
                        }
                        PreparedBody::FileCard {
                            file_name: file_name.clone(),
                            size_label: format_bytes(*size_bytes),
                            dl_state,
                            download_args,
                        }
                    }
                }
                MessageBody::Image {
                    blake3_hash,
                    file_name,
                    size_bytes,
                    ..
                } => {
                    let local_ready = self
                        .cached_blob(blake3_hash)
                        .and_then(|b| {
                            if b.total_chunks > 0 && b.received_chunks >= b.total_chunks {
                                b.local_path.map(PathBuf::from)
                            } else {
                                None
                            }
                        });
                    if let Some(bmp) = self.get_or_load_bitmap(blake3_hash) {
                        ctx_extras.copy_image = Some(*blake3_hash);
                        ctx_extras.open_path = local_ready.clone();
                        PreparedBody::BareImage {
                            bmp,
                            preview: ImagePreviewState {
                                blake3_hash: *blake3_hash,
                                title: file_name.clone(),
                                local_path: local_ready,
                                is_clipboard_image: false,
                            },
                        }
                    } else {
                        let label = if *size_bytes > 0 {
                            format!("{} · {}", labels.image_loading, format_bytes(*size_bytes))
                        } else {
                            labels.image_loading.to_string()
                        };
                        PreparedBody::PendingImage {
                            label,
                            clip_download: None,
                        }
                    }
                }
                MessageBody::Clipboard {
                    content_type,
                    preview_text,
                    blake3_hash,
                    blob_hash,
                } => {
                    if *content_type == ClipboardContentType::Image {
                        let target_hash = blob_hash.unwrap_or(*blake3_hash);
                        let local_ready =
                            self.cached_blob(&target_hash).and_then(
                                |b| {
                                    if b.total_chunks > 0
                                        && b.received_chunks >= b.total_chunks
                                    {
                                        b.local_path.map(PathBuf::from)
                                    } else {
                                        None
                                    }
                                },
                            );
                        let decoded = if local_ready.is_some() {
                            self.get_or_load_bitmap(&target_hash)
                        } else {
                            None
                        };
                        if let Some(bmp) = decoded {
                            ctx_extras.copy_image = Some(target_hash);
                            ctx_extras.open_path = local_ready.clone();
                            let trimmed = preview_text.trim();
                            let title = if trimmed.is_empty() {
                                labels.clip_snapshot.to_string()
                            } else {
                                format!("{} · {trimmed}", labels.clip_snapshot)
                            };
                            PreparedBody::BareImage {
                                bmp,
                                preview: ImagePreviewState {
                                    blake3_hash: target_hash,
                                    title,
                                    local_path: local_ready,
                                    is_clipboard_image: true,
                                },
                            }
                        } else {
                            ctx_extras.download_clip_image =
                                Some((m.sender_id, target_hash));
                            PreparedBody::PendingImage {
                                label: labels.image_loading.to_string(),
                                clip_download: Some((m.sender_id, target_hash)),
                            }
                        }
                    } else {
                        let trimmed = preview_text.trim();
                        let is_empty = trimmed.is_empty();
                        PreparedBody::ClipboardText {
                            display: if is_empty {
                                "—".to_string()
                            } else {
                                trimmed.to_string()
                            },
                            raw: preview_text.clone(),
                            is_empty,
                            full_blob_hash: *blob_hash,
                        }
                    }
                }
                MessageBody::Recalled => PreparedBody::Recalled,
                _ => PreparedBody::Text,
            };
        (prepared, ctx_extras)
    }
}
