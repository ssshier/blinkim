//! Live file transfer rate estimation state.

/// Matches `blink_sdk::DEFAULT_CHUNK_SIZE` for live transfer rate estimates.
pub(crate) const TRANSFER_CHUNK_BYTES: u64 = blink_sdk::DEFAULT_CHUNK_SIZE as u64;

#[derive(Clone, Copy, Debug)]
pub struct TransferStat {
    pub received_chunks: u32,
    pub total_chunks: u32,
    pub last_chunks: u32,
    pub last_at: std::time::Instant,
    pub bytes_per_sec: Option<f64>,
}

pub(crate) fn update_transfer_stat(
    prev: Option<&TransferStat>,
    received_chunks: u32,
    total_chunks: u32,
    now: std::time::Instant,
) -> TransferStat {
    match prev {
        Some(p) => {
            let dt = now.saturating_duration_since(p.last_at).as_secs_f64();
            if dt >= 0.15 && received_chunks > p.last_chunks {
                let delta_bytes = (received_chunks - p.last_chunks) as u64 * TRANSFER_CHUNK_BYTES;
                let inst = delta_bytes as f64 / dt;
                let smoothed = match p.bytes_per_sec {
                    Some(old) => old * 0.6 + inst * 0.4,
                    None => inst,
                };
                TransferStat {
                    received_chunks,
                    total_chunks,
                    last_chunks: received_chunks,
                    last_at: now,
                    bytes_per_sec: Some(smoothed),
                }
            } else {
                TransferStat {
                    received_chunks,
                    total_chunks,
                    last_chunks: p.last_chunks,
                    last_at: p.last_at,
                    bytes_per_sec: p.bytes_per_sec,
                }
            }
        }
        None => TransferStat {
            received_chunks,
            total_chunks,
            last_chunks: received_chunks,
            last_at: now,
            bytes_per_sec: None,
        },
    }
}
