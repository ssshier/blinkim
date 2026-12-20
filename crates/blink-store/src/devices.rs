use crate::BlinkStore;
use blink_core::{BlinkError, BlinkResult, DeviceId, DeviceInfo, PlatformOs, TrustLevel};
use rusqlite::{params, OptionalExtension};

impl BlinkStore {
    pub fn upsert_device(&self, dev: &DeviceInfo) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO devices (device_id, nickname, ed25519_pub, x25519_pub, trust_level, is_self, os_name, last_ip, port, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(device_id) DO UPDATE SET
                nickname = excluded.nickname,
                ed25519_pub = CASE WHEN devices.ed25519_pub = zeroblob(32)
                    THEN excluded.ed25519_pub ELSE devices.ed25519_pub END,
                x25519_pub = CASE WHEN devices.x25519_pub = zeroblob(32)
                    THEN excluded.x25519_pub ELSE devices.x25519_pub END,
                trust_level = MAX(devices.trust_level, excluded.trust_level),
                os_name = excluded.os_name,
                last_ip = COALESCE(excluded.last_ip, devices.last_ip),
                port = CASE WHEN excluded.port > 0 THEN excluded.port ELSE devices.port END,
                last_seen_at = excluded.last_seen_at",
            params![
                dev.device_id.as_bytes().as_slice(),
                dev.nickname,
                dev.ed25519_pub.as_slice(),
                dev.x25519_pub.as_slice(),
                dev.trust_level as i64,
                i64::from(dev.is_self),
                dev.os.as_str(),
                dev.last_ip,
                dev.port as i64,
                dev.last_seen_at as i64,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn device_name_override(&self, id: DeviceId) -> BlinkResult<Option<String>> {
        self.conn
            .lock()
            .query_row(
                "SELECT name FROM local_device_names WHERE device_id = ?1",
                [id.as_bytes().as_slice()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn set_local_name(&self, id: DeviceId, name: &str, custom: bool) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let key = id.as_bytes().as_slice();
        tx.execute(
            "UPDATE devices SET nickname = ?2 WHERE device_id = ?1 AND is_self = 1",
            params![key, name],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if custom {
            tx.execute(
                "INSERT OR REPLACE INTO local_device_names VALUES (?1, ?2)",
                params![key, name],
            )
        } else {
            tx.execute("DELETE FROM local_device_names WHERE device_id = ?1", [key])
        }
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit().map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn set_device_trust(&self, device_id: DeviceId, level: TrustLevel) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE devices SET trust_level = ?1 WHERE device_id = ?2",
            params![level as i64, device_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn delete_device(&self, device_id: DeviceId) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let is_self: Option<i64> = tx
            .query_row(
                "SELECT is_self FROM devices WHERE device_id = ?1",
                params![device_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if is_self == Some(1) {
            return Err(BlinkError::PermissionDenied(
                "cannot delete local self device".into(),
            ));
        }
        tx.execute(
            "DELETE FROM conversation_members WHERE device_id = ?1",
            params![device_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM devices WHERE device_id = ?1 AND is_self = 0",
            params![device_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn get_device(&self, device_id: DeviceId) -> BlinkResult<Option<DeviceInfo>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT device_id, nickname, ed25519_pub, x25519_pub, trust_level, is_self, os_name, last_ip, port, last_seen_at
             FROM devices WHERE device_id = ?1",
            params![device_id.as_bytes().as_slice()],
            Self::row_to_device,
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_devices(&self) -> BlinkResult<Vec<DeviceInfo>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT device_id, nickname, ed25519_pub, x25519_pub, trust_level, is_self, os_name, last_ip, port, last_seen_at
                 FROM devices ORDER BY is_self DESC, last_seen_at DESC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_device)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    fn row_to_device(row: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceInfo> {
        let did_b: Vec<u8> = row.get(0)?;
        let ed_b: Vec<u8> = row.get(2)?;
        let x_b: Vec<u8> = row.get(3)?;
        let os_str: String = row.get(6)?;
        Ok(DeviceInfo {
            device_id: DeviceId::from_slice(&did_b).unwrap_or(DeviceId([0u8; 32])),
            nickname: row.get(1)?,
            ed25519_pub: ed_b.try_into().unwrap_or([0u8; 32]),
            x25519_pub: x_b.try_into().unwrap_or([0u8; 32]),
            trust_level: TrustLevel::from_i64(row.get(4)?),
            is_self: row.get::<_, i64>(5)? != 0,
            os: PlatformOs::parse_str(&os_str),
            last_ip: row.get(7)?,
            port: row.get::<_, i64>(8)? as u16,
            last_seen_at: row.get::<_, i64>(9)? as u64,
            online: false,
        })
    }

}
