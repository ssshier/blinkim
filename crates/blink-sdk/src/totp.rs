use super::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, ControlFrame, DeviceId, DeviceInfo,
    TotpAlgorithm, TotpCodeView, TotpEntry, TotpEntryPayload, TotpImportReport, TotpParsedPreview,
    TotpVersionDigest, TrustLevel,
};
use blink_crypto::backup::{
    open_backup, seal_backup_with_iterations, BlinkBackupPayload, BACKUP_FORMAT_VERSION,
    DEFAULT_PBKDF2_ITERATIONS,
};
use blink_crypto::totp::{
    decode_base32, format_otpauth_uri, parse_otpauth_migration_uri, parse_otpauth_uri,
    totp_secret_fingerprint, totp_window, validate_totp_params,
};
use blink_crypto::{aead_decrypt, aead_encrypt, DeviceIdentity};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

const TOTP_SYNC_COOLDOWN: Duration = Duration::from_secs(30);
const TOTP_REQ_DOMAIN: &[u8] = b"blinkim.totp.req.v1";
const TOTP_SYNC_DOMAIN: &[u8] = b"blinkim.totp.sync.v1";
const TOTP_SYNC_BATCH_SIZE: usize = 100;

fn totp_sync_signing_bytes(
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

fn totp_display_label(issuer: &str, account: &str) -> String {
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

    fn entry_to_code_view(entry: &TotpEntry, now_secs: u64) -> Option<TotpCodeView> {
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

    fn find_duplicate_totp(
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

    pub(super) fn insert_totp_cache_lww(&self, entry: TotpEntry) {
        let mut cache = self.totp_cache.write();
        let incoming = (entry.updated_at.as_u64(), entry.updated_by);
        if let Some(cur) = cache.get(&entry.id) {
            if incoming <= (cur.updated_at.as_u64(), cur.updated_by) {
                return;
            }
        }
        cache.insert(entry.id, entry);
    }

    fn persist_and_broadcast_totp(&self, entry: TotpEntry) -> BlinkResult<()> {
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
    fn save_new_totp_entry(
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

    fn active_totp_entries_sorted(&self) -> Vec<TotpEntry> {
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

    /// Export the active TOTP vault (and optionally the device identity secret) into a
    /// passphrase-encrypted `.blinkbackup` v1 binary archive.
    pub fn export_totp_backup(
        &self,
        passphrase: &str,
        include_identity: bool,
    ) -> BlinkResult<Vec<u8>> {
        self.export_totp_backup_with_iterations(
            passphrase,
            include_identity,
            DEFAULT_PBKDF2_ITERATIONS,
        )
    }

    #[allow(dead_code)]
    pub(crate) fn export_totp_backup_with_iterations(
        &self,
        passphrase: &str,
        include_identity: bool,
        iterations: u32,
    ) -> BlinkResult<Vec<u8>> {
        let totp_entries: Vec<TotpEntryPayload> = self
            .active_totp_entries_sorted()
            .into_iter()
            .map(|e| e.payload)
            .collect();
        let payload = BlinkBackupPayload {
            version: BACKUP_FORMAT_VERSION,
            exported_at_ms: current_wall_ms(),
            source_device_id: Some(self.self_device_id()),
            source_nickname: Some(self.device_name()),
            identity: if include_identity {
                Some(self.identity.export_secret())
            } else {
                None
            },
            totp_entries,
        };
        seal_backup_with_iterations(&payload, passphrase, iterations)
    }

    fn import_totp_payloads(
        &self,
        payloads: Vec<TotpEntryPayload>,
        has_identity: bool,
    ) -> BlinkResult<TotpImportReport> {
        let mut report = TotpImportReport {
            imported: 0,
            skipped_duplicates: 0,
            skipped_invalid: 0,
            has_identity,
        };
        let mut seen_fps: HashSet<[u8; 32]> = HashSet::new();
        let mut imported_entries: Vec<TotpEntry> = Vec::new();
        let now_ms = current_wall_ms() as i64;

        for mut payload in payloads {
            payload.issuer = payload.issuer.trim().to_string();
            payload.account = payload.account.trim().to_string();
            payload.note = payload.note.trim().to_string();
            if (payload.issuer.is_empty() && payload.account.is_empty())
                || validate_totp_params(&payload.secret, payload.digits, payload.period).is_err()
            {
                report.skipped_invalid += 1;
                continue;
            }
            let fp = totp_secret_fingerprint(
                &payload.secret,
                payload.algorithm,
                payload.digits,
                payload.period,
            );
            if !seen_fps.insert(fp)
                || self
                    .find_duplicate_totp(
                        &payload.secret,
                        payload.algorithm,
                        payload.digits,
                        payload.period,
                    )
                    .is_some()
            {
                report.skipped_duplicates += 1;
                continue;
            }
            if payload.created_at_ms <= 0 {
                payload.created_at_ms = now_ms;
            }
            let entry = TotpEntry {
                id: *uuid::Uuid::now_v7().as_bytes(),
                payload,
                updated_at: self.clock.now(),
                updated_by: self.self_device_id(),
                deleted: false,
            };
            self.store.upsert_totp_entry(&entry)?;
            self.insert_totp_cache_lww(entry.clone());
            imported_entries.push(entry);
            report.imported += 1;
        }

        if !imported_entries.is_empty() {
            let _ = self.events_tx.send(BlinkEvent::TotpVaultUpdated);
            self.broadcast_totp_entries(imported_entries);
        }
        Ok(report)
    }

    /// Decrypt and import TOTP entries from a `.blinkbackup` archive, deduplicating against
    /// existing vault entries and syncing newly imported entries across `SelfCluster`.
    pub fn import_totp_backup(
        &self,
        archive: &[u8],
        passphrase: &str,
    ) -> BlinkResult<TotpImportReport> {
        let payload = open_backup(archive, passphrase)?;
        let has_identity = payload.identity.is_some();
        self.import_totp_payloads(payload.totp_entries, has_identity)
    }

    /// Export all active TOTP entries as standard `otpauth://totp/...` URIs.
    pub fn export_totp_uris(&self) -> BlinkResult<Vec<String>> {
        let mut uris = Vec::new();
        for entry in self.active_totp_entries_sorted() {
            let uri = format_otpauth_uri(
                &entry.payload.issuer,
                &entry.payload.account,
                &entry.payload.secret,
                entry.payload.algorithm,
                entry.payload.digits,
                entry.payload.period,
            )?;
            uris.push(uri);
        }
        Ok(uris)
    }

    /// Batch-import standard `otpauth://totp/...` URIs (skipping invalid lines and duplicates).
    pub fn import_totp_uris(&self, uris: &[String]) -> BlinkResult<TotpImportReport> {
        let mut payloads = Vec::new();
        let mut pre_invalid = 0u32;
        let now_ms = current_wall_ms() as i64;
        for raw in uris {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            match parse_otpauth_uri(trimmed) {
                Ok(parsed) => payloads.push(TotpEntryPayload {
                    issuer: parsed.issuer,
                    account: parsed.account,
                    secret: parsed.secret,
                    algorithm: parsed.algorithm,
                    digits: parsed.digits,
                    period: parsed.period,
                    note: String::new(),
                    pinned: false,
                    sort_order: 0,
                    created_at_ms: now_ms,
                }),
                Err(_) => pre_invalid += 1,
            }
        }
        let mut report = self.import_totp_payloads(payloads, false)?;
        report.skipped_invalid += pre_invalid;
        Ok(report)
    }

    /// Import TOTP entries from a Google Authenticator `otpauth-migration://offline?data=...` URI.
    pub fn import_google_authenticator_migration(
        &self,
        uri: &str,
    ) -> BlinkResult<TotpImportReport> {
        let parsed_list = parse_otpauth_migration_uri(uri)?;
        let now_ms = current_wall_ms() as i64;
        let payloads: Vec<TotpEntryPayload> = parsed_list
            .into_iter()
            .map(|parsed| TotpEntryPayload {
                issuer: parsed.issuer,
                account: parsed.account,
                secret: parsed.secret,
                algorithm: parsed.algorithm,
                digits: parsed.digits,
                period: parsed.period,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: now_ms,
            })
            .collect();
        self.import_totp_payloads(payloads, false)
    }

    pub(super) fn self_cluster_peers(&self) -> Vec<DeviceInfo> {
        let self_id = self.self_device_id();
        let mut map: HashMap<DeviceId, DeviceInfo> = HashMap::new();
        if let Ok(devs) = self.store.list_devices() {
            for dev in devs {
                if dev.device_id != self_id
                    && dev.trust_level == TrustLevel::SelfCluster
                    && dev.ed25519_pub != [0u8; 32]
                    && dev.x25519_pub != [0u8; 32]
                {
                    map.insert(dev.device_id, dev);
                }
            }
        }
        for dev in self.discovered.read().values() {
            if let Some(existing) = map.get_mut(&dev.device_id) {
                if dev.ed25519_pub != [0u8; 32] && dev.x25519_pub != [0u8; 32] {
                    existing.last_ip = dev.last_ip.clone().or_else(|| existing.last_ip.clone());
                    existing.port = dev.port;
                    existing.online = dev.online;
                }
            }
        }
        map.into_values().collect()
    }

    fn should_trigger_totp_sync(&self, peer_id: DeviceId, force: bool) -> bool {
        let now = Instant::now();
        let mut map = self.totp_sync_cooldown.lock();
        if !force
            && map
                .get(&peer_id)
                .is_some_and(|last| now.duration_since(*last) < TOTP_SYNC_COOLDOWN)
        {
            return false;
        }
        map.insert(peer_id, now);
        if map.len() > 128 {
            map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(300));
        }
        true
    }

    pub(super) fn resolve_peer_socket_addr(&self, peer: &DeviceInfo) -> Option<SocketAddr> {
        if let Some(addr) = self.net.peer_addr(peer.device_id) {
            return Some(addr);
        }
        let ip_str = peer.last_ip.as_deref()?;
        if peer.port == 0 {
            return None;
        }
        ip_str.parse().ok().map(|ip| SocketAddr::new(ip, peer.port))
    }

    pub(super) fn send_totp_entries_to_peer(
        &self,
        peer: &DeviceInfo,
        addr: SocketAddr,
        entries: &[TotpEntry],
    ) {
        if entries.is_empty() {
            return;
        }
        let self_id = self.self_device_id();
        let key = self.identity.shared_secret(&peer.x25519_pub);
        for chunk in entries.chunks(TOTP_SYNC_BATCH_SIZE) {
            let Ok(plaintext) = serde_json::to_vec(chunk) else {
                continue;
            };
            let Ok((nonce, ciphertext)) = aead_encrypt(&key, TOTP_SYNC_DOMAIN, &plaintext) else {
                continue;
            };
            let sig_bytes = totp_sync_signing_bytes(
                TOTP_SYNC_DOMAIN,
                &self_id,
                &peer.device_id,
                &nonce,
                &ciphertext,
            );
            let signature = self.identity.sign(&sig_bytes).to_vec();
            let frame = ControlFrame::TotpVaultSync {
                sender_id: self_id,
                recipient_id: peer.device_id,
                nonce,
                ciphertext,
                signature,
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }
    }

    fn broadcast_totp_entries(&self, entries: Vec<TotpEntry>) {
        if entries.is_empty() {
            return;
        }
        for peer in self.self_cluster_peers() {
            if let Some(addr) = self.resolve_peer_socket_addr(&peer) {
                self.send_totp_entries_to_peer(&peer, addr, &entries);
            }
        }
    }

    pub(super) fn request_totp_sync(
        &self,
        peer_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
        force: bool,
    ) {
        let self_id = self.self_device_id();
        if peer_id == self_id {
            return;
        }
        let Some(peer) = self.store.get_device(peer_id).ok().flatten() else {
            return;
        };
        if peer.trust_level != TrustLevel::SelfCluster
            || peer.ed25519_pub == [0u8; 32]
            || peer.x25519_pub == [0u8; 32]
        {
            return;
        }
        let Some(addr) = self.resolve_peer_socket_addr(&peer).or(fallback_addr) else {
            return;
        };
        if !self.should_trigger_totp_sync(peer_id, force) {
            return;
        }
        let versions: Vec<TotpVersionDigest> = self
            .totp_cache
            .read()
            .values()
            .map(|e| TotpVersionDigest {
                entry_id: e.id,
                updated_hlc: e.updated_at,
                updated_by: e.updated_by,
            })
            .collect();
        let Ok(plaintext) = serde_json::to_vec(&versions) else {
            return;
        };
        let key = self.identity.shared_secret(&peer.x25519_pub);
        let Ok((nonce, ciphertext)) = aead_encrypt(&key, TOTP_REQ_DOMAIN, &plaintext) else {
            return;
        };
        let sig_bytes =
            totp_sync_signing_bytes(TOTP_REQ_DOMAIN, &self_id, &peer_id, &nonce, &ciphertext);
        let signature = self.identity.sign(&sig_bytes).to_vec();
        let frame = ControlFrame::TotpVaultSyncReq {
            sender_id: self_id,
            recipient_id: peer_id,
            nonce,
            ciphertext,
            signature,
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &frame).await;
        });
    }

    /// Trigger an immediate TOTP vault version exchange with all trusted `SelfCluster` peers.
    pub fn sync_totp_vault_now(&self) {
        for peer in self.self_cluster_peers() {
            self.request_totp_sync(peer.device_id, None, true);
        }
    }

    pub(super) fn verify_self_cluster_sender(&self, sender_id: DeviceId, recipient_id: DeviceId) -> Option<DeviceInfo> {
        let self_id = self.self_device_id();
        if recipient_id != self_id || sender_id == self_id {
            return None;
        }
        let sender = self.store.get_device(sender_id).ok().flatten()?;
        if sender.trust_level != TrustLevel::SelfCluster
            || sender.ed25519_pub == [0u8; 32]
            || sender.x25519_pub == [0u8; 32]
        {
            return None;
        }
        Some(sender)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_totp_sync_req(
        &self,
        peer_addr: SocketAddr,
        sender_id: DeviceId,
        recipient_id: DeviceId,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        signature: Vec<u8>,
    ) {
        let Some(sender) = self.verify_self_cluster_sender(sender_id, recipient_id) else {
            return;
        };
        let sig_bytes = totp_sync_signing_bytes(
            TOTP_REQ_DOMAIN,
            &sender_id,
            &recipient_id,
            &nonce,
            &ciphertext,
        );
        if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err() {
            return;
        }
        let key = self.identity.shared_secret(&sender.x25519_pub);
        let Ok(plain) = aead_decrypt(&key, &nonce, TOTP_REQ_DOMAIN, &ciphertext) else {
            return;
        };
        let Ok(remote_versions) = serde_json::from_slice::<Vec<TotpVersionDigest>>(&plain) else {
            return;
        };
        let remote_map: HashMap<[u8; 16], (u64, DeviceId)> = remote_versions
            .into_iter()
            .map(|d| (d.entry_id, (d.updated_hlc.as_u64(), d.updated_by)))
            .collect();
        let (to_send, remote_has_newer) = {
            let cache = self.totp_cache.read();
            let to_send: Vec<TotpEntry> = cache
                .values()
                .filter(|entry| {
                    let local_key = (entry.updated_at.as_u64(), entry.updated_by);
                    remote_map
                        .get(&entry.id)
                        .is_none_or(|remote_key| local_key > *remote_key)
                })
                .cloned()
                .collect();
            let remote_has_newer = remote_map.iter().any(|(id, remote_key)| {
                cache.get(id).is_none_or(|entry| {
                    *remote_key > (entry.updated_at.as_u64(), entry.updated_by)
                })
            });
            (to_send, remote_has_newer)
        };
        if !to_send.is_empty() {
            self.send_totp_entries_to_peer(&sender, peer_addr, &to_send);
        }
        if remote_has_newer {
            self.request_totp_sync(sender_id, Some(peer_addr), false);
        }
    }

    pub(super) fn handle_totp_sync_batch(
        &self,
        sender_id: DeviceId,
        recipient_id: DeviceId,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        signature: Vec<u8>,
    ) {
        let Some(sender) = self.verify_self_cluster_sender(sender_id, recipient_id) else {
            return;
        };
        let sig_bytes = totp_sync_signing_bytes(
            TOTP_SYNC_DOMAIN,
            &sender_id,
            &recipient_id,
            &nonce,
            &ciphertext,
        );
        if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err() {
            return;
        }
        let key = self.identity.shared_secret(&sender.x25519_pub);
        let Ok(plain) = aead_decrypt(&key, &nonce, TOTP_SYNC_DOMAIN, &ciphertext) else {
            return;
        };
        let Ok(entries) = serde_json::from_slice::<Vec<TotpEntry>>(&plain) else {
            return;
        };
        let mut changed = false;
        for entry in entries {
            if !entry.deleted
                && validate_totp_params(
                    &entry.payload.secret,
                    entry.payload.digits,
                    entry.payload.period,
                )
                .is_err()
            {
                continue;
            }
            self.clock.receive(entry.updated_at);
            if self.store.upsert_totp_entry(&entry).unwrap_or(false) {
                self.insert_totp_cache_lww(entry);
                changed = true;
            }
        }
        if changed {
            let _ = self.events_tx.send(BlinkEvent::TotpVaultUpdated);
        }
    }
}
