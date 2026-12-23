use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkEvent, BlinkResult, DeviceId, DeviceInfo, TotpEntry,
    TotpEntryPayload, TotpImportReport, TrustLevel,
};
use blink_crypto::backup::{
    open_backup, seal_backup_with_iterations, BlinkBackupPayload, BACKUP_FORMAT_VERSION,
    DEFAULT_PBKDF2_ITERATIONS,
};
use blink_crypto::totp::{
    format_otpauth_uri, parse_otpauth_migration_uri, parse_otpauth_uri, totp_secret_fingerprint,
    validate_totp_params,
};
use std::collections::{HashMap, HashSet};

impl BlinkClient {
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

    pub(crate) fn import_totp_payloads_pub(
        &self,
        payloads: Vec<TotpEntryPayload>,
        has_identity: bool,
    ) -> BlinkResult<TotpImportReport> {
        self.import_totp_payloads(payloads, has_identity)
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

    pub(crate) fn self_cluster_peers(&self) -> Vec<DeviceInfo> {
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

}
