use crate::crypto_seal::{is_sealed_blob, open_bytes_with_cipher};
use crate::BlinkStore;
use blink_core::{
    BlinkError, BlinkResult, DeviceId, HlcTimestamp, TotpEntry, TotpEntryPayload,
    TotpVersionDigest,
};
use rusqlite::{params, OptionalExtension};

impl BlinkStore {
    fn require_encrypted_totp(&self) -> BlinkResult<()> {
        if !self.is_encrypted() {
            return Err(BlinkError::Crypto(
                "totp vault requires encrypted storage".into(),
            ));
        }
        Ok(())
    }

    fn decode_totp_row(
        &self,
        id_bytes: Vec<u8>,
        updated_hlc: i64,
        updated_by_bytes: Vec<u8>,
        deleted: i64,
        sealed: Vec<u8>,
    ) -> BlinkResult<TotpEntry> {
        if !is_sealed_blob(&sealed) {
            return Err(BlinkError::Crypto("unsealed totp entry".into()));
        }
        let id: [u8; 16] = id_bytes
            .try_into()
            .map_err(|_| BlinkError::Storage("invalid totp entry_id length".into()))?;
        let updated_by = DeviceId::from_slice(&updated_by_bytes)
            .map_err(|_| BlinkError::Storage("invalid totp updated_by length".into()))?;
        let plain = open_bytes_with_cipher(self.storage_cipher.as_deref(), &sealed)
            .ok_or_else(|| BlinkError::Crypto("cannot decrypt totp entry".into()))?;
        let payload: TotpEntryPayload = serde_json::from_slice(&plain)
            .map_err(|_| BlinkError::Crypto("cannot decrypt totp entry".into()))?;
        Ok(TotpEntry {
            id,
            payload,
            updated_at: HlcTimestamp(updated_hlc as u64),
            updated_by,
            deleted: deleted != 0,
        })
    }

    /// Insert or replace a TOTP entry using LWW ordering `(updated_hlc, updated_by)`.
    /// Returns `true` if the local row was inserted or updated.
    pub fn upsert_totp_entry(&self, entry: &TotpEntry) -> BlinkResult<bool> {
        self.require_encrypted_totp()?;
        let json = serde_json::to_vec(&entry.payload)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let sealed = self.seal_bytes(&json)?;
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let existing: Option<(i64, Vec<u8>)> = tx
            .query_row(
                "SELECT updated_hlc, updated_by FROM totp_entries WHERE entry_id = ?1",
                params![entry.id.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if let Some((cur_hlc, cur_by)) = existing {
            let incoming_key = (entry.updated_at.as_u64(), entry.updated_by.as_bytes().as_slice());
            let existing_key = (cur_hlc as u64, cur_by.as_slice());
            if incoming_key <= existing_key {
                return Ok(false);
            }
        }
        tx.execute(
            "INSERT INTO totp_entries (entry_id, updated_hlc, updated_by, deleted, sealed_payload)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(entry_id) DO UPDATE SET
               updated_hlc = excluded.updated_hlc,
               updated_by = excluded.updated_by,
               deleted = excluded.deleted,
               sealed_payload = excluded.sealed_payload",
            params![
                entry.id.as_slice(),
                entry.updated_at.as_u64() as i64,
                entry.updated_by.as_bytes().as_slice(),
                if entry.deleted { 1i64 } else { 0i64 },
                sealed,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(true)
    }

    pub fn get_totp_entry(&self, id: [u8; 16]) -> BlinkResult<Option<TotpEntry>> {
        self.require_encrypted_totp()?;
        let conn = self.conn.lock();
        type TotpRawRow = (Vec<u8>, i64, Vec<u8>, i64, Vec<u8>);
        let row: Option<TotpRawRow> = conn
            .query_row(
                "SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload
                 FROM totp_entries WHERE entry_id = ?1",
                params![id.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        row.map(|(a, b, c, d, e)| self.decode_totp_row(a, b, c, d, e))
            .transpose()
    }

    pub fn list_totp_entries(&self, include_deleted: bool) -> BlinkResult<Vec<TotpEntry>> {
        self.require_encrypted_totp()?;
        let conn = self.conn.lock();
        let sql = if include_deleted {
            "SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload FROM totp_entries"
        } else {
            "SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload FROM totp_entries WHERE deleted = 0"
        };
        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Vec<u8>>(4)?,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let (a, b, c, d, e) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            out.push(self.decode_totp_row(a, b, c, d, e)?);
        }
        Ok(out)
    }

    pub fn list_totp_versions(&self) -> BlinkResult<Vec<TotpVersionDigest>> {
        self.require_encrypted_totp()?;
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT entry_id, updated_hlc, updated_by FROM totp_entries")
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let (id_bytes, hlc, by_bytes) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            let entry_id: [u8; 16] = id_bytes
                .try_into()
                .map_err(|_| BlinkError::Storage("invalid totp entry_id length".into()))?;
            let updated_by = DeviceId::from_slice(&by_bytes)
                .map_err(|_| BlinkError::Storage("invalid totp updated_by length".into()))?;
            out.push(TotpVersionDigest {
                entry_id,
                updated_hlc: HlcTimestamp(hlc as u64),
                updated_by,
            });
        }
        Ok(out)
    }

}
