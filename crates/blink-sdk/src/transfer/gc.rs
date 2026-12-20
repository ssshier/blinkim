use super::{part_path_for, remove_file_and_measure, sweep_part_dir};
use crate::BlinkClient;
use blink_core::{current_wall_ms, BlinkResult, BlobGcReport, BlobStorageStats};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

impl BlinkClient {
    pub fn blob_storage_stats(&self) -> BlinkResult<BlobStorageStats> {
        self.store.blob_storage_stats()
    }

    pub fn set_blob_thumb_path(
        &self,
        blake3_hash: &[u8; 32],
        thumb_path: Option<&str>,
    ) -> BlinkResult<()> {
        self.store.set_blob_thumb_path(blake3_hash, thumb_path)
    }

    /// Garbage-collect unreferenced managed blobs older than `min_orphan_age_secs`, enforce the
    /// optional `max_managed_bytes` LRU quota (`0` disables quota eviction), and sweep stale
    /// `.blinkpart` files. External blobs (`is_managed = false`) are never deleted.
    pub fn run_blob_gc(
        &self,
        max_managed_bytes: u64,
        min_orphan_age_secs: u64,
    ) -> BlinkResult<BlobGcReport> {
        let mut report = BlobGcReport::default();
        let active: HashSet<[u8; 32]> = self.active_downloads.lock().keys().copied().collect();
        let cutoff_ms = current_wall_ms().saturating_sub(min_orphan_age_secs.saturating_mul(1000));

        // 1. Delete unreferenced managed blobs older than cutoff.
        let orphans = self.store.list_unreferenced_managed_blobs(cutoff_ms)?;
        let mut deleted_hashes = Vec::new();
        for row in orphans {
            if active.contains(&row.blake3_hash) {
                continue;
            }
            if let Some(ref lp) = row.local_path {
                let p = Path::new(lp);
                self.evict_send_file_cache(&row.blake3_hash);
                if let Some(sz) = remove_file_and_measure(p) {
                    report.freed_bytes = report.freed_bytes.saturating_add(sz);
                }
                if let Some(sz) = remove_file_and_measure(&part_path_for(p)) {
                    report.removed_part_files += 1;
                    report.freed_bytes = report.freed_bytes.saturating_add(sz);
                }
            }
            self.remove_managed_thumb(&row.blake3_hash, row.thumb_path.as_deref(), &mut report);
            deleted_hashes.push(row.blake3_hash);
            report.removed_orphan_blobs += 1;
        }
        self.store.delete_blobs_batch(&deleted_hashes)?;

        // 2. Enforce managed-cache quota via LRU eviction (preserving DB metadata for re-download).
        if max_managed_bytes > 0 {
            let managed = self.store.list_oldest_managed_blobs()?;
            let mut total_bytes: u64 = managed
                .iter()
                .filter(|r| r.local_path.is_some())
                .map(|r| r.size_bytes)
                .sum();
            for row in managed {
                if total_bytes <= max_managed_bytes {
                    break;
                }
                if active.contains(&row.blake3_hash) {
                    continue;
                }
                if let Some(ref lp) = row.local_path {
                    let p = Path::new(lp);
                    self.evict_send_file_cache(&row.blake3_hash);
                    if let Some(sz) = remove_file_and_measure(p) {
                        report.freed_bytes = report.freed_bytes.saturating_add(sz);
                    }
                    if let Some(sz) = remove_file_and_measure(&part_path_for(p)) {
                        report.removed_part_files += 1;
                        report.freed_bytes = report.freed_bytes.saturating_add(sz);
                    }
                    total_bytes = total_bytes.saturating_sub(row.size_bytes);
                }
                self.remove_managed_thumb(
                    &row.blake3_hash,
                    row.thumb_path.as_deref(),
                    &mut report,
                );
                self.store.clear_blob_local_path(&row.blake3_hash)?;
                report.evicted_quota_blobs += 1;
            }
        }

        // 3. Remove stale orphan `.blinkpart` files on disk.
        let (parts_removed, parts_freed) = self.cleanup_orphan_part_files(min_orphan_age_secs);
        report.removed_part_files += parts_removed;
        report.freed_bytes = report.freed_bytes.saturating_add(parts_freed);

        if report.removed_orphan_blobs > 0 || report.evicted_quota_blobs > 0 {
            let _ = self.store.incremental_vacuum(64);
        }
        Ok(report)
    }

    fn remove_managed_thumb(
        &self,
        blake3_hash: &[u8; 32],
        thumb_path: Option<&str>,
        report: &mut BlobGcReport,
    ) {
        if let Some(tp) = thumb_path {
            if let Some(sz) = remove_file_and_measure(Path::new(tp)) {
                report.removed_thumb_files += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(sz);
                return;
            }
        }
        if self.config.data_dir != ":memory:" {
            let default_thumb = self
                .data_dir()
                .join("thumbs")
                .join(format!("{}.jpg", hex::encode(blake3_hash)));
            if let Some(sz) = remove_file_and_measure(&default_thumb) {
                report.removed_thumb_files += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(sz);
            }
        }
    }

    pub(crate) fn cleanup_orphan_part_files(&self, min_age_secs: u64) -> (u64, u64) {
        if self.config.data_dir == ":memory:" {
            return (0, 0);
        }
        let active_parts: HashSet<PathBuf> = self
            .active_downloads
            .lock()
            .values()
            .map(|dl| dl.part_path.clone())
            .collect();
        let min_age = Duration::from_secs(min_age_secs);
        let now = SystemTime::now();
        let mut removed = 0u64;
        let mut freed = 0u64;
        sweep_part_dir(
            &self.blobs_dir(),
            1,
            min_age,
            now,
            &active_parts,
            &mut removed,
            &mut freed,
        );
        sweep_part_dir(
            &self.downloads_dir(),
            1,
            min_age,
            now,
            &active_parts,
            &mut removed,
            &mut freed,
        );
        (removed, freed)
    }

}
