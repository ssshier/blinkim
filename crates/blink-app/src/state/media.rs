//! Blob metadata cache, thumbnail generation, and lightbox image preview decoding.

use super::{
    BlinkApp, MAX_IMAGE_CACHE_BYTES, MAX_IMAGE_CACHE_ENTRIES,
    MAX_IMAGE_DECODE_DIM, THUMB_JPEG_QUALITY, THUMB_MAX_DIM,
};
use blink_core::{BlinkResult, BlobRecord, MessageBody};
use std::path::{Path, PathBuf};

impl BlinkApp {
    pub(crate) fn prime_blob_cache_for_messages(&mut self) {
        let mut hashes = Vec::new();
        for m in &self.messages {
            match &m.body {
                MessageBody::File { blake3_hash, .. } | MessageBody::Image { blake3_hash, .. } => {
                    hashes.push(*blake3_hash);
                }
                MessageBody::Clipboard {
                    content_type: blink_core::ClipboardContentType::Image,
                    blake3_hash,
                    blob_hash,
                    ..
                } => {
                    hashes.push(blob_hash.unwrap_or(*blake3_hash));
                }
                _ => {}
            }
        }
        if hashes.is_empty() {
            return;
        }
        hashes.sort_unstable();
        hashes.dedup();
        let found = self.client.find_blobs_batch(&hashes).unwrap_or_default();
        for h in hashes {
            self.blob_cache.insert(h, found.get(&h).cloned());
        }
        if self.blob_cache.len() > 1024 {
            self.blob_cache.clear();
            for (h, rec) in found {
                self.blob_cache.insert(h, Some(rec));
            }
        }
    }

    pub(crate) fn cached_blob(&mut self, blake3_hash: &[u8; 32]) -> Option<BlobRecord> {
        if let Some(cached) = self.blob_cache.get(blake3_hash) {
            return cached.clone();
        }
        let found = self.client.find_blob(blake3_hash).ok().flatten();
        self.blob_cache.insert(*blake3_hash, found.clone());
        found
    }

    pub(crate) fn clear_image_preview(&mut self) {
        self.preview_image = None;
        self.preview_zoom = 1.0;
        self.preview_bitmap_cache = None;
        self.pending_preview_decode = None;
    }

    pub(super) fn thumb_path_for(&self, blake3_hash: &[u8; 32]) -> Option<PathBuf> {
        let data_dir = self.client.data_dir();
        if data_dir == Path::new(":memory:") {
            None
        } else {
            Some(
                data_dir
                    .join("thumbs")
                    .join(format!("{}.jpg", hex_hash(blake3_hash))),
            )
        }
    }

    fn next_cache_tick(&mut self) -> u64 {
        self.image_cache_tick = self.image_cache_tick.wrapping_add(1);
        if self.image_cache_tick == 0 {
            self.image_cache_tick = 1;
        }
        self.image_cache_tick
    }

    pub(super) fn touch_image_cache(&mut self, hash: &[u8; 32]) {
        if self.image_cache.contains_key(hash) {
            let tick = self.next_cache_tick();
            self.image_cache_last_used.insert(*hash, tick);
        }
    }

    pub(super) fn remove_image_cache(&mut self, hash: &[u8; 32]) {
        self.image_cache.remove(hash);
        self.image_cache_last_used.remove(hash);
        if let Some(sz) = self.image_cache_sizes.remove(hash) {
            self.image_cache_bytes = self.image_cache_bytes.saturating_sub(sz);
        }
    }

    pub(super) fn insert_image_cache(&mut self, hash: [u8; 32], bmp: Option<cpui::Bitmap>) {
        self.remove_image_cache(&hash);
        let sz = bmp
            .as_ref()
            .map(|b| {
                let (w, h) = b.size();
                (w as usize).saturating_mul(h as usize).saturating_mul(4)
            })
            .unwrap_or(0);
        let tick = self.next_cache_tick();
        self.image_cache.insert(hash, bmp);
        self.image_cache_last_used.insert(hash, tick);
        self.image_cache_sizes.insert(hash, sz);
        self.image_cache_bytes = self.image_cache_bytes.saturating_add(sz);
        while (self.image_cache_bytes > MAX_IMAGE_CACHE_BYTES
            || self.image_cache.len() > MAX_IMAGE_CACHE_ENTRIES)
            && self.image_cache.len() > 1
        {
            let oldest = self
                .image_cache
                .keys()
                .min_by_key(|k| self.image_cache_last_used.get(*k).copied().unwrap_or(0))
                .copied();
            if let Some(oldest) = oldest {
                self.remove_image_cache(&oldest);
            } else {
                break;
            }
        }
    }

    pub(crate) fn copy_preview_image(&mut self, hash: &[u8; 32]) -> BlinkResult<()> {
        // The clipboard adapter accepts PNG, even for JPEG and TIFF attachments.
        let image = self
            .get_or_load_preview_bitmap_sync(hash)
            .as_ref()
            .and_then(cpui::ClipboardImage::from_bitmap)
            .ok_or_else(|| blink_core::BlinkError::Clipboard("image unavailable".into()))?;
        self.client.write_clipboard_image_png(image.png())
    }

    fn get_or_load_preview_bitmap_sync(&mut self, blake3_hash: &[u8; 32]) -> Option<cpui::Bitmap> {
        if let Some((ref cached_hash, ref bmp)) = self.preview_bitmap_cache {
            if cached_hash == blake3_hash {
                return Some(bmp.clone());
            }
        }
        if let Some(blob) = self.cached_blob(blake3_hash) {
            if blob.total_chunks > 0 && blob.received_chunks >= blob.total_chunks {
                if let Some(local_path) = blob.local_path {
                    if let Some(bmp) = std::fs::read(&local_path)
                        .ok()
                        .and_then(|bytes| decode_bitmap_from_bytes(&bytes))
                    {
                        self.preview_bitmap_cache = Some((*blake3_hash, bmp.clone()));
                        return Some(bmp);
                    }
                }
            }
        }
        self.image_cache.get(blake3_hash).cloned().flatten()
    }

    pub(crate) fn get_or_load_preview_bitmap(
        &mut self,
        blake3_hash: &[u8; 32],
    ) -> Option<cpui::Bitmap> {
        if let Some((ref cached_hash, ref bmp)) = self.preview_bitmap_cache {
            if cached_hash == blake3_hash {
                return Some(bmp.clone());
            }
        }
        let Some(waker) = self.ui_waker.clone() else {
            return self.get_or_load_preview_bitmap_sync(blake3_hash);
        };
        if self.pending_preview_decode != Some(*blake3_hash) {
            if let Some(blob) = self.cached_blob(blake3_hash) {
                if blob.total_chunks > 0 && blob.received_chunks >= blob.total_chunks {
                    if let Some(local_path) = blob.local_path {
                        self.pending_preview_decode = Some(*blake3_hash);
                        let hash = *blake3_hash;
                        let tx = self.image_decode_tx.clone();
                        self.client.spawn_blocking_io(move || {
                            let bmp = std::fs::read(&local_path)
                                .ok()
                                .and_then(|bytes| decode_bitmap_from_bytes(&bytes));
                            let _ = tx.send((hash, true, bmp));
                            waker.wake();
                        });
                    }
                }
            }
        }
        // Display the cached bubble thumbnail while the full-resolution preview decodes.
        self.get_or_load_bitmap(blake3_hash)
    }

    fn get_or_load_bitmap_sync(&mut self, blake3_hash: &[u8; 32]) -> Option<cpui::Bitmap> {
        if let Some(cached) = self.image_cache.get(blake3_hash).cloned() {
            self.touch_image_cache(blake3_hash);
            return cached;
        }
        let blob = self.cached_blob(blake3_hash)?;
        if blob.total_chunks == 0 || blob.received_chunks < blob.total_chunks {
            return None;
        }
        let local_path = blob.local_path?;
        let thumb_path = self.thumb_path_for(blake3_hash);
        let decoded = decode_or_create_thumbnail(Path::new(&local_path), thumb_path.as_deref());
        let bmp = match decoded {
            Some((bmp, wrote_thumb)) => {
                if wrote_thumb {
                    if let Some(tp) = thumb_path.as_deref().and_then(Path::to_str) {
                        let _ = self.client.set_blob_thumb_path(blake3_hash, Some(tp));
                    }
                }
                Some(bmp)
            }
            None => None,
        };
        self.insert_image_cache(*blake3_hash, bmp.clone());
        bmp
    }

    pub(crate) fn get_or_load_bitmap(&mut self, blake3_hash: &[u8; 32]) -> Option<cpui::Bitmap> {
        if let Some(cached) = self.image_cache.get(blake3_hash).cloned() {
            self.touch_image_cache(blake3_hash);
            return cached;
        }
        let Some(waker) = self.ui_waker.clone() else {
            return self.get_or_load_bitmap_sync(blake3_hash);
        };
        let blob = self.cached_blob(blake3_hash)?;
        if blob.total_chunks == 0 || blob.received_chunks < blob.total_chunks {
            return None;
        }
        let local_path = blob.local_path?;
        if !self.pending_image_decodes.insert(*blake3_hash) {
            return None;
        }
        let hash = *blake3_hash;
        let thumb_path = self.thumb_path_for(blake3_hash);
        let client = self.client.clone();
        let tx = self.image_decode_tx.clone();
        self.client.spawn_blocking_io(move || {
            let bmp = match decode_or_create_thumbnail(Path::new(&local_path), thumb_path.as_deref())
            {
                Some((bmp, wrote_thumb)) => {
                    if wrote_thumb {
                        if let Some(tp) = thumb_path.as_deref().and_then(Path::to_str) {
                            let _ = client.set_blob_thumb_path(&hash, Some(tp));
                        }
                    }
                    Some(bmp)
                }
                None => None,
            };
            let _ = tx.send((hash, false, bmp));
            waker.wake();
        });
        None
    }
}

pub(super) fn hex_hash(hash: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in hash {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Public entry point used by `blink-bench` to measure the exact cold/warm desktop thumbnail path.
/// Returns `(width, height, hit_disk_cache)`.
pub fn decode_thumbnail_for_bench(
    src_path: &Path,
    thumb_path: Option<&Path>,
) -> Option<(u32, u32, bool)> {
    let had_thumb = thumb_path.is_some_and(Path::is_file);
    let (bmp, wrote_thumb) = decode_or_create_thumbnail(src_path, thumb_path)?;
    let (w, h) = bmp.size();
    Some((w, h, had_thumb && !wrote_thumb))
}

pub(super) fn decode_or_create_thumbnail(
    src_path: &Path,
    thumb_path: Option<&Path>,
) -> Option<(cpui::Bitmap, bool)> {
    if let Some(tp) = thumb_path {
        if let Ok(thumb_bytes) = std::fs::read(tp) {
            if let Ok(bmp) = cpui::Bitmap::from_jpeg(&thumb_bytes) {
                return Some((bmp, false));
            }
        }
    }
    let bytes = std::fs::read(src_path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let dims = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok());
    if dims.is_some_and(|(w, h)| w <= THUMB_MAX_DIM && h <= THUMB_MAX_DIM) {
        return decode_bitmap_with_max_dim(&bytes, THUMB_MAX_DIM).map(|b| (b, false));
    }
    if bytes.starts_with(b"GIF8") {
        return decode_gif_first_frame(&bytes).map(|b| (b, false));
    }
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let resized = if dyn_img.width() > THUMB_MAX_DIM || dyn_img.height() > THUMB_MAX_DIM {
        dyn_img.thumbnail(THUMB_MAX_DIM, THUMB_MAX_DIM)
    } else {
        dyn_img
    };
    let mut wrote_thumb = false;
    if let Some(tp) = thumb_path {
        if let Some(parent) = tp.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let rgb = resized.to_rgb8();
        let mut jpeg_buf = Vec::new();
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, THUMB_JPEG_QUALITY);
        if encoder.encode_image(&rgb).is_ok() {
            let tmp_path = tp.with_extension("jpg.tmp");
            if std::fs::write(&tmp_path, &jpeg_buf).is_ok()
                && std::fs::rename(&tmp_path, tp).is_ok()
            {
                wrote_thumb = true;
            } else {
                let _ = std::fs::remove_file(&tmp_path);
            }
        }
    }
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    cpui::Bitmap::from_rgba(w, h, rgba.into_raw()).map(|b| (b, wrote_thumb))
}

pub(super) fn decode_bitmap_from_bytes(bytes: &[u8]) -> Option<cpui::Bitmap> {
    decode_bitmap_with_max_dim(bytes, MAX_IMAGE_DECODE_DIM)
}

pub(super) fn decode_bitmap_with_max_dim(bytes: &[u8], max_dim: u32) -> Option<cpui::Bitmap> {
    if bytes.is_empty() {
        return None;
    }
    let is_png = bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    let is_jpeg = bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
    if is_png || is_jpeg {
        let fits_fast = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()
            .and_then(|r| r.into_dimensions().ok())
            .is_some_and(|(w, h)| w <= max_dim && h <= max_dim);
        if fits_fast {
            if is_png {
                if let Ok(bmp) = cpui::Bitmap::from_png(bytes) {
                    return Some(bmp);
                }
            } else if let Ok(bmp) = cpui::Bitmap::from_jpeg(bytes) {
                return Some(bmp);
            }
        }
    }
    if bytes.starts_with(b"GIF8") {
        if let Some(bmp) = decode_gif_first_frame(bytes) {
            return Some(bmp);
        }
    }
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let dyn_img = if dyn_img.width() > max_dim || dyn_img.height() > max_dim {
        dyn_img.thumbnail(max_dim, max_dim)
    } else {
        dyn_img
    };
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    cpui::Bitmap::from_rgba(w, h, rgba.into_raw())
}

pub(super) fn decode_gif_first_frame(bytes: &[u8]) -> Option<cpui::Bitmap> {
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

pub(super) fn notification_preview(body: &MessageBody, i18n: &blink_i18n::I18n) -> String {
    match body {
        MessageBody::Text { text, .. } => text.clone(),
        MessageBody::Image { file_name, .. } => {
            format!("{} {file_name}", i18n.t("notif-preview-image"))
        }
        MessageBody::File { file_name, .. } => {
            format!("{} {file_name}", i18n.t("notif-preview-file"))
        }
        MessageBody::Clipboard { preview_text, .. } => {
            if preview_text.trim().is_empty() {
                i18n.t("notif-preview-clipboard")
            } else {
                preview_text.clone()
            }
        }
        MessageBody::System { detail, .. } => detail.clone(),
        MessageBody::Recalled => String::new(),
    }
}

