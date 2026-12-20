use crate::enums::FfiBlinkError;
use crate::records::{
    FfiBlobGcReport, FfiBlobRecord, FfiBlobStorageStats, FfiClipboardItemRecord,
    FfiConversationSummary, FfiDeviceInfo, FfiImageAttachment, FfiMessageView,
    FfiQuickDropFileMeta, FfiQuickDropSessionView, FfiTotpCodeView, FfiTotpImportReport,
    FfiTotpParsedPreview,
};
use blink_core::{
    BlobGcReport, BlobRecord, BlobStorageStats, ClipboardContentType, ClipboardItemRecord,
    ConversationId, ConversationSummary, DeviceId, DeviceInfo, MessageBody, MessageView,
    QuickDropFileMeta, QuickDropSessionView, TotpCodeView, TotpImportReport, TotpParsedPreview,
};
use blink_sdk::BlinkClient;
use std::collections::HashMap;

pub(crate) fn parse_id_16(bytes: &[u8], label: &str) -> Result<[u8; 16], FfiBlinkError> {
    bytes.try_into().map_err(|_| FfiBlinkError::InvalidInput {
        reason: format!("invalid {label} length"),
    })
}

pub(crate) fn parse_hash_32(bytes: Vec<u8>, label: &str) -> Result<[u8; 32], FfiBlinkError> {
    bytes.try_into().map_err(|_| FfiBlinkError::InvalidInput {
        reason: format!("{label} must be 32 bytes"),
    })
}

pub(crate) fn map_totp_import_report(r: TotpImportReport) -> FfiTotpImportReport {
    FfiTotpImportReport {
        imported: r.imported,
        skipped_duplicates: r.skipped_duplicates,
        skipped_invalid: r.skipped_invalid,
        has_identity: r.has_identity,
    }
}

pub(crate) fn map_totp_code(v: TotpCodeView) -> FfiTotpCodeView {
    FfiTotpCodeView {
        id: v.id.to_vec(),
        issuer: v.issuer,
        account: v.account,
        note: v.note,
        algorithm: v.algorithm.into(),
        digits: v.digits,
        period: v.period,
        pinned: v.pinned,
        sort_order: v.sort_order,
        code: v.code,
        next_code: v.next_code,
        remaining_secs: v.remaining_secs,
    }
}

pub(crate) fn map_totp_preview(p: TotpParsedPreview) -> FfiTotpParsedPreview {
    FfiTotpParsedPreview {
        issuer: p.issuer,
        account: p.account,
        algorithm: p.algorithm.into(),
        digits: p.digits,
        period: p.period,
        current_code: p.current_code,
        remaining_secs: p.remaining_secs,
        duplicate_entry_id: p.duplicate_entry_id.map(|id| id.to_vec()),
        duplicate_label: p.duplicate_label,
    }
}

pub(crate) fn map_quick_drop_file(f: &QuickDropFileMeta) -> FfiQuickDropFileMeta {
    FfiQuickDropFileMeta {
        transfer_id: f.transfer_id.to_vec(),
        relative_path: f.relative_path.clone(),
        size_bytes: f.size_bytes,
        mime_type: f.mime_type.clone(),
        total_chunks: f.total_chunks,
        blake3_verified: f.blake3_verified,
    }
}

pub(crate) fn map_quick_drop_session(s: &QuickDropSessionView) -> FfiQuickDropSessionView {
    FfiQuickDropSessionView {
        session_id: s.session_id.to_vec(),
        peer_id: s.peer_id.as_bytes().to_vec(),
        peer_name: s.peer_name.clone(),
        peer_trust: s.peer_trust.into(),
        direction: s.direction.into(),
        status: s.status.into(),
        files: s.files.iter().map(map_quick_drop_file).collect(),
        total_bytes: s.total_bytes,
        transferred_bytes: s.transferred_bytes,
        completed_files: s.completed_files,
        save_dir: s.save_dir.clone(),
        saved_paths: s.saved_paths.clone(),
        error: s.error.clone(),
        created_at_ms: s.created_at_ms,
        updated_at_ms: s.updated_at_ms,
    }
}

pub(crate) fn map_device(d: &DeviceInfo, local: DeviceId) -> FfiDeviceInfo {
    FfiDeviceInfo {
        device_id: d.device_id.as_bytes().to_vec(),
        direct_chat_id: ConversationId::direct_chat(local, d.device_id)
            .as_bytes()
            .to_vec(),
        short_fingerprint: d.device_id.short_fingerprint(),
        nickname: d.nickname.clone(),
        trust_level: d.trust_level.into(),
        os_name: d.os.as_str().to_string(),
        last_ip: d.last_ip.clone(),
        port: d.port,
        online: d.online,
    }
}

pub(crate) fn map_conv(c: &ConversationSummary) -> FfiConversationSummary {
    FfiConversationSummary {
        conv_id: c.conv_id.as_bytes().to_vec(),
        conv_type: c.conv_type.into(),
        title: c.title.clone(),
        current_epoch: c.current_epoch,
        pinned: c.pinned,
        unread_count: c.unread_count,
        last_msg_hlc: c.last_msg_hlc.as_u64(),
        last_preview: c.last_preview.clone(),
    }
}

pub(crate) fn image_source(body: &MessageBody) -> Option<(&[u8; 32], &str)> {
    match body {
        MessageBody::Image {
            blake3_hash,
            file_name,
            ..
        } => Some((blake3_hash, file_name)),
        MessageBody::File {
            blake3_hash,
            file_name,
            mime_type,
            ..
        } => {
            let extension = std::path::Path::new(file_name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            (mime_type.starts_with("image/")
                || matches!(
                    extension.as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "heif" | "avif"
                ))
            .then_some((blake3_hash, file_name))
        }
        MessageBody::Clipboard {
            content_type: ClipboardContentType::Image,
            blake3_hash,
            blob_hash,
            ..
        } => Some((blob_hash.as_ref().unwrap_or(blake3_hash), "clipboard.png")),
        _ => None,
    }
}

pub(crate) fn map_msg(m: &MessageView, client: &BlinkClient) -> FfiMessageView {
    let mut hashes = Vec::new();
    collect_msg_blob_hashes(&m.body, &mut hashes);
    let blobs = if hashes.is_empty() {
        HashMap::new()
    } else {
        client
            .find_blobs_batch(&hashes)
            .unwrap_or_default()
            .into_iter()
            .map(|(h, b)| (h, map_blob(&b)))
            .collect()
    };
    map_msg_with_blobs(m, &blobs)
}

pub(crate) fn collect_msg_blob_hashes(body: &MessageBody, out: &mut Vec<[u8; 32]>) {
    match body {
        MessageBody::File { blake3_hash, .. } | MessageBody::Image { blake3_hash, .. } => {
            out.push(*blake3_hash);
        }
        _ => {}
    }
    if let Some((hash, _)) = image_source(body) {
        out.push(*hash);
    }
}

pub(crate) fn map_msg_with_blobs(
    m: &MessageView,
    blobs: &HashMap<[u8; 32], FfiBlobRecord>,
) -> FfiMessageView {
    let file = match &m.body {
        MessageBody::File {
            blake3_hash,
            file_name,
            size_bytes,
            ..
        }
        | MessageBody::Image {
            blake3_hash,
            file_name,
            size_bytes,
            ..
        } => {
            let mut record = blobs.get(blake3_hash).cloned().unwrap_or_else(|| FfiBlobRecord {
                blake3_hash: blake3_hash.to_vec(),
                file_name: file_name.clone(),
                size_bytes: *size_bytes,
                mime_type: "application/octet-stream".into(),
                local_path: None,
                received_chunks: 0,
                total_chunks: 0,
            });
            record.file_name = file_name.clone();
            record.size_bytes = *size_bytes;
            Some(record)
        }
        _ => None,
    };
    let reactions_summary = m
        .reactions
        .iter()
        .map(|(emoji, users)| format!("{emoji} {}", users.len()))
        .collect();
    FfiMessageView {
        msg_id: m.msg_id.as_bytes().to_vec(),
        conv_id: m.conv_id.as_bytes().to_vec(),
        sender_id: m.sender_id.as_bytes().to_vec(),
        sender_fingerprint: m.sender_id.short_fingerprint(),
        hlc_ts: m.hlc_ts.as_u64(),
        msg_type: m.msg_type.into(),
        reply_to_id: m.reply_to_id.map(|r| r.as_bytes().to_vec()),
        plain_text: m.body.plain_text(),
        state: m.state.into(),
        is_recalled: matches!(m.body, MessageBody::Recalled),
        reactions_summary,
        image: image_source(&m.body).map(|(hash, name)| FfiImageAttachment {
            blake3_hash: hash.to_vec(),
            file_name: name.to_owned(),
            local_path: match &file {
                Some(blob) => blob.local_path.clone(),
                None => blobs.get(hash).and_then(|b| b.local_path.clone()),
            },
        }),
        file,
    }
}

pub(crate) fn map_blob_stats(s: BlobStorageStats) -> FfiBlobStorageStats {
    FfiBlobStorageStats {
        total_blobs: s.total_blobs,
        managed_blobs: s.managed_blobs,
        managed_bytes: s.managed_bytes,
        external_blobs: s.external_blobs,
        external_bytes: s.external_bytes,
        orphan_managed_blobs: s.orphan_managed_blobs,
        orphan_managed_bytes: s.orphan_managed_bytes,
    }
}

pub(crate) fn map_blob_gc_report(r: BlobGcReport) -> FfiBlobGcReport {
    FfiBlobGcReport {
        removed_orphan_blobs: r.removed_orphan_blobs,
        evicted_quota_blobs: r.evicted_quota_blobs,
        removed_part_files: r.removed_part_files,
        removed_thumb_files: r.removed_thumb_files,
        freed_bytes: r.freed_bytes,
    }
}

pub(crate) fn map_blob(b: &BlobRecord) -> FfiBlobRecord {
    FfiBlobRecord {
        blake3_hash: b.blake3_hash.to_vec(),
        file_name: b.file_name.clone(),
        size_bytes: b.size_bytes,
        mime_type: b.mime_type.clone(),
        local_path: b.local_path.clone().filter(|path| {
            b.total_chunks > 0
                && b.received_chunks >= b.total_chunks
                && std::fs::metadata(path)
                    .is_ok_and(|m| m.is_file() && (b.size_bytes == 0 || m.len() == b.size_bytes))
        }),
        received_chunks: b.received_chunks,
        total_chunks: b.total_chunks,
    }
}

pub(crate) fn map_clip(c: &ClipboardItemRecord) -> FfiClipboardItemRecord {
    FfiClipboardItemRecord {
        item_id: c.item_id.to_vec(),
        blake3_hash: c.blake3_hash.to_vec(),
        source_device: c.source_device.as_bytes().to_vec(),
        source_fingerprint: c.source_device.short_fingerprint(),
        content_type: c.content_type.into(),
        preview_text: c.preview_text.clone(),
        created_at: c.created_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{
        FfiQuickDropReceivePolicy, FfiTotpAlgorithm, FfiTrustLevel,
    };
    use blink_core::{BlinkError, QuickDropReceivePolicy, TotpAlgorithm, TrustLevel};

    #[test]
    fn only_complete_local_files_are_available_to_export() {
        let path = std::env::current_exe().unwrap();
        let mut blob = BlobRecord {
            blake3_hash: [7; 32],
            file_name: "report.pdf".into(),
            size_bytes: path.metadata().unwrap().len(),
            mime_type: "application/pdf".into(),
            local_path: Some(path.to_string_lossy().into_owned()),
            received_chunks: 1,
            total_chunks: 2,
        };
        assert!(map_blob(&blob).local_path.is_none());
        blob.received_chunks = 2;
        assert_eq!(map_blob(&blob).local_path, blob.local_path);
        blob.size_bytes += 1;
        assert!(map_blob(&blob).local_path.is_none());
        blob.local_path = None;
        assert!(map_blob(&blob).local_path.is_none());
    }

    fn file(name: &str, mime: &str, value: u8) -> MessageBody {
        MessageBody::File {
            file_name: name.into(),
            mime_type: mime.into(),
            size_bytes: 32,
            blake3_hash: [value; 32],
            total_chunks: 1,
            file_key: [0; 32],
        }
    }

    #[test]
    fn identifies_image_attachments_by_type_and_content_hash() {
        for value in [1, 2] {
            let photo = file("photo.JPEG", "application/octet-stream", value);
            assert_eq!(image_source(&photo), Some((&[value; 32], "photo.JPEG")));
        }
        assert!(image_source(&file("no-extension", "image/png", 3)).is_some());
        assert!(image_source(&file("photo.png.txt", "text/plain", 4)).is_none());
        assert!(image_source(&MessageBody::Recalled).is_none());
        let clip = MessageBody::Clipboard {
            content_type: ClipboardContentType::Image,
            preview_text: "test".into(),
            blake3_hash: [5; 32],
            blob_hash: Some([6; 32]),
        };
        assert_eq!(image_source(&clip), Some((&[6; 32], "clipboard.png")));
    }

    #[test]
    fn ffi_enums_and_structured_errors_roundtrip() {
        for level in [TrustLevel::Unverified, TrustLevel::Verified, TrustLevel::SelfCluster] {
            let ffi: FfiTrustLevel = level.into();
            assert_eq!(TrustLevel::from(ffi), level);
        }
        for algo in [TotpAlgorithm::Sha1, TotpAlgorithm::Sha256, TotpAlgorithm::Sha512] {
            let ffi: FfiTotpAlgorithm = algo.into();
            assert_eq!(TotpAlgorithm::from(ffi), algo);
        }
        for policy in [
            QuickDropReceivePolicy::AutoAcceptSelf,
            QuickDropReceivePolicy::AutoAcceptAll,
            QuickDropReceivePolicy::AlwaysAsk,
        ] {
            let ffi: FfiQuickDropReceivePolicy = policy.into();
            assert_eq!(QuickDropReceivePolicy::from(ffi), policy);
        }
        assert!(matches!(
            FfiBlinkError::from(BlinkError::InvalidArgument("bad".into())),
            FfiBlinkError::InvalidInput { .. }
        ));
        assert!(matches!(
            FfiBlinkError::from(BlinkError::NotFound("missing".into())),
            FfiBlinkError::NotFound { .. }
        ));
        assert!(matches!(
            FfiBlinkError::from(BlinkError::PermissionDenied("denied".into())),
            FfiBlinkError::PermissionDenied { .. }
        ));
        assert!(matches!(
            FfiBlinkError::from(BlinkError::Network("offline".into())),
            FfiBlinkError::Network { .. }
        ));
    }
}
