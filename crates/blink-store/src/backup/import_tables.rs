use crate::backup::BackupCoreTables;
use crate::schema::MAX_CLIPBOARD_ITEMS;
use blink_core::{
    AppRestoreMode, BlinkError, BlinkResult, TrustLevel, MAX_RETAINED_GROUP_EPOCHS,
};
use rusqlite::{params, OptionalExtension, Transaction};

pub(super) fn import_devices_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
    mode: AppRestoreMode,
) -> BlinkResult<u64> {
    let mut imported = 0u64;
    for dev in &tables.devices {
        match mode {
            AppRestoreMode::ReplaceIdentity => {
                tx.execute(
                    "INSERT INTO devices (
                        device_id, nickname, ed25519_pub, x25519_pub, trust_level,
                        is_self, os_name, last_ip, port, last_seen_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                     ON CONFLICT(device_id) DO UPDATE SET
                        nickname = excluded.nickname,
                        ed25519_pub = excluded.ed25519_pub,
                        x25519_pub = excluded.x25519_pub,
                        trust_level = excluded.trust_level,
                        is_self = excluded.is_self,
                        os_name = excluded.os_name,
                        last_ip = excluded.last_ip,
                        port = excluded.port,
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
                        i64::from(dev.port),
                        dev.last_seen_at as i64,
                    ],
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
                imported += 1;
            }
            AppRestoreMode::MergeIntoCurrent => {
                // Never overwrite existing devices or elevate trust_level / is_self from backup.
                let changed = tx
                    .execute(
                        "INSERT OR IGNORE INTO devices (
                            device_id, nickname, ed25519_pub, x25519_pub, trust_level,
                            is_self, os_name, last_ip, port, last_seen_at
                         ) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?9)",
                        params![
                            dev.device_id.as_bytes().as_slice(),
                            dev.nickname,
                            dev.ed25519_pub.as_slice(),
                            dev.x25519_pub.as_slice(),
                            TrustLevel::Unverified as i64,
                            dev.os.as_str(),
                            dev.last_ip,
                            i64::from(dev.port),
                            dev.last_seen_at as i64,
                        ],
                    )
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                if changed > 0 {
                    imported += 1;
                }
            }
        }
    }

    for (did, name) in &tables.local_device_names {
        let exists: bool = tx
            .query_row(
                "SELECT 1 FROM devices WHERE device_id = ?1",
                params![did.as_bytes().as_slice()],
                |_| Ok(true),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?
            .unwrap_or(false);
        if !exists {
            continue;
        }
        let sql = match mode {
            AppRestoreMode::ReplaceIdentity => {
                "INSERT OR REPLACE INTO local_device_names (device_id, name) VALUES (?1, ?2)"
            }
            AppRestoreMode::MergeIntoCurrent => {
                "INSERT OR IGNORE INTO local_device_names (device_id, name) VALUES (?1, ?2)"
            }
        };
        tx.execute(sql, params![did.as_bytes().as_slice(), name])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
    }
    Ok(imported)
}

pub(super) fn import_conversations_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
    sealed_previews: &[Option<Vec<u8>>],
    mode: AppRestoreMode,
) -> BlinkResult<u64> {
    let mut imported = 0u64;
    let sql = match mode {
        AppRestoreMode::ReplaceIdentity => {
            "INSERT INTO conversations (
                conv_id, conv_type, title, current_epoch, pinned, muted,
                unread_count, last_msg_hlc, last_preview, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(conv_id) DO UPDATE SET
                title = excluded.title,
                current_epoch = MAX(conversations.current_epoch, excluded.current_epoch),
                pinned = excluded.pinned,
                muted = excluded.muted,
                unread_count = excluded.unread_count,
                last_msg_hlc = excluded.last_msg_hlc,
                last_preview = excluded.last_preview,
                updated_at = excluded.updated_at"
        }
        AppRestoreMode::MergeIntoCurrent => {
            "INSERT INTO conversations (
                conv_id, conv_type, title, current_epoch, pinned, muted,
                unread_count, last_msg_hlc, last_preview, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(conv_id) DO UPDATE SET
                current_epoch = MAX(conversations.current_epoch, excluded.current_epoch),
                last_preview = CASE WHEN excluded.last_msg_hlc > conversations.last_msg_hlc
                                    THEN excluded.last_preview ELSE conversations.last_preview END,
                last_msg_hlc = MAX(conversations.last_msg_hlc, excluded.last_msg_hlc),
                updated_at = MAX(conversations.updated_at, excluded.updated_at)"
        }
    };
    let mut stmt = tx
        .prepare(sql)
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    for (conv, preview) in tables.conversations.iter().zip(sealed_previews.iter()) {
        let changed = stmt
            .execute(params![
                conv.conv_id.as_bytes().as_slice(),
                conv.conv_type as i64,
                conv.title,
                conv.current_epoch as i64,
                i64::from(conv.pinned),
                i64::from(conv.muted),
                i64::from(conv.unread_count),
                conv.last_msg_hlc.as_u64() as i64,
                preview.as_deref(),
                conv.updated_at as i64,
            ])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if changed > 0 {
            imported += 1;
        }
    }
    Ok(imported)
}

pub(super) fn import_members_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
) -> BlinkResult<()> {
    let mut stmt = tx
        .prepare(
            "INSERT OR IGNORE INTO conversation_members (
                conv_id, device_id, role, last_read_hlc, joined_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    for m in &tables.conversation_members {
        stmt.execute(params![
            m.conv_id.as_bytes().as_slice(),
            m.device_id.as_bytes().as_slice(),
            m.role as i64,
            m.last_read_hlc.as_u64() as i64,
            m.joined_epoch as i64,
        ])
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    }
    Ok(())
}

pub(super) fn import_group_keys_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
    sealed_keys: &[Vec<u8>],
    mode: AppRestoreMode,
) -> BlinkResult<u64> {
    let mut imported = 0u64;
    let sql = match mode {
        AppRestoreMode::ReplaceIdentity => {
            "INSERT INTO group_keys (conv_id, epoch, sealed_key) VALUES (?1, ?2, ?3)
             ON CONFLICT(conv_id, epoch) DO UPDATE SET sealed_key = excluded.sealed_key"
        }
        AppRestoreMode::MergeIntoCurrent => {
            "INSERT OR IGNORE INTO group_keys (conv_id, epoch, sealed_key) VALUES (?1, ?2, ?3)"
        }
    };
    let mut stmt = tx
        .prepare(sql)
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    let mut prune_stmt = tx
        .prepare(
            "DELETE FROM group_keys
             WHERE conv_id = ?1
               AND epoch NOT IN (
                   SELECT epoch FROM group_keys
                   WHERE conv_id = ?1
                   ORDER BY epoch DESC
                   LIMIT ?2
               )",
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    for ((cid, epoch, _), sealed) in tables.group_keys.iter().zip(sealed_keys.iter()) {
        let changed = stmt
            .execute(params![cid.as_bytes().as_slice(), *epoch as i64, sealed])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if changed > 0 {
            imported += 1;
            prune_stmt
                .execute(params![
                    cid.as_bytes().as_slice(),
                    MAX_RETAINED_GROUP_EPOCHS as i64
                ])
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
        }
    }
    Ok(imported)
}

pub(super) fn import_clipboard_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
    sealed_previews: &[Vec<u8>],
    mode: AppRestoreMode,
) -> BlinkResult<u64> {
    let mut imported = 0u64;
    let sql = match mode {
        AppRestoreMode::ReplaceIdentity => {
            "INSERT OR REPLACE INTO clipboard_items (
                item_id, blake3_hash, source_device, content_type,
                preview_blob, blob_hash, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        }
        AppRestoreMode::MergeIntoCurrent => {
            "INSERT OR IGNORE INTO clipboard_items (
                item_id, blake3_hash, source_device, content_type,
                preview_blob, blob_hash, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        }
    };
    let mut stmt = tx
        .prepare(sql)
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    for (item, sealed) in tables.clipboard_items.iter().zip(sealed_previews.iter()) {
        let changed = stmt
            .execute(params![
                item.item_id.as_slice(),
                item.blake3_hash.as_slice(),
                item.source_device.as_bytes().as_slice(),
                item.content_type as i64,
                sealed,
                item.blob_hash.map(|b| b.to_vec()),
                item.created_at as i64,
            ])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if changed > 0 {
            imported += 1;
        }
    }
    tx.execute(
        "DELETE FROM clipboard_items
         WHERE rowid IN (
             SELECT rowid FROM clipboard_items
             ORDER BY created_at DESC, rowid DESC
             LIMIT -1 OFFSET ?1
         )",
        params![MAX_CLIPBOARD_ITEMS as i64],
    )
    .map_err(|e| BlinkError::Storage(e.to_string()))?;
    Ok(imported)
}

pub(super) fn import_totp_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
    sealed_payloads: &[Vec<u8>],
    mode: AppRestoreMode,
) -> BlinkResult<u64> {
    let mut imported = 0u64;
    for (entry, sealed) in tables.totp_entries.iter().zip(sealed_payloads.iter()) {
        if mode == AppRestoreMode::MergeIntoCurrent {
            let existing: Option<(i64, Vec<u8>)> = tx
                .query_row(
                    "SELECT updated_hlc, updated_by FROM totp_entries WHERE entry_id = ?1",
                    params![entry.id.as_slice()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            if let Some((cur_hlc, cur_by)) = existing {
                let incoming_key = (
                    entry.updated_at.as_u64(),
                    entry.updated_by.as_bytes().as_slice(),
                );
                let existing_key = (cur_hlc as u64, cur_by.as_slice());
                if incoming_key <= existing_key {
                    continue;
                }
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
                i64::from(entry.deleted),
                sealed,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        imported += 1;
    }
    Ok(imported)
}

pub(super) fn import_self_cluster_tx(
    tx: &Transaction<'_>,
    tables: &BackupCoreTables,
) -> BlinkResult<()> {
    let mut stmt = tx
        .prepare(
            "INSERT INTO self_cluster_roster (
                device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip,
                port, updated_hlc, revoked, actor_device_id
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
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
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    for entry in &tables.self_cluster_roster {
        stmt.execute(params![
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
        ])
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
    }
    Ok(())
}
