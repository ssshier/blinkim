use blink_core::{BlinkError, BlinkResult};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub(super) const BACKUP_BLOB_SLICE_BYTES: usize = 512 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct BackupBlobSlice {
    pub blake3_hash: [u8; 32],
    pub offset: u64,
    pub data: Vec<u8>,
}

pub(super) struct StagedBlobFile {
    pub path: PathBuf,
    pub file: File,
    pub hasher: blake3::Hasher,
    pub bytes_written: u64,
}

/// Write a managed blob file into `writer` in 512 KiB `BlobFileSlice` frames.
pub(super) fn stream_blob_file<F>(
    path: &Path,
    blake3_hash: [u8; 32],
    mut emit_slice: F,
) -> BlinkResult<u64>
where
    F: FnMut(&BackupBlobSlice) -> BlinkResult<()>,
{
    let mut file = File::open(path)
        .map_err(|e| BlinkError::Storage(format!("open blob for backup failed: {e}")))?;
    let mut buf = vec![0u8; BACKUP_BLOB_SLICE_BYTES];
    let mut offset = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| BlinkError::Storage(format!("read blob for backup failed: {e}")))?;
        if n == 0 {
            break;
        }
        let slice = BackupBlobSlice {
            blake3_hash,
            offset,
            data: buf[..n].to_vec(),
        };
        emit_slice(&slice)?;
        offset += n as u64;
    }
    Ok(offset)
}

/// Append an incoming `BlobFileSlice` to its temporary staging file inside `temp_dir`,
/// strictly keyed by `hex(blake3_hash)` to prevent path traversal.
pub(super) fn append_staged_blob_slice(
    temp_dir: &Path,
    staged: &mut HashMap<[u8; 32], StagedBlobFile>,
    slice: &BackupBlobSlice,
) -> BlinkResult<()> {
    let entry = match staged.get_mut(&slice.blake3_hash) {
        Some(e) => e,
        None => {
            fs::create_dir_all(temp_dir)
                .map_err(|e| BlinkError::Storage(format!("create blob staging dir failed: {e}")))?;
            let path = temp_dir.join(format!("{}.tmp", hex::encode(slice.blake3_hash)));
            let file = File::create(&path)
                .map_err(|e| BlinkError::Storage(format!("create staged blob failed: {e}")))?;
            staged.entry(slice.blake3_hash).or_insert(StagedBlobFile {
                path,
                file,
                hasher: blake3::Hasher::new(),
                bytes_written: 0,
            })
        }
    };
    if slice.offset != entry.bytes_written {
        return Err(BlinkError::Crypto(format!(
            "out-of-order blob slice offset: expected {}, got {}",
            entry.bytes_written, slice.offset
        )));
    }
    entry
        .file
        .write_all(&slice.data)
        .map_err(|e| BlinkError::Storage(format!("write staged blob slice failed: {e}")))?;
    entry.hasher.update(&slice.data);
    entry.bytes_written += slice.data.len() as u64;
    Ok(())
}

/// Verify the BLAKE3 digest of every staged blob file, flush to disk, and return
/// the map `blake3_hash -> temp_path`.
pub(super) fn finalize_and_verify_staged_blobs(
    staged: HashMap<[u8; 32], StagedBlobFile>,
) -> BlinkResult<HashMap<[u8; 32], PathBuf>> {
    let mut verified = HashMap::with_capacity(staged.len());
    for (hash, mut entry) in staged {
        let _ = entry.file.flush();
        let _ = entry.file.sync_all();
        let actual = *entry.hasher.finalize().as_bytes();
        if actual != hash {
            let _ = fs::remove_file(&entry.path);
            return Err(BlinkError::Crypto(format!(
                "restored blob BLAKE3 mismatch for {}",
                hex::encode(hash)
            )));
        }
        verified.insert(hash, entry.path);
    }
    Ok(verified)
}

/// Check the first 8 bytes of `path` to determine if it is a `BLINKBK1` or `BLINKBK2` file.
pub(super) fn sniff_backup_magic(path: &Path) -> BlinkResult<[u8; 8]> {
    let mut file = File::open(path)
        .map_err(|e| BlinkError::Storage(format!("open backup archive failed: {e}")))?;
    let len = file
        .seek(SeekFrom::End(0))
        .map_err(|e| BlinkError::Storage(format!("stat backup archive failed: {e}")))?;
    if len < 8 {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: truncated header".into(),
        ));
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|e| BlinkError::Storage(format!("seek backup archive failed: {e}")))?;
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)
        .map_err(|e| BlinkError::Storage(format!("read backup header failed: {e}")))?;
    Ok(magic)
}

/// Clean up leftover `.restore_staging_*` directories from interrupted offline restores.
pub(crate) fn cleanup_stale_restore_staging(data_dir: &Path) {
    let Ok(entries) = fs::read_dir(data_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let s = name.to_string_lossy();
        if s.starts_with(".restore_staging_") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
