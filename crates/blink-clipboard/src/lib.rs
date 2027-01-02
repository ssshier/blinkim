//! `blink-clipboard`: Cross-platform clipboard capture, 16-entry anti-loop ring buffer,
//! and 10 MiB automatic downgrade to on-demand file card.

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod rich_text;

use blink_core::{
    current_wall_ms, ClipboardContentType, ClipboardItemRecord, DeviceId,
    CLIPBOARD_INLINE_LIMIT, CLIPBOARD_PREVIEW_MAX_BYTES,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use blink_core::{BlinkError, BlinkResult};
use parking_lot::Mutex;
use std::collections::VecDeque;
use uuid::Uuid;

pub const RING_BUFFER_CAPACITY: usize = 16;

#[derive(Clone, Debug)]
struct RingEntry {
    blake3_hash: [u8; 32],
    origin_device: DeviceId,
    suppressed: bool,
}

/// Prevents clipboard broadcast storms across synced devices by tracking
/// the latest 16 `(blake3_hash, origin_device_id)` records.
pub struct ClipboardAntiLoopGuard {
    local_device: DeviceId,
    ring: Mutex<VecDeque<RingEntry>>,
}

impl ClipboardAntiLoopGuard {
    pub fn new(local_device: DeviceId) -> Self {
        Self {
            local_device,
            ring: Mutex::new(VecDeque::with_capacity(RING_BUFFER_CAPACITY)),
        }
    }

    /// Record a remote write applied to the local OS clipboard.
    pub fn record_remote_write(&self, hash: [u8; 32], origin_device: DeviceId) {
        self.push_entry(hash, origin_device, false);
    }

    /// Record a local sensitive write (e.g. a copied TOTP code) that must never auto-sync.
    pub fn record_suppressed(&self, hash: [u8; 32]) {
        self.push_entry(hash, self.local_device, true);
    }

    fn push_entry(&self, hash: [u8; 32], origin_device: DeviceId, suppressed: bool) {
        let mut ring = self.ring.lock();
        if ring.len() >= RING_BUFFER_CAPACITY {
            ring.pop_front();
        }
        ring.push_back(RingEntry {
            blake3_hash: hash,
            origin_device,
            suppressed,
        });
    }

    /// Returns `true` if the observed OS clipboard hash came from a remote write
    /// or a suppressed local sensitive copy and must be ignored.
    pub fn should_ignore_local_event(&self, hash: &[u8; 32]) -> bool {
        let ring = self.ring.lock();
        ring.iter()
            .any(|e| &e.blake3_hash == hash && (e.suppressed || e.origin_device != self.local_device))
    }

    pub fn len(&self) -> usize {
        self.ring.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.ring.lock().is_empty()
    }
}

/// Normalized clipboard payload ready for LAN transmission or file downgrade.
#[derive(Clone, Debug)]
pub enum PreparedClipboard {
    Inline {
        record: ClipboardItemRecord,
        bytes: Vec<u8>,
    },
    DowngradedToFileCard {
        blake3_hash: [u8; 32],
        size_bytes: u64,
        suggested_name: String,
    },
}

/// Prepare raw clipboard bytes; payloads exceeding 10 MiB automatically downgrade
/// to an on-demand file card to keep the Message/Clipboard QUIC stream instant.
pub fn prepare_clipboard_payload(
    source_device: DeviceId,
    content_type: ClipboardContentType,
    preview_text: String,
    raw_bytes: Vec<u8>,
) -> PreparedClipboard {
    let hash = *blake3::hash(&raw_bytes).as_bytes();
    let size = raw_bytes.len() as u64;
    if size > CLIPBOARD_INLINE_LIMIT {
        let ext = match content_type {
            ClipboardContentType::Image => "png",
            ClipboardContentType::Text => "txt",
            ClipboardContentType::FileRef => "bin",
        };
        return PreparedClipboard::DowngradedToFileCard {
            blake3_hash: hash,
            size_bytes: size,
            suggested_name: format!("clipboard-{}.{ext}", hex_prefix(&hash)),
        };
    }

    let record = ClipboardItemRecord {
        item_id: *Uuid::now_v7().as_bytes(),
        blake3_hash: hash,
        source_device,
        content_type,
        preview_text,
        blob_hash: if matches!(content_type, ClipboardContentType::Text)
            && size <= CLIPBOARD_PREVIEW_MAX_BYTES as u64
        {
            None
        } else {
            Some(hash)
        },
        created_at: current_wall_ms(),
    };
    PreparedClipboard::Inline {
        record,
        bytes: raw_bytes,
    }
}

fn hex_prefix(hash: &[u8; 32]) -> String {
    let mut s = String::with_capacity(8);
    for b in &hash[..4] {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// Desktop OS clipboard wrapper with graceful fallback in headless environments.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct SystemClipboard;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl SystemClipboard {
    pub fn read_text() -> BlinkResult<String> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| BlinkError::Clipboard(format!("clipboard unavailable: {e}")))?;
        cb.get_text()
            .map_err(|e| BlinkError::Clipboard(format!("read clipboard text failed: {e}")))
    }

    /// Reads optional HTML (or RTF converted to HTML on macOS) from the OS clipboard.
    /// Intended for explicit user paste / clipboard push actions rather than background polling.
    pub fn read_html() -> Option<String> {
        rich_text::read_system_clipboard_html()
    }

    pub fn write_text(text: &str) -> BlinkResult<()> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| BlinkError::Clipboard(format!("clipboard unavailable: {e}")))?;
        cb.set_text(text.to_string())
            .map_err(|e| BlinkError::Clipboard(format!("write clipboard text failed: {e}")))
    }

    /// Fast fingerprint of the current clipboard image using raw RGBA bytes,
    /// avoiding repeated PNG compression during polling.
    pub fn read_image_fingerprint() -> BlinkResult<[u8; 32]> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| BlinkError::Clipboard(format!("clipboard unavailable: {e}")))?;
        let img = cb
            .get_image()
            .map_err(|e| BlinkError::Clipboard(format!("read clipboard image failed: {e}")))?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(&(img.width as u64).to_le_bytes());
        hasher.update(&(img.height as u64).to_le_bytes());
        hasher.update(&img.bytes);
        Ok(*hasher.finalize().as_bytes())
    }

    pub fn read_image_png() -> BlinkResult<Vec<u8>> {
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| BlinkError::Clipboard(format!("clipboard unavailable: {e}")))?;
        let img = cb
            .get_image()
            .map_err(|e| BlinkError::Clipboard(format!("read clipboard image failed: {e}")))?;
        encode_rgba_to_png(img.width as u32, img.height as u32, &img.bytes)
    }

    pub fn write_image_png(png_bytes: &[u8]) -> BlinkResult<()> {
        let (width, height, rgba) = decode_png_to_rgba(png_bytes)?;
        let mut cb = arboard::Clipboard::new()
            .map_err(|e| BlinkError::Clipboard(format!("clipboard unavailable: {e}")))?;
        cb.set_image(arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: std::borrow::Cow::Owned(rgba),
        })
        .map_err(|e| BlinkError::Clipboard(format!("write clipboard image failed: {e}")))
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn encode_rgba_to_png(width: u32, height: u32, rgba: &[u8]) -> BlinkResult<Vec<u8>> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| BlinkError::Clipboard("image dimensions overflow".into()))?;
    if rgba.len() != expected || width == 0 || height == 0 {
        return Err(BlinkError::Clipboard("invalid RGBA image buffer".into()));
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| BlinkError::Clipboard(format!("png header failed: {e}")))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| BlinkError::Clipboard(format!("png encode failed: {e}")))?;
    }
    Ok(out)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn decode_png_to_rgba(png_bytes: &[u8]) -> BlinkResult<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA,
    );
    let mut reader = decoder
        .read_info()
        .map_err(|e| BlinkError::Clipboard(format!("png decode header failed: {e}")))?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| BlinkError::Clipboard("png buffer size overflow".into()))?;
    let mut buf = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| BlinkError::Clipboard(format!("png decode frame failed: {e}")))?;
    let data = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        other => {
            return Err(BlinkError::Clipboard(format!(
                "unsupported png color type: {other:?}"
            )));
        }
    };
    Ok((info.width, info.height, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anti_loop_guard_ignores_remote_writes_and_caps_at_16() {
        let local = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let remote = DeviceId::from_ed25519_pub(&[2u8; 32]);
        let guard = ClipboardAntiLoopGuard::new(local);

        let h0 = *blake3::hash(b"remote-0").as_bytes();
        guard.record_remote_write(h0, remote);
        assert!(guard.should_ignore_local_event(&h0));

        for i in 1..=20u8 {
            let h = *blake3::hash(&[i]).as_bytes();
            guard.record_remote_write(h, remote);
        }
        assert_eq!(guard.len(), RING_BUFFER_CAPACITY);
        assert!(!guard.should_ignore_local_event(&h0));
    }

    #[test]
    fn large_text_clipboard_keeps_blob_hash() {
        let small = vec![b'a'; 128];
        let PreparedClipboard::Inline { record, .. } = prepare_clipboard_payload(
            DeviceId([1u8; 32]),
            ClipboardContentType::Text,
            "small".into(),
            small,
        ) else {
            panic!("expected inline small text");
        };
        assert!(record.blob_hash.is_none());

        let large = vec![b'b'; CLIPBOARD_PREVIEW_MAX_BYTES + 64];
        let PreparedClipboard::Inline { record, .. } = prepare_clipboard_payload(
            DeviceId([1u8; 32]),
            ClipboardContentType::Text,
            "preview".into(),
            large,
        ) else {
            panic!("expected inline large text with blob_hash");
        };
        assert_eq!(record.blob_hash, Some(record.blake3_hash));
    }

    #[test]
    fn large_clipboard_downgrades_to_file_card() {
        let dev = DeviceId::from_ed25519_pub(&[3u8; 32]);
        let big = vec![0xABu8; (CLIPBOARD_INLINE_LIMIT as usize) + 1];
        let res = prepare_clipboard_payload(dev, ClipboardContentType::Image, "[Image]".into(), big);
        assert!(matches!(res, PreparedClipboard::DowngradedToFileCard { .. }));
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[test]
    fn png_rgba_roundtrip() {
        let rgba = vec![
            255, 0, 0, 255, // red
            0, 255, 0, 255, // green
            0, 0, 255, 128, // semi-transparent blue
            255, 255, 255, 255, // white
        ];
        let png = encode_rgba_to_png(2, 2, &rgba).unwrap();
        let (w, h, decoded) = decode_png_to_rgba(&png).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(decoded, rgba);
    }
}
