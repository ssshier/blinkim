use super::FfiBlinkClient;
use crate::enums::{FfiBlinkError, FfiTotpAlgorithm};
use crate::mappers::{
    map_totp_code, map_totp_import_report, map_totp_preview, parse_id_16,
};
use crate::records::{FfiTotpCodeView, FfiTotpImportReport, FfiTotpParsedPreview};

#[uniffi::export]
impl FfiBlinkClient {
    pub fn preview_totp_uri(
        &self,
        uri: String,
        now_secs: u64,
    ) -> Result<FfiTotpParsedPreview, FfiBlinkError> {
        let preview = self.inner.preview_totp_uri(&uri, now_secs)?;
        Ok(map_totp_preview(preview))
    }

    pub fn add_totp_from_uri(
        &self,
        uri: String,
        issuer_override: Option<String>,
        account_override: Option<String>,
        note: String,
    ) -> Result<FfiTotpCodeView, FfiBlinkError> {
        let view = self
            .inner
            .add_totp_from_uri(&uri, issuer_override, account_override, note)?;
        Ok(map_totp_code(view))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_totp_manual(
        &self,
        issuer: String,
        account: String,
        secret_base32: String,
        algorithm: FfiTotpAlgorithm,
        digits: u8,
        period: u32,
        note: String,
    ) -> Result<FfiTotpCodeView, FfiBlinkError> {
        let view = self.inner.add_totp_manual(
            issuer,
            account,
            secret_base32,
            algorithm.into(),
            digits,
            period,
            note,
        )?;
        Ok(map_totp_code(view))
    }

    pub fn update_totp_entry(
        &self,
        id: Vec<u8>,
        issuer: String,
        account: String,
        note: String,
        pinned: bool,
    ) -> Result<FfiTotpCodeView, FfiBlinkError> {
        let entry_id = parse_id_16(&id, "TOTP entry id")?;
        let view = self
            .inner
            .update_totp_entry(entry_id, issuer, account, note, pinned)?;
        Ok(map_totp_code(view))
    }

    pub fn delete_totp_entry(&self, id: Vec<u8>) -> Result<(), FfiBlinkError> {
        let entry_id = parse_id_16(&id, "TOTP entry id")?;
        self.inner.delete_totp_entry(entry_id)?;
        Ok(())
    }

    pub fn list_totp_codes(&self, now_secs: u64) -> Vec<FfiTotpCodeView> {
        self.inner
            .list_totp_codes(now_secs)
            .into_iter()
            .map(map_totp_code)
            .collect()
    }

    pub fn sync_totp_vault_now(&self) {
        self.inner.sync_totp_vault_now();
    }

    pub fn export_totp_backup(
        &self,
        passphrase: String,
        include_identity: bool,
    ) -> Result<Vec<u8>, FfiBlinkError> {
        Ok(self
            .inner
            .export_totp_backup(&passphrase, include_identity)?)
    }

    pub fn import_totp_backup(
        &self,
        archive: Vec<u8>,
        passphrase: String,
    ) -> Result<FfiTotpImportReport, FfiBlinkError> {
        let report = self.inner.import_totp_backup(&archive, &passphrase)?;
        Ok(map_totp_import_report(report))
    }

    pub fn export_totp_uris(&self) -> Result<Vec<String>, FfiBlinkError> {
        Ok(self.inner.export_totp_uris()?)
    }

    pub fn import_totp_uris(&self, uris: Vec<String>) -> Result<FfiTotpImportReport, FfiBlinkError> {
        let report = self.inner.import_totp_uris(&uris)?;
        Ok(map_totp_import_report(report))
    }

    pub fn import_google_authenticator_migration(
        &self,
        uri: String,
    ) -> Result<FfiTotpImportReport, FfiBlinkError> {
        let report = self.inner.import_google_authenticator_migration(&uri)?;
        Ok(map_totp_import_report(report))
    }
}
