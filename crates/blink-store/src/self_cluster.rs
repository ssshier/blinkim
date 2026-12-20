use crate::BlinkStore;
use blink_core::{
    BlinkError, BlinkResult, DeviceId, HlcTimestamp, PlatformOs, SelfClusterRosterEntry,
};
use rusqlite::{params, OptionalExtension};

impl BlinkStore {
    fn row_to_self_cluster_roster_entry(
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<SelfClusterRosterEntry> {
        let dev_b: Vec<u8> = row.get(0)?;
        let nickname: String = row.get(1)?;
        let ed_b: Vec<u8> = row.get(2)?;
        let x_b: Vec<u8> = row.get(3)?;
        let os_name: String = row.get(4)?;
        let last_ip: Option<String> = row.get(5)?;
        let port: i64 = row.get(6)?;
        let updated_hlc: i64 = row.get(7)?;
        let revoked: i64 = row.get(8)?;
        let actor_b: Vec<u8> = row.get(9)?;
        let to_arr = |b: Vec<u8>| -> rusqlite::Result<[u8; 32]> {
            b.try_into().map_err(|_| rusqlite::Error::InvalidQuery)
        };
        Ok(SelfClusterRosterEntry {
            device_id: DeviceId(to_arr(dev_b)?),
            nickname,
            ed25519_pub: to_arr(ed_b)?,
            x25519_pub: to_arr(x_b)?,
            os: PlatformOs::parse_str(&os_name),
            last_ip,
            port: u16::try_from(port).unwrap_or(0),
            updated_hlc: HlcTimestamp(updated_hlc as u64),
            revoked: revoked != 0,
            actor_device_id: DeviceId(to_arr(actor_b)?),
        })
    }

    pub fn get_self_cluster_roster_entry(
        &self,
        device_id: DeviceId,
    ) -> BlinkResult<Option<SelfClusterRosterEntry>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip, port, updated_hlc, revoked, actor_device_id
             FROM self_cluster_roster WHERE device_id = ?1",
            params![device_id.as_bytes().as_slice()],
            Self::row_to_self_cluster_roster_entry,
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_self_cluster_roster(&self) -> BlinkResult<Vec<SelfClusterRosterEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip, port, updated_hlc, revoked, actor_device_id
                 FROM self_cluster_roster",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_self_cluster_roster_entry)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    /// Insert or update a `SelfCluster` roster record using HLC LWW ordering.
    /// Ties on `updated_hlc` favor `revoked = true` so removals never lose to concurrent adds.
    /// Returns `true` if the stored record was created or updated.
    pub fn upsert_self_cluster_roster_entry(
        &self,
        entry: &SelfClusterRosterEntry,
    ) -> BlinkResult<bool> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let existing: Option<(i64, i64)> = tx
            .query_row(
                "SELECT updated_hlc, revoked FROM self_cluster_roster WHERE device_id = ?1",
                params![entry.device_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if let Some((cur_hlc, cur_revoked)) = existing {
            let incoming_key = (entry.updated_hlc.as_u64(), entry.revoked);
            let existing_key = (cur_hlc as u64, cur_revoked != 0);
            if incoming_key <= existing_key {
                return Ok(false);
            }
        }
        tx.execute(
            "INSERT INTO self_cluster_roster (device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip, port, updated_hlc, revoked, actor_device_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(device_id) DO UPDATE SET
                nickname = excluded.nickname,
                ed25519_pub = excluded.ed25519_pub,
                x25519_pub = excluded.x25519_pub,
                os_name = excluded.os_name,
                last_ip = excluded.last_ip,
                port = excluded.port,
                updated_hlc = excluded.updated_hlc,
                revoked = excluded.revoked,
                actor_device_id = excluded.actor_device_id",
            params![
                entry.device_id.as_bytes().as_slice(),
                entry.nickname,
                entry.ed25519_pub.as_slice(),
                entry.x25519_pub.as_slice(),
                entry.os.as_str(),
                entry.last_ip,
                i64::from(entry.port),
                entry.updated_hlc.as_u64() as i64,
                i64::from(entry.revoked),
                entry.actor_device_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(true)
    }
}
