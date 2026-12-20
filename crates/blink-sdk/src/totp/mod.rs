mod backup;
mod sync;

use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, DeviceId,
    TotpAlgorithm, TotpCodeView, TotpEntry, TotpEntryPayload, TotpParsedPreview,
};
use blink_crypto::totp::{
    decode_base32, parse_otpauth_uri,
    totp_secret_fingerprint, totp_window, validate_totp_params,
};
use std::time::Duration;

pub(super) const TOTP_SYNC_COOLDOWN: Duration = Duration::from_secs(30);
pub(super) const TOTP_REQ_DOMAIN: &[u8] = b"blinkim.totp.req.v1";
pub(super) const TOTP_SYNC_DOMAIN: &[u8] = b"blinkim.totp.sync.v1";
pub(super) const TOTP_SYNC_BATCH_SIZE: usize = 100;

pub(super) fn totp_sync_signing_bytes(
    domain: &[u8],
    sender_id: &DeviceId,
    recipient_id: &DeviceId,
    nonce: &[u8; 24],
    ciphertext: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(domain.len() + 32 + 32 + 24 + ciphertext.len());
    out.extend_from_slice(domain);
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(recipient_id.as_bytes());
    out.extend_from_slice(nonce);
    out.extend_from_slice(ciphertext);
    out
}

pub(super) fn totp_display_label(issuer: &str, account: &str) -> String {
    let iss = issuer.trim();
    let acc = account.trim();
    match (iss.is_empty(), acc.is_empty()) {
        (false, false) => format!("{iss} ({acc})"),
        (false, true) => iss.to_string(),
        (true, false) => acc.to_string(),
        (true, true) => "TOTP".to_string(),
    }
}

impl BlinkClient {
    /// Mark a local text string as sensitive so the clipboard watcher never auto-syncs it.
    pub fn suppress_clipboard_sync_text(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        let hash = *blake3::hash(text.as_bytes()).as_bytes();
        self.clipboard_guard.record_suppressed(hash);
    }

    /// Write sensitive text (e.g. a TOTP code) to the OS clipboard while suppressing auto-sync.
    pub fn write_sensitive_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        self.suppress_clipboard_sync_text(text);
        self.adapters.write_clipboard_text(text)
    }

    pub(crate) fn entry_to_code_view(entry: &TotpEntry, now_secs: u64) -> Option<TotpCodeView> {
        if entry.deleted {
            return None;
        }
        let (code, next_code, remaining_secs) = totp_window(
            &entry.payload.secret,
            entry.payload.algorithm,
            entry.payload.digits,
            entry.payload.period,
            now_secs,
        )
        .ok()?;
        Some(TotpCodeView {
            id: entry.id,
            issuer: entry.payload.issuer.clone(),
            account: entry.payload.account.clone(),
            note: entry.payload.note.clone(),
            algorithm: entry.payload.algorithm,
            digits: entry.payload.digits,
            period: entry.payload.period,
            pinned: entry.payload.pinned,
            sort_order: entry.payload.sort_order,
            code,
            next_code,
            remaining_secs,
        })
    }

    pub(crate) fn find_duplicate_totp(
        &self,
        secret: &[u8],
        algorithm: TotpAlgorithm,
        digits: u8,
        period: u32,
    ) -> Option<([u8; 16], String)> {
        let target_fp = totp_secret_fingerprint(secret, algorithm, digits, period);
        let cache = self.totp_cache.read();
        cache.values().find_map(|entry| {
            if entry.deleted {
                return None;
            }
            let fp = totp_secret_fingerprint(
                &entry.payload.secret,
                entry.payload.algorithm,
                entry.payload.digits,
                entry.payload.period,
            );
            if fp == target_fp {
                Some((
                    entry.id,
                    totp_display_label(&entry.payload.issuer, &entry.payload.account),
                ))
            } else {
                None
            }
        })
    }

    pub(crate) fn insert_totp_cache_lww(&self, entry: TotpEntry) {
        let mut cache = self.totp_cache.write();
        let incoming = (entry.updated_at.as_u64(), entry.updated_by);
        if let Some(cur) = cache.get(&entry.id) {
            if incoming <= (cur.updated_at.as_u64(), cur.updated_by) {
                return;
            }
        }
        cache.insert(entry.id, entry);
    }

    pub(crate) fn persist_and_broadcast_totp(&self, entry: TotpEntry) -> BlinkResult<()> {
        self.store.upsert_totp_entry(&entry)?;
        self.insert_totp_cache_lww(entry.clone());
        let _ = self.events_tx.send(BlinkEvent::TotpVaultUpdated);
        self.broadcast_totp_entries(vec![entry]);
        Ok(())
    }

    /// Parse an `otpauth://totp/...` URI and return a live code preview plus duplicate detection.
    pub fn preview_totp_uri(&self, uri: &str, now_secs: u64) -> BlinkResult<TotpParsedPreview> {
        let parsed = parse_otpauth_uri(uri)?;
        let (current_code, _, remaining_secs) = totp_window(
            &parsed.secret,
            parsed.algorithm,
            parsed.digits,
            parsed.period,
            now_secs,
        )?;
        let dup = self.find_duplicate_totp(
            &parsed.secret,
            parsed.algorithm,
            parsed.digits,
            parsed.period,
        );
        Ok(TotpParsedPreview {
            issuer: parsed.issuer,
            account: parsed.account,
            algorithm: parsed.algorithm,
            digits: parsed.digits,
            period: parsed.period,
            current_code,
            remaining_secs,
            duplicate_entry_id: dup.as_ref().map(|(id, _)| *id),
            duplicate_label: dup.map(|(_, label)| label),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn save_new_totp_entry(
        &self,
        issuer: String,
        account: String,
        secret: Vec<u8>,
        algorithm: TotpAlgorithm,
        digits: u8,
        period: u32,
        note: String,
    ) -> BlinkResult<TotpCodeView> {
        validate_totp_params(&secret, digits, period)?;
        let issuer = issuer.trim().to_string();
        let account = account.trim().to_string();
        if issuer.is_empty() && account.is_empty() {
            return Err(BlinkError::InvalidArgument(
                "issuer or account name is required".to_string(),
            ));
        }
        let now_ms = current_wall_ms();
        let entry = TotpEntry {
            id: *uuid::Uuid::now_v7().as_bytes(),
            payload: TotpEntryPayload {
                issuer,
                account,
                secret,
                algorithm,
                digits,
                period,
                note: note.trim().to_string(),
                pinned: false,
                sort_order: 0,
                created_at_ms: now_ms as i64,
            },
            updated_at: self.clock.now(),
            updated_by: self.self_device_id(),
            deleted: false,
        };
        let view = Self::entry_to_code_view(&entry, now_ms / 1000)
            .ok_or_else(|| BlinkError::Crypto("failed to compute TOTP code".into()))?;
        self.persist_and_broadcast_totp(entry)?;
        Ok(view)
    }

    /// Add a new TOTP entry parsed from an `otpauth://totp/...` URI.
    pub fn add_totp_from_uri(
        &self,
        uri: &str,
        issuer_override: Option<String>,
        account_override: Option<String>,
        note: String,
    ) -> BlinkResult<TotpCodeView> {
        let parsed = parse_otpauth_uri(uri)?;
        let issuer = issuer_override.unwrap_or(parsed.issuer);
        let account = account_override.unwrap_or(parsed.account);
        self.save_new_totp_entry(
            issuer,
            account,
            parsed.secret,
            parsed.algorithm,
            parsed.digits,
            parsed.period,
            note,
        )
    }

    /// Add a new TOTP entry manually using a Base32 secret.
    #[allow(clippy::too_many_arguments)]
    pub fn add_totp_manual(
        &self,
        issuer: String,
        account: String,
        secret_base32: String,
        algorithm: TotpAlgorithm,
        digits: u8,
        period: u32,
        note: String,
    ) -> BlinkResult<TotpCodeView> {
        let secret = decode_base32(&secret_base32)?;
        self.save_new_totp_entry(issuer, account, secret, algorithm, digits, period, note)
    }

    /// Update editable metadata (issuer, account, note, pinned) on an existing TOTP entry.
    pub fn update_totp_entry(
        &self,
        id: [u8; 16],
        issuer: String,
        account: String,
        note: String,
        pinned: bool,
    ) -> BlinkResult<TotpCodeView> {
        let existing = self
            .totp_cache
            .read()
            .get(&id)
            .cloned()
            .filter(|e| !e.deleted)
            .ok_or_else(|| BlinkError::NotFound("TOTP entry not found".into()))?;
        let issuer = issuer.trim().to_string();
        let account = account.trim().to_string();
        if issuer.is_empty() && account.is_empty() {
            return Err(BlinkError::InvalidArgument(
                "issuer or account name is required".to_string(),
            ));
        }
        let mut updated = existing;
        updated.payload.issuer = issuer;
        updated.payload.account = account;
        updated.payload.note = note.trim().to_string();
        updated.payload.pinned = pinned;
        updated.updated_at = self.clock.now();
        updated.updated_by = self.self_device_id();
        let view = Self::entry_to_code_view(&updated, current_wall_ms() / 1000)
            .ok_or_else(|| BlinkError::Crypto("failed to compute TOTP code".into()))?;
        self.persist_and_broadcast_totp(updated)?;
        Ok(view)
    }

    /// Tombstone-delete a TOTP entry (clearing secret bytes) and sync deletion to `SelfCluster`.
    pub fn delete_totp_entry(&self, id: [u8; 16]) -> BlinkResult<()> {
        let existing = self
            .totp_cache
            .read()
            .get(&id)
            .cloned()
            .filter(|e| !e.deleted)
            .ok_or_else(|| BlinkError::NotFound("TOTP entry not found".into()))?;
        let mut tomb = existing;
        tomb.deleted = true;
        tomb.payload.secret.clear();
        tomb.payload.issuer.clear();
        tomb.payload.account.clear();
        tomb.payload.note.clear();
        tomb.payload.pinned = false;
        tomb.updated_at = self.clock.now();
        tomb.updated_by = self.self_device_id();
        self.persist_and_broadcast_totp(tomb)
    }

    pub(crate) fn active_totp_entries_sorted(&self) -> Vec<TotpEntry> {
        let mut entries: Vec<TotpEntry> = self
            .totp_cache
            .read()
            .values()
            .filter(|e| !e.deleted)
            .cloned()
            .collect();
        entries.sort_by(|a, b| {
            (!a.payload.pinned)
                .cmp(&(!b.payload.pinned))
                .then_with(|| a.payload.sort_order.cmp(&b.payload.sort_order))
                .then_with(|| {
                    a.payload
                        .issuer
                        .to_lowercase()
                        .cmp(&b.payload.issuer.to_lowercase())
                })
                .then_with(|| {
                    a.payload
                        .account
                        .to_lowercase()
                        .cmp(&b.payload.account.to_lowercase())
                })
                .then_with(|| a.id.cmp(&b.id))
        });
        entries
    }

    /// Return all active TOTP entries rendered as secret-free code views at `now_secs`.
    pub fn list_totp_codes(&self, now_secs: u64) -> Vec<TotpCodeView> {
        self.active_totp_entries_sorted()
            .iter()
            .filter_map(|e| Self::entry_to_code_view(e, now_secs))
            .collect()
    }

}
