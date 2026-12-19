//! Comprehensive 5-layer performance benchmark suite for BlinkIM.
//!
//! Covers:
//! - `crypto/*`: BLAKE3 hashing, in-place vs allocating 1 MiB chunk AEAD, 256 B envelope + Ed25519
//! - `store/*`: encrypted 10k insert + disk footprint, cold open + async FTS5 hydration,
//!   denormalized conversation listing, paged messages w/ reactions, FTS5 search, batch blob
//!   lookup, 4-thread concurrent R/W/search, and 1k orphan blob GC
//! - `net/*`: loopback QUIC `BlobChunkRaw` vs `bincode` `ChunkData` (64 MiB), control-stream
//!   priority latency under 64 MiB blob load
//! - `sdk/*` & `ffi/*`: E2E 16 MiB / 64 MiB transfer, 32 MiB @ 50% cross-restart resume,
//!   10-member encrypted group fanout, and `FfiBlinkClient::list_messages` (100 file messages)
//! - `app/*`: 4K PNG -> 768px JPEG thumbnail cold decode vs warm cached JPEG repeat decode

use blink_app::decode_thumbnail_for_bench;
use blink_core::{
    current_wall_ms, BlinkEvent, BlobFrame, BlobRecord, ControlFrame, ConversationId,
    ConversationSummary, ConversationType, DeliveryState, DeviceId, DeviceInfo, HlcClock,
    MemberRole, MessageBody, MessageId, MessageView, MsgType, PlatformOs, TrustLevel,
    DEFAULT_AUTO_DOWNLOAD_LIMIT, DEFAULT_CHUNK_SIZE, PROTOCOL_VERSION,
};
use blink_crypto::{
    aead_decrypt, aead_encrypt, hash_stream, DeviceIdentity, FileChunkCipher, StoredIdentitySecret,
};
use blink_ffi::{FfiBlinkClient, FfiBlinkConfig, FfiBlinkError, FfiPlatformAdapters};
use blink_net::{BlinkNetNode, NetInbound, BLOB_CHANNEL_CAPACITY, CONTROL_CHANNEL_CAPACITY};
use blink_sdk::{BlinkClient, BlinkConfig, MemoryAdapters, PlatformAdapters};
use blink_store::{BlinkStore, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::hint::black_box;
use std::io::Cursor;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc, Semaphore};

const MIB: f64 = 1024.0 * 1024.0;
const DEFAULT_REGRESSION_THRESHOLD_PCT: f64 = 15.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BenchReport {
    schema_version: i32,
    protocol_version: u16,
    chunk_size_bytes: usize,
    mode: String,
    timestamp_ms: u64,
    results: Vec<BenchResult>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct BenchResult {
    name: String,
    warmup: usize,
    iterations: usize,
    min_ms: f64,
    mean_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    ops_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mb_per_sec: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    extra: BTreeMap<String, String>,
}

struct Cli {
    full: bool,
    filter: Option<String>,
    json_out: Option<PathBuf>,
    markdown_out: Option<PathBuf>,
    compare: Option<PathBuf>,
    threshold_pct: f64,
}

impl Cli {
    fn parse() -> Self {
        let mut cli = Self {
            full: false,
            filter: None,
            json_out: None,
            markdown_out: None,
            compare: None,
            threshold_pct: DEFAULT_REGRESSION_THRESHOLD_PCT,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--quick" => cli.full = false,
                "--full" => cli.full = true,
                "--filter" => cli.filter = Some(args.next().expect("--filter requires a pattern")),
                "--json" => {
                    cli.json_out = Some(PathBuf::from(args.next().expect("--json requires a path")))
                }
                "--markdown" => {
                    cli.markdown_out = Some(PathBuf::from(
                        args.next().expect("--markdown requires a path"),
                    ))
                }
                "--compare" => {
                    cli.compare =
                        Some(PathBuf::from(args.next().expect("--compare requires a path")))
                }
                "--threshold" => {
                    cli.threshold_pct = args
                        .next()
                        .expect("--threshold requires a percentage")
                        .parse()
                        .expect("invalid --threshold float");
                }
                "-h" | "--help" => {
                    eprintln!(
                        "Usage: blink-bench [--quick|--full] [--filter <pat>] [--json <path>] [--markdown <path>] [--compare <baseline.json>] [--threshold <pct>]"
                    );
                    std::process::exit(0);
                }
                other => {
                    eprintln!("Unknown argument: {other}");
                    std::process::exit(1);
                }
            }
        }
        cli
    }

    fn matches(&self, name: &str) -> bool {
        self.filter
            .as_deref()
            .is_none_or(|pat| name.contains(pat))
    }

    fn iters(&self, quick: usize, full: usize) -> usize {
        if self.full {
            full
        } else {
            quick
        }
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "blink-bench-{prefix}-{}-{}",
            std::process::id(),
            uuid::Uuid::now_v7()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0) * (sorted.len().saturating_sub(1)) as f64).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn summarize(
    name: &str,
    warmup: usize,
    samples_ms: &[f64],
    ops_per_iter: Option<f64>,
    bytes_per_iter: Option<f64>,
    extra: BTreeMap<String, String>,
) -> BenchResult {
    let mut sorted = samples_ms.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len().max(1) as f64;
    let sum: f64 = sorted.iter().sum();
    let mean_ms = sum / n;
    let p50_ms = percentile(&sorted, 50.0);
    let min_ms = sorted.first().copied().unwrap_or(0.0);
    let max_ms = sorted.last().copied().unwrap_or(0.0);
    let p95_ms = percentile(&sorted, 95.0);
    let p99_ms = percentile(&sorted, 99.0);
    let mean_secs = (mean_ms / 1000.0).max(1e-9);
    let ops_per_sec = ops_per_iter.map(|ops| ops / mean_secs);
    let mb_per_sec = bytes_per_iter.map(|bytes| (bytes / MIB) / mean_secs);
    BenchResult {
        name: name.to_string(),
        warmup,
        iterations: samples_ms.len(),
        min_ms,
        mean_ms,
        p50_ms,
        p95_ms,
        p99_ms,
        max_ms,
        ops_per_sec,
        mb_per_sec,
        extra,
    }
}

fn run_sync<F: FnMut()>(
    cli: &Cli,
    out: &mut Vec<BenchResult>,
    name: &str,
    warmup: usize,
    iterations: usize,
    ops_per_iter: Option<f64>,
    bytes_per_iter: Option<f64>,
    extra: BTreeMap<String, String>,
    mut f: F,
) {
    if !cli.matches(name) {
        return;
    }
    for _ in 0..warmup {
        f();
    }
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let t0 = Instant::now();
        f();
        samples.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let res = summarize(name, warmup, &samples, ops_per_iter, bytes_per_iter, extra);
    print_row(&res);
    out.push(res);
}

fn make_deterministic_bytes(len: usize, seed: u8) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    let mut x = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA076_1D64_78BD_642F;
    for chunk in buf.chunks_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let bytes = x.to_le_bytes();
        chunk.copy_from_slice(&bytes[..chunk.len()]);
    }
    buf
}

fn print_header() {
    println!(
        "{:<44} {:>5} {:>9} {:>9} {:>9} {:>11} {:>10}  {}",
        "Benchmark", "Iters", "p50 (ms)", "p95 (ms)", "mean (ms)", "ops/s", "MiB/s", "Extra"
    );
}

fn print_row(r: &BenchResult) {
    let ops = r
        .ops_per_sec
        .map(|v| format!("{v:.1}"))
        .unwrap_or_else(|| "-".into());
    let mb = r
        .mb_per_sec
        .map(|v| format!("{v:.1}"))
        .unwrap_or_else(|| "-".into());
    let extra = r
        .extra
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(" ");
    println!(
        "{:<44} {:>5} {:>9.3} {:>9.3} {:>9.3} {:>11} {:>10}  {}",
        r.name, r.iterations, r.p50_ms, r.p95_ms, r.mean_ms, ops, mb, extra
    );
}

fn render_markdown(report: &BenchReport) -> String {
    let mut md = String::new();
    md.push_str(&format!(
        "# BlinkIM Benchmark Report (`{}`)\n\n",
        report.mode
    ));
    md.push_str(&format!(
        "- Schema v{}, Protocol v{}, Chunk size: {} KiB\n\n",
        report.schema_version,
        report.protocol_version,
        report.chunk_size_bytes / 1024
    ));
    md.push_str("| Benchmark | Iters | min (ms) | p50 (ms) | p95 (ms) | p99 (ms) | mean (ms) | ops/s | MiB/s | Extra |\n");
    md.push_str("|---|---:|---:|---:|---:|---:|---:|---:|---:|---|\n");
    for r in &report.results {
        let ops = r
            .ops_per_sec
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        let mb = r
            .mb_per_sec
            .map(|v| format!("{v:.1}"))
            .unwrap_or_else(|| "-".into());
        let extra = r
            .extra
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(", ");
        md.push_str(&format!(
            "| `{}` | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {} | {} | {} |\n",
            r.name,
            r.iterations,
            r.min_ms,
            r.p50_ms,
            r.p95_ms,
            r.p99_ms,
            r.mean_ms,
            ops,
            mb,
            extra
        ));
    }
    md
}

// ============================================================================
// 1. Crypto benchmarks
// ============================================================================

fn bench_crypto(cli: &Cli, out: &mut Vec<BenchResult>) {
    if ![
        "crypto/blake3_64mib",
        "crypto/chunk_encrypt_in_place_1mib",
        "crypto/chunk_encrypt_alloc_1mib",
        "crypto/chunk_decrypt_in_place_1mib",
        "crypto/chunk_decrypt_alloc_1mib",
        "crypto/msg_envelope_256b_aead_ed25519",
    ]
    .iter()
    .any(|n| cli.matches(n))
    {
        return;
    }

    if cli.matches("crypto/blake3_64mib") {
        let data = make_deterministic_bytes(64 * 1024 * 1024, 1);
        run_sync(
            cli,
            out,
            "crypto/blake3_64mib",
            1,
            cli.iters(5, 15),
            None,
            Some(data.len() as f64),
            BTreeMap::new(),
            || {
                let res = hash_stream(Cursor::new(black_box(&data)), DEFAULT_CHUNK_SIZE).unwrap();
                black_box(res);
            },
        );
    }

    let plain_1m = make_deterministic_bytes(DEFAULT_CHUNK_SIZE, 2);
    let cipher = FileChunkCipher::new([0x42u8; 32], [0x99u8; 32]);
    let mut scratch = Vec::with_capacity(DEFAULT_CHUNK_SIZE + 16);
    let mut idx = 0u32;

    run_sync(
        cli,
        out,
        "crypto/chunk_encrypt_in_place_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            scratch.clear();
            scratch.extend_from_slice(&plain_1m);
            let nonce = cipher.encrypt_chunk_in_place(idx, &mut scratch).unwrap();
            black_box(nonce);
            black_box(scratch.len());
            idx = idx.wrapping_add(1);
        },
    );

    run_sync(
        cli,
        out,
        "crypto/chunk_encrypt_alloc_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            let res = cipher.encrypt_chunk(idx, black_box(&plain_1m)).unwrap();
            black_box(res);
            idx = idx.wrapping_add(1);
        },
    );

    let (nonce_1m, ct_1m) = cipher.encrypt_chunk(7, &plain_1m).unwrap();
    run_sync(
        cli,
        out,
        "crypto/chunk_decrypt_in_place_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            scratch.clear();
            scratch.extend_from_slice(&ct_1m);
            cipher
                .decrypt_chunk_in_place(7, &nonce_1m, &mut scratch)
                .unwrap();
            black_box(scratch.len());
        },
    );

    run_sync(
        cli,
        out,
        "crypto/chunk_decrypt_alloc_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            let res = cipher
                .decrypt_chunk(7, &nonce_1m, black_box(&ct_1m))
                .unwrap();
            black_box(res);
        },
    );

    if cli.matches("crypto/msg_envelope_256b_aead_ed25519") {
        let id = DeviceIdentity::generate();
        let pub_key = id.ed25519_public();
        let key = [0x17u8; 32];
        let aad = b"blinkim.bench.v2";
        let payload = make_deterministic_bytes(256, 3);
        let batch = 200usize;
        run_sync(
            cli,
            out,
            "crypto/msg_envelope_256b_aead_ed25519",
            3,
            cli.iters(25, 100),
            Some(batch as f64),
            Some((batch * 256) as f64),
            BTreeMap::from([("batch".into(), batch.to_string())]),
            || {
                for _ in 0..batch {
                    let (nonce, ct) = aead_encrypt(&key, aad, black_box(&payload)).unwrap();
                    let sig = id.sign(&ct);
                    DeviceIdentity::verify(&pub_key, &ct, &sig).unwrap();
                    let pt = aead_decrypt(&key, &nonce, aad, &ct).unwrap();
                    black_box(pt);
                }
            },
        );
    }
}

// ============================================================================
// 2. Store benchmarks
// ============================================================================

fn device_info_from_identity(id: &DeviceIdentity, name: &str, trust: TrustLevel) -> DeviceInfo {
    DeviceInfo {
        device_id: id.device_id(),
        nickname: name.to_string(),
        ed25519_pub: id.ed25519_public(),
        x25519_pub: id.x25519_public(),
        trust_level: trust,
        is_self: false,
        os: PlatformOs::current(),
        last_ip: Some("127.0.0.1".into()),
        port: 0,
        last_seen_at: current_wall_ms(),
        online: true,
    }
}

fn populate_10k_store(db_path: &Path, key: [u8; 32]) -> (ConversationId, DeviceId, Vec<[u8; 32]>) {
    let store = BlinkStore::open_with_key(db_path, key).unwrap();
    let self_id = DeviceIdentity::generate();
    let peer_a = DeviceIdentity::generate();
    let peer_b = DeviceIdentity::generate();
    let peer_c = DeviceIdentity::generate();
    for (idx, id) in [&self_id, &peer_a, &peer_b, &peer_c].iter().enumerate() {
        let mut info = device_info_from_identity(id, &format!("Dev-{idx}"), TrustLevel::Verified);
        info.is_self = idx == 0;
        store.upsert_device(&info).unwrap();
    }
    let clock = HlcClock::new();
    let mut primary_conv = ConversationId([0u8; 32]);
    let mut conv_ids = Vec::with_capacity(100);
    for c in 0..100usize {
        let peer = DeviceIdentity::generate();
        let info = device_info_from_identity(&peer, &format!("Peer-{c:03}"), TrustLevel::Verified);
        store.upsert_device(&info).unwrap();
        let cid = ConversationId::direct_chat(self_id.device_id(), peer.device_id());
        if c == 0 {
            primary_conv = cid;
        }
        store
            .upsert_conversation(&ConversationSummary {
                conv_id: cid,
                conv_type: ConversationType::Chat,
                title: format!("Peer-{c:03}"),
                current_epoch: 1,
                pinned: c < 3,
                muted: false,
                unread_count: (c % 5) as u32,
                last_msg_hlc: clock.now(),
                last_preview: None,
                updated_at: current_wall_ms(),
            })
            .unwrap();
        store
            .add_conversation_member(cid, self_id.device_id(), MemberRole::Owner, 1)
            .unwrap();
        store
            .add_conversation_member(cid, peer.device_id(), MemberRole::Member, 1)
            .unwrap();
        conv_ids.push(cid);
    }

    let mut recent_msg_ids = Vec::new();
    for i in 0..10_000usize {
        let cid = if i < 2_000 {
            primary_conv
        } else {
            conv_ids[i % conv_ids.len()]
        };
        let text = if i % 97 == 0 {
            format!("Release v2.0-rc1 C++20/SQLite-FTS5 build_id=bench-{i:05} alpha-needle")
        } else {
            format!("Encrypted LAN message #{i:05} payload verifying steady throughput and search")
        };
        let msg_id = MessageId::new();
        let msg = MessageView {
            msg_id,
            conv_id: cid,
            sender_id: if i % 2 == 0 {
                self_id.device_id()
            } else {
                peer_a.device_id()
            },
            hlc_ts: clock.now(),
            epoch: 1,
            msg_type: MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text,
                mentions: Vec::new(),
            },
            state: DeliveryState::Delivered,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };
        store.insert_message(&msg, false).unwrap();
        if cid == primary_conv && i >= 1_900 {
            recent_msg_ids.push(msg_id);
        }
    }

    for mid in recent_msg_ids {
        let _ = store.add_reaction(mid, peer_a.device_id(), "👍");
        let _ = store.add_reaction(mid, peer_b.device_id(), "🔥");
        let _ = store.add_reaction(mid, peer_c.device_id(), "🎉");
    }

    let mut blob_hashes = Vec::with_capacity(200);
    for i in 0..200usize {
        let mut h = [0u8; 32];
        h[..8].copy_from_slice(&(i as u64).to_le_bytes());
        h[8] = 0x5A;
        store
            .upsert_blob(&BlobRecord {
                blake3_hash: h,
                file_name: format!("file-{i:03}.bin"),
                size_bytes: (i as u64 + 1) * 4096,
                mime_type: "application/octet-stream".into(),
                local_path: Some(format!("/tmp/nonexistent-{i:03}.bin")),
                received_chunks: 1,
                total_chunks: 1,
            })
            .unwrap();
        blob_hashes.push(h);
    }

    store.wait_fts_ready();
    (primary_conv, self_id.device_id(), blob_hashes)
}

fn bench_store(cli: &Cli, out: &mut Vec<BenchResult>) {
    let any_store = [
        "store/insert_encrypted_10k",
        "store/cold_open_10k_nonblocking",
        "store/cold_open_10k_fts_ready",
        "store/list_conversations_100",
        "store/list_messages_page_100_with_reactions",
        "store/fts_search_10k_normal",
        "store/fts_search_10k_punctuation",
        "store/find_blobs_batch_100",
        "store/find_blob_single_x100",
        "store/concurrent_rw_search_4t",
        "store/gc_1k_orphans",
    ]
    .iter()
    .any(|n| cli.matches(n));
    if !any_store {
        return;
    }

    let key = [0x33u8; 32];
    let dir = TempDir::new("store");

    if cli.matches("store/insert_encrypted_10k") {
        let iters = cli.iters(1, 3);
        let mut samples = Vec::with_capacity(iters);
        let mut last_db_bytes = 0u64;
        let mut last_wal_bytes = 0u64;
        for it in 0..iters {
            let db = dir.path().join(format!("ins-{it}.db"));
            let store = BlinkStore::open_with_key(&db, key).unwrap();
            let self_id = DeviceIdentity::generate();
            let cid = ConversationId::self_cluster(self_id.device_id().as_bytes());
            let clock = HlcClock::new();
            store
                .upsert_conversation(&ConversationSummary {
                    conv_id: cid,
                    conv_type: ConversationType::SelfCluster,
                    title: "Self".into(),
                    current_epoch: 1,
                    pinned: true,
                    muted: false,
                    unread_count: 0,
                    last_msg_hlc: clock.now(),
                    last_preview: None,
                    updated_at: current_wall_ms(),
                })
                .unwrap();
            let t0 = Instant::now();
            for i in 0..10_000usize {
                let msg = MessageView {
                    msg_id: MessageId::new(),
                    conv_id: cid,
                    sender_id: self_id.device_id(),
                    hlc_ts: clock.now(),
                    epoch: 1,
                    msg_type: MsgType::Text,
                    reply_to_id: None,
                    body: MessageBody::Text {
                        text: format!("Benchmark encrypted message payload #{i:05}"),
                        mentions: Vec::new(),
                    },
                    state: DeliveryState::Sent,
                    edited_at: None,
                    deleted_at: None,
                    reactions: BTreeMap::new(),
                };
                store.insert_message(&msg, false).unwrap();
            }
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            drop(store);
            last_db_bytes = std::fs::metadata(&db).map(|m| m.len()).unwrap_or(0);
            let wal = PathBuf::from(format!("{}-wal", db.display()));
            last_wal_bytes = std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
            let _ = std::fs::remove_file(&db);
            let _ = std::fs::remove_file(&wal);
        }
        let total = last_db_bytes + last_wal_bytes;
        let extra = BTreeMap::from([
            ("db_kib".into(), format!("{:.1}", last_db_bytes as f64 / 1024.0)),
            ("wal_kib".into(), format!("{:.1}", last_wal_bytes as f64 / 1024.0)),
            ("bytes_per_msg".into(), format!("{:.1}", total as f64 / 10_000.0)),
        ]);
        let res = summarize(
            "store/insert_encrypted_10k",
            0,
            &samples,
            Some(10_000.0),
            None,
            extra,
        );
        print_row(&res);
        out.push(res);
    }

    let need_shared = [
        "store/cold_open_10k_nonblocking",
        "store/cold_open_10k_fts_ready",
        "store/list_conversations_100",
        "store/list_messages_page_100_with_reactions",
        "store/fts_search_10k_normal",
        "store/fts_search_10k_punctuation",
        "store/find_blobs_batch_100",
        "store/find_blob_single_x100",
        "store/concurrent_rw_search_4t",
    ]
    .iter()
    .any(|n| cli.matches(n));

    if need_shared {
        let shared_db = dir.path().join("shared-10k.db");
        let (primary_conv, self_dev_id, blob_hashes) = populate_10k_store(&shared_db, key);

        if cli.matches("store/cold_open_10k_nonblocking")
            || cli.matches("store/cold_open_10k_fts_ready")
        {
            let iters = cli.iters(5, 12);
            let mut open_samples = Vec::with_capacity(iters);
            let mut fts_samples = Vec::with_capacity(iters);
            let mut immediate_ready_cnt = 0usize;
            for _ in 0..iters {
                let t0 = Instant::now();
                let st = BlinkStore::open_with_key(&shared_db, key).unwrap();
                let open_ms = t0.elapsed().as_secs_f64() * 1000.0;
                if st.is_fts_ready() {
                    immediate_ready_cnt += 1;
                }
                st.wait_fts_ready();
                let fts_ms = t0.elapsed().as_secs_f64() * 1000.0;
                open_samples.push(open_ms);
                fts_samples.push(fts_ms);
                drop(st);
            }
            if cli.matches("store/cold_open_10k_nonblocking") {
                let extra = BTreeMap::from([(
                    "async_deferred".into(),
                    format!("{}/{iters}", iters - immediate_ready_cnt),
                )]);
                let res = summarize(
                    "store/cold_open_10k_nonblocking",
                    0,
                    &open_samples,
                    Some(1.0),
                    None,
                    extra,
                );
                print_row(&res);
                out.push(res);
            }
            if cli.matches("store/cold_open_10k_fts_ready") {
                let res = summarize(
                    "store/cold_open_10k_fts_ready",
                    0,
                    &fts_samples,
                    Some(1.0),
                    None,
                    BTreeMap::new(),
                );
                print_row(&res);
                out.push(res);
            }
        }

        let store = Arc::new(BlinkStore::open_with_key(&shared_db, key).unwrap());
        store.wait_fts_ready();

        run_sync(
            cli,
            out,
            "store/list_conversations_100",
            5,
            cli.iters(40, 150),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let list = store.list_conversations().unwrap();
                assert_eq!(list.len(), 100);
                black_box(list);
            },
        );

        run_sync(
            cli,
            out,
            "store/list_messages_page_100_with_reactions",
            5,
            cli.iters(40, 150),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let page = store.list_messages(primary_conv, None, 100).unwrap();
                assert_eq!(page.len(), 100);
                black_box(page);
            },
        );

        run_sync(
            cli,
            out,
            "store/fts_search_10k_normal",
            5,
            cli.iters(40, 150),
            Some(1.0),
            None,
            BTreeMap::new(),
            || {
                let hits = store.search_messages("throughput", 50).unwrap();
                assert!(!hits.is_empty());
                black_box(hits);
            },
        );

        run_sync(
            cli,
            out,
            "store/fts_search_10k_punctuation",
            5,
            cli.iters(40, 150),
            Some(1.0),
            None,
            BTreeMap::new(),
            || {
                let hits = store.search_messages("C++20/SQLite-FTS5", 50).unwrap();
                assert!(!hits.is_empty());
                black_box(hits);
            },
        );

        let query_hashes = &blob_hashes[..100];
        run_sync(
            cli,
            out,
            "store/find_blobs_batch_100",
            5,
            cli.iters(50, 200),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let map = store.find_blobs_batch(query_hashes).unwrap();
                assert_eq!(map.len(), 100);
                black_box(map);
            },
        );

        run_sync(
            cli,
            out,
            "store/find_blob_single_x100",
            5,
            cli.iters(50, 200),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let mut found = 0usize;
                for h in query_hashes {
                    if store.find_blob(h).unwrap().is_some() {
                        found += 1;
                    }
                }
                assert_eq!(found, 100);
                black_box(found);
            },
        );

        if cli.matches("store/concurrent_rw_search_4t") {
            let iters = cli.iters(3, 8);
            let ops_per_thread = cli.iters(40, 100);
            let mut samples = Vec::with_capacity(iters);
            let clock = Arc::new(HlcClock::new());
            for _ in 0..iters {
                let t0 = Instant::now();
                std::thread::scope(|scope| {
                    // 1 writer
                    let st = store.clone();
                    let clk = clock.clone();
                    scope.spawn(move || {
                        for i in 0..ops_per_thread {
                            let msg = MessageView {
                                msg_id: MessageId::new(),
                                conv_id: primary_conv,
                                sender_id: self_dev_id,
                                hlc_ts: clk.now(),
                                epoch: 1,
                                msg_type: MsgType::Text,
                                reply_to_id: None,
                                body: MessageBody::Text {
                                    text: format!("concurrent write #{i} alpha-needle"),
                                    mentions: Vec::new(),
                                },
                                state: DeliveryState::Sent,
                                edited_at: None,
                                deleted_at: None,
                                reactions: BTreeMap::new(),
                            };
                            st.insert_message(&msg, false).unwrap();
                        }
                    });
                    // 2 readers
                    for _ in 0..2 {
                        let st = store.clone();
                        scope.spawn(move || {
                            for _ in 0..ops_per_thread {
                                black_box(st.list_messages(primary_conv, None, 50).unwrap());
                            }
                        });
                    }
                    // 1 searcher
                    let st = store.clone();
                    scope.spawn(move || {
                        for _ in 0..ops_per_thread {
                            black_box(st.search_messages("alpha-needle", 20).unwrap());
                        }
                    });
                });
                samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            let total_ops = (ops_per_thread * 4) as f64;
            let res = summarize(
                "store/concurrent_rw_search_4t",
                0,
                &samples,
                Some(total_ops),
                None,
                BTreeMap::from([("ops_per_thread".into(), ops_per_thread.to_string())]),
            );
            print_row(&res);
            out.push(res);
        }
    }

    if cli.matches("store/gc_1k_orphans") {
        let iters = cli.iters(2, 5);
        let mut samples = Vec::with_capacity(iters);
        for it in 0..iters {
            let data_dir = dir.path().join(format!("gc-{it}"));
            let client = BlinkClient::start(
                BlinkConfig {
                    data_dir: data_dir.to_string_lossy().to_string(),
                    device_name: "GC-Bench".into(),
                    listen_port: 0,
                    auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                    enable_lan_discovery: false,
                },
                Arc::new(MemoryAdapters::default()),
            )
            .unwrap();
            let blobs_dir = client.blobs_dir();
            std::fs::create_dir_all(&blobs_dir).unwrap();
            let db_path = data_dir.join("blinkim.db");
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            let tx = conn.unchecked_transaction().unwrap();
            for i in 0..1_000u64 {
                let mut h = [0u8; 32];
                h[..8].copy_from_slice(&i.to_le_bytes());
                h[8] = 0xEE;
                let fp = blobs_dir.join(hex::encode(h));
                std::fs::write(&fp, [0x7u8; 1024]).unwrap();
                tx.execute(
                    "INSERT INTO blobs (blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks, last_accessed_at, is_managed)
                     VALUES (?1, ?2, 1024, 'application/octet-stream', ?3, 1, 1, 1, 1)",
                    rusqlite::params![h.as_slice(), format!("o-{i}.bin"), fp.to_string_lossy().to_string()],
                )
                .unwrap();
            }
            tx.commit().unwrap();
            drop(conn);

            let t0 = Instant::now();
            let report = client.run_blob_gc(0, 0).unwrap();
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(report.removed_orphan_blobs, 1_000);
            client.shutdown();
            let _ = std::fs::remove_dir_all(&data_dir);
        }
        let res = summarize(
            "store/gc_1k_orphans",
            0,
            &samples,
            Some(1_000.0),
            None,
            BTreeMap::from([("orphans".into(), "1000".into())]),
        );
        print_row(&res);
        out.push(res);
    }
}

// ============================================================================
// 3. Network (QUIC) benchmarks
// ============================================================================

async fn start_net_pair() -> (
    Arc<BlinkNetNode>,
    Arc<BlinkNetNode>,
    DeviceInfo,
    SocketAddr,
    mpsc::Receiver<NetInbound>,
    mpsc::Receiver<NetInbound>,
) {
    let id_a = DeviceIdentity::generate();
    let id_b = DeviceIdentity::generate();
    let info_a = device_info_from_identity(&id_a, "NetA", TrustLevel::Verified);
    let info_b = device_info_from_identity(&id_b, "NetB", TrustLevel::Verified);
    let (ctrl_tx_a, _ctrl_rx_a) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
    let (blob_tx_a, _blob_rx_a) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
    let (ctrl_tx_b, mut ctrl_rx_b) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
    let (blob_tx_b, blob_rx_b) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
    let node_a = BlinkNetNode::start_split(0, info_a.clone(), ctrl_tx_a, blob_tx_a, false).unwrap();
    let node_b = BlinkNetNode::start_split(0, info_b.clone(), ctrl_tx_b, blob_tx_b, false).unwrap();
    let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    // Warm up QUIC connection + TLS handshake before measuring.
    let warm = ControlFrame::Typing {
        conv_id: ConversationId([0u8; 32]),
        sender_id: info_a.device_id,
        is_typing: false,
    };
    node_a.send_control(addr_b, &warm).await.unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(5), ctrl_rx_b.recv())
        .await
        .expect("quic warmup timeout");
    (node_a, node_b, info_a, addr_b, ctrl_rx_b, blob_rx_b)
}

fn bench_net(cli: &Cli, out: &mut Vec<BenchResult>) {
    let any_net = [
        "net/quic_raw_chunk_64mib",
        "net/quic_bincode_chunk_64mib",
        "net/quic_control_latency_under_64mib_load",
    ]
    .iter()
    .any(|n| cli.matches(n));
    if !any_net {
        return;
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();

    rt.block_on(async {
        let chunks: u32 = 64;
        let total_bytes = (chunks as usize) * DEFAULT_CHUNK_SIZE;
        let payload = Arc::new(make_deterministic_bytes(DEFAULT_CHUNK_SIZE + 16, 0x55));
        let hash = [0xAAu8; 32];
        let nonce = [0xBBu8; 24];

        for &(name, use_raw) in &[
            ("net/quic_raw_chunk_64mib", true),
            ("net/quic_bincode_chunk_64mib", false),
        ] {
            if !cli.matches(name) {
                continue;
            }
            let (node_a, node_b, _info_a, addr_b, _ctrl_rx_b, mut blob_rx_b) =
                start_net_pair().await;
            let warmup = 1usize;
            let iters = cli.iters(3, 8);
            let mut samples = Vec::with_capacity(iters);
            for run in 0..(warmup + iters) {
                let t0 = Instant::now();
                let recv_task = tokio::spawn(async move {
                    let mut got = 0u32;
                    while got < chunks {
                        match blob_rx_b.recv().await {
                            Some(NetInbound::Blob {
                                frame: BlobFrame::ChunkData { ciphertext, .. },
                                ..
                            }) => {
                                black_box(ciphertext.len());
                                got += 1;
                            }
                            Some(_) => {}
                            None => panic!("blob_rx closed early"),
                        }
                    }
                    blob_rx_b
                });
                let sem = Arc::new(Semaphore::new(16));
                let mut handles = Vec::with_capacity(chunks as usize);
                for idx in 0..chunks {
                    let permit = sem.clone().acquire_owned().await.unwrap();
                    let net = node_a.clone();
                    let data = payload.clone();
                    handles.push(tokio::spawn(async move {
                        let _permit = permit;
                        if use_raw {
                            net.send_raw_chunk(addr_b, &hash, idx, chunks, &nonce, &data)
                                .await
                                .unwrap();
                        } else {
                            let frame = BlobFrame::ChunkData {
                                blake3_hash: hash,
                                chunk_index: idx,
                                total_chunks: chunks,
                                nonce,
                                ciphertext: (*data).clone(),
                            };
                            net.send_blob(addr_b, &frame).await.unwrap();
                        }
                    }));
                }
                for h in handles {
                    h.await.unwrap();
                }
                blob_rx_b = recv_task.await.unwrap();
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if run >= warmup {
                    samples.push(ms);
                }
            }
            node_a.shutdown();
            node_b.shutdown();
            let res = summarize(
                name,
                warmup,
                &samples,
                Some(chunks as f64),
                Some(total_bytes as f64),
                BTreeMap::new(),
            );
            print_row(&res);
            out.push(res);
        }

        if cli.matches("net/quic_control_latency_under_64mib_load") {
            let (node_a, node_b, info_a, addr_b, mut ctrl_rx_b, mut blob_rx_b) =
                start_net_pair().await;
            let stop = Arc::new(AtomicBool::new(false));
            let received_chunks = Arc::new(AtomicUsize::new(0));
            let stop_r = stop.clone();
            let recv_cnt = received_chunks.clone();
            let drain_task = tokio::spawn(async move {
                while !stop_r.load(Ordering::Relaxed) {
                    match tokio::time::timeout(Duration::from_millis(50), blob_rx_b.recv()).await {
                        Ok(Some(NetInbound::Blob { .. })) => {
                            recv_cnt.fetch_add(1, Ordering::Relaxed);
                        }
                        Ok(Some(_)) => {}
                        Ok(None) => break,
                        Err(_) => {}
                    }
                }
            });

            let stop_s = stop.clone();
            let net_s = node_a.clone();
            let data_s = payload.clone();
            let flood_task = tokio::spawn(async move {
                let sem = Arc::new(Semaphore::new(16));
                let mut seq = 0u32;
                while !stop_s.load(Ordering::Relaxed) {
                    let permit = sem.clone().acquire_owned().await.unwrap();
                    let net = net_s.clone();
                    let data = data_s.clone();
                    let idx = seq % chunks;
                    seq = seq.wrapping_add(1);
                    tokio::spawn(async move {
                        let _permit = permit;
                        let _ = net
                            .send_raw_chunk(addr_b, &hash, idx, chunks, &nonce, &data)
                            .await;
                    });
                }
            });

            // Wait for the flood to start saturating the QUIC pipe.
            while received_chunks.load(Ordering::Relaxed) < 4 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }

            let probes = cli.iters(50, 150);
            let mut samples = Vec::with_capacity(probes);
            for i in 0..probes {
                let mut cid_bytes = [0u8; 32];
                cid_bytes[..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
                let target_cid = ConversationId(cid_bytes);
                let frame = ControlFrame::Typing {
                    conv_id: target_cid,
                    sender_id: info_a.device_id,
                    is_typing: i % 2 == 0,
                };
                let t0 = Instant::now();
                node_a.send_control(addr_b, &frame).await.unwrap();
                loop {
                    match tokio::time::timeout(Duration::from_secs(5), ctrl_rx_b.recv()).await {
                        Ok(Some(NetInbound::Control {
                            frame: ControlFrame::Typing { conv_id, .. },
                            ..
                        })) if conv_id == target_cid => break,
                        Ok(Some(_)) => {}
                        other => panic!("control probe recv failed: {other:?}"),
                    }
                }
                samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            }

            stop.store(true, Ordering::Relaxed);
            let _ = flood_task.await;
            let _ = drain_task.await;
            let bg_chunks = received_chunks.load(Ordering::Relaxed);
            node_a.shutdown();
            node_b.shutdown();
            let res = summarize(
                "net/quic_control_latency_under_64mib_load",
                0,
                &samples,
                Some(1.0),
                None,
                BTreeMap::from([("bg_chunks_rx".into(), bg_chunks.to_string())]),
            );
            print_row(&res);
            out.push(res);
        }
    });
}

// ============================================================================
// 4. SDK & FFI benchmarks
// ============================================================================

fn identity_from_adapter(adapt: &MemoryAdapters) -> DeviceIdentity {
    let raw = adapt.load_identity_secret().expect("stored identity");
    let secret: StoredIdentitySecret = serde_json::from_slice(&raw).unwrap();
    DeviceIdentity::from_stored(&secret)
}

fn connect_sdk_pair(
    a: &Arc<BlinkClient>,
    adapt_a: &MemoryAdapters,
    b: &Arc<BlinkClient>,
    adapt_b: &MemoryAdapters,
    trust: TrustLevel,
) {
    let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), a.local_addr().port());
    let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), b.local_addr().port());
    let id_a = identity_from_adapter(adapt_a);
    let id_b = identity_from_adapter(adapt_b);
    let info_a = device_info_from_identity(&id_a, &a.device_name(), trust);
    let info_b = device_info_from_identity(&id_b, &b.device_name(), trust);
    a.add_manual_peer(info_b, addr_b).unwrap();
    b.add_manual_peer(info_a, addr_a).unwrap();
}

fn wait_until<F: FnMut() -> bool>(timeout: Duration, mut pred: F) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out waiting for condition after {timeout:?}");
}

struct DummyFfiAdapters;

impl FfiPlatformAdapters for DummyFfiAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        None
    }
    fn save_identity_secret(&self, _bytes: Vec<u8>) -> Result<(), FfiBlinkError> {
        Ok(())
    }
    fn read_clipboard_text(&self) -> Result<String, FfiBlinkError> {
        Ok(String::new())
    }
    fn write_clipboard_text(&self, _text: String) -> Result<(), FfiBlinkError> {
        Ok(())
    }
}

fn bench_sdk_and_ffi(cli: &Cli, out: &mut Vec<BenchResult>) {
    let dir = TempDir::new("sdk");

    for &(name, size_mib, quick_it, full_it) in &[
        ("sdk/e2e_file_transfer_16mib", 16usize, 2usize, 5usize),
        ("sdk/e2e_file_transfer_64mib", 64usize, 1usize, 3usize),
    ] {
        if !cli.matches(name) {
            continue;
        }
        let iters = cli.iters(quick_it, full_it);
        let size_bytes = size_mib * 1024 * 1024;
        let mut payload = make_deterministic_bytes(size_bytes, size_mib as u8);
        let mut samples = Vec::with_capacity(iters);

        let adapt_a = Arc::new(MemoryAdapters::default());
        let adapt_b = Arc::new(MemoryAdapters::default());
        let a_dir = dir.path().join(format!("a-{size_mib}"));
        let b_dir = dir.path().join(format!("b-{size_mib}"));
        let client_a = BlinkClient::start(
            BlinkConfig {
                data_dir: a_dir.to_string_lossy().to_string(),
                device_name: "Sender".into(),
                listen_port: 0,
                auto_download_limit: 0,
                enable_lan_discovery: false,
            },
            adapt_a.clone(),
        )
        .unwrap();
        let client_b = BlinkClient::start(
            BlinkConfig {
                data_dir: b_dir.to_string_lossy().to_string(),
                device_name: "Receiver".into(),
                listen_port: 0,
                auto_download_limit: 0,
                enable_lan_discovery: false,
            },
            adapt_b.clone(),
        )
        .unwrap();
        connect_sdk_pair(&client_a, &adapt_a, &client_b, &adapt_b, TrustLevel::Verified);
        let chat = client_a.open_direct_chat(client_b.self_device_id()).unwrap();
        // Warm up handshake
        let _ = client_a.send_text(chat.conv_id, "warmup".into(), None, Vec::new());
        wait_until(Duration::from_secs(5), || {
            !client_b.list_messages(chat.conv_id, None, 1).unwrap().is_empty()
        });

        for it in 0..iters {
            payload[0] = (it as u8).wrapping_add(1);
            let src = dir.path().join(format!("src-{size_mib}-{it}.bin"));
            std::fs::write(&src, &payload).unwrap();
            let dl_dir = dir.path().join(format!("dl-{size_mib}-{it}"));

            let t0 = Instant::now();
            let msg = client_a
                .send_file(chat.conv_id, src.to_str().unwrap())
                .unwrap();
            let MessageBody::File {
                blake3_hash,
                total_chunks,
                ..
            } = msg.body
            else {
                panic!("expected file");
            };
            wait_until(Duration::from_secs(10), || {
                client_b.find_blob(&blake3_hash).unwrap().is_some()
            });
            let dest = client_b
                .request_message_download(msg.msg_id, dl_dir.clone())
                .unwrap();
            wait_until(Duration::from_secs(60), || {
                client_b
                    .find_blob(&blake3_hash)
                    .unwrap()
                    .is_some_and(|b| b.received_chunks >= total_chunks)
                    && dest.exists()
            });
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(std::fs::metadata(&dest).unwrap().len() as usize, size_bytes);
            let _ = std::fs::remove_file(&src);
            let _ = std::fs::remove_dir_all(&dl_dir);
        }

        client_a.shutdown();
        client_b.shutdown();
        let res = summarize(
            name,
            0,
            &samples,
            Some(1.0),
            Some(size_bytes as f64),
            BTreeMap::new(),
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("sdk/e2e_resume_32mib_50pct") {
        let iters = cli.iters(2, 4);
        let total_size = 32 * 1024 * 1024usize;
        let remaining_bytes = 16 * 1024 * 1024usize;
        let payload = make_deterministic_bytes(total_size, 0x77);
        let mut samples = Vec::with_capacity(iters);

        for it in 0..iters {
            let adapt_a = Arc::new(MemoryAdapters::default());
            let adapt_b = Arc::new(MemoryAdapters::default());
            let a_dir = dir.path().join(format!("ra-{it}"));
            let b_dir = dir.path().join(format!("rb-{it}"));
            let client_a = BlinkClient::start(
                BlinkConfig {
                    data_dir: a_dir.to_string_lossy().to_string(),
                    device_name: "ResumeA".into(),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt_a.clone(),
            )
            .unwrap();
            let client_b = BlinkClient::start(
                BlinkConfig {
                    data_dir: b_dir.to_string_lossy().to_string(),
                    device_name: "ResumeB".into(),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt_b.clone(),
            )
            .unwrap();
            connect_sdk_pair(&client_a, &adapt_a, &client_b, &adapt_b, TrustLevel::Verified);

            let src = dir.path().join(format!("rsrc-{it}.bin"));
            std::fs::write(&src, &payload).unwrap();
            let chat = client_a.open_direct_chat(client_b.self_device_id()).unwrap();
            let msg = client_a
                .send_file(chat.conv_id, src.to_str().unwrap())
                .unwrap();
            let MessageBody::File {
                blake3_hash,
                file_name,
                size_bytes,
                total_chunks,
                file_key,
                ..
            } = msg.body
            else {
                panic!("expected file");
            };
            assert_eq!(total_chunks, 32);
            wait_until(Duration::from_secs(10), || {
                client_b.find_blob(&blake3_hash).unwrap().is_some()
            });

            // Simulate crash at 50%: shut down receiver, write first 16 chunks + bitmap to disk/DB.
            client_b.shutdown();
            let dl_dir = dir.path().join(format!("rdl-{it}"));
            std::fs::create_dir_all(&dl_dir).unwrap();
            let dest_path = dl_dir.join(&file_name);
            let mut part_os = dest_path.as_os_str().to_os_string();
            part_os.push(".blinkpart");
            let part_path = PathBuf::from(part_os);
            let mut partial = vec![0u8; total_size];
            partial[..remaining_bytes].copy_from_slice(&payload[..remaining_bytes]);
            std::fs::write(&part_path, &partial).unwrap();
            {
                let conn = rusqlite::Connection::open(b_dir.join("blinkim.db")).unwrap();
                let bitmap: [u8; 4] = [0xFF, 0xFF, 0x00, 0x00];
                conn.execute(
                    "UPDATE blobs SET local_path = ?1, received_chunks = 16, chunk_bitmap = ?2 WHERE blake3_hash = ?3",
                    rusqlite::params![dest_path.to_string_lossy().to_string(), bitmap.as_slice(), blake3_hash.as_slice()],
                )
                .unwrap();
            }

            let client_b2 = BlinkClient::start(
                BlinkConfig {
                    data_dir: b_dir.to_string_lossy().to_string(),
                    device_name: "ResumeB".into(),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt_b.clone(),
            )
            .unwrap();
            connect_sdk_pair(&client_a, &adapt_a, &client_b2, &adapt_b, TrustLevel::Verified);

            let t0 = Instant::now();
            let dest = client_b2
                .request_file_download(
                    client_a.self_device_id(),
                    blake3_hash,
                    file_name,
                    size_bytes,
                    total_chunks,
                    file_key,
                    dl_dir.clone(),
                )
                .unwrap();
            wait_until(Duration::from_secs(60), || {
                client_b2
                    .find_blob(&blake3_hash)
                    .unwrap()
                    .is_some_and(|b| b.received_chunks >= total_chunks)
                    && dest.exists()
            });
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert!(!part_path.exists());
            assert_eq!(std::fs::metadata(&dest).unwrap().len() as usize, total_size);

            client_a.shutdown();
            client_b2.shutdown();
            let _ = std::fs::remove_dir_all(&a_dir);
            let _ = std::fs::remove_dir_all(&b_dir);
            let _ = std::fs::remove_dir_all(&dl_dir);
            let _ = std::fs::remove_file(&src);
        }

        let res = summarize(
            "sdk/e2e_resume_32mib_50pct",
            0,
            &samples,
            Some(1.0),
            Some(remaining_bytes as f64),
            BTreeMap::from([("wire_mib".into(), "16".into()), ("file_mib".into(), "32".into())]),
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("sdk/group_fanout_10_members") {
        let adapt_sender = Arc::new(MemoryAdapters::default());
        let sender = BlinkClient::start(
            BlinkConfig {
                data_dir: ":memory:".into(),
                device_name: "Host".into(),
                listen_port: 0,
                auto_download_limit: 0,
                enable_lan_discovery: false,
            },
            adapt_sender.clone(),
        )
        .unwrap();
        let mut peers = Vec::with_capacity(9);
        let mut peer_ids = Vec::with_capacity(9);
        let mut rxs = Vec::with_capacity(9);
        for i in 0..9 {
            let adapt = Arc::new(MemoryAdapters::default());
            let c = BlinkClient::start(
                BlinkConfig {
                    data_dir: ":memory:".into(),
                    device_name: format!("Member-{i}"),
                    listen_port: 0,
                    auto_download_limit: 0,
                    enable_lan_discovery: false,
                },
                adapt.clone(),
            )
            .unwrap();
            connect_sdk_pair(&sender, &adapt_sender, &c, &adapt, TrustLevel::Verified);
            peer_ids.push(c.self_device_id());
            rxs.push(c.subscribe_channel());
            peers.push(c);
        }
        let group = sender.create_group("BenchGroup".into(), peer_ids).unwrap();
        // Wait for all 9 peers to receive group epoch key & conversation metadata.
        wait_until(Duration::from_secs(10), || {
            peers.iter().all(|p| {
                p.list_conversations()
                    .unwrap()
                    .iter()
                    .any(|c| c.conv_id == group.conv_id)
            })
        });

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let warmup = 2usize;
        let iters = cli.iters(15, 40);
        let mut samples = Vec::with_capacity(iters);
        for run in 0..(warmup + iters) {
            let t0 = Instant::now();
            let sent = sender
                .send_text(group.conv_id, format!("fanout-{run}"), None, Vec::new())
                .unwrap();
            let target_id = sent.msg_id;
            rt.block_on(async {
                for rx in &mut rxs {
                    tokio::time::timeout(Duration::from_secs(10), async {
                        loop {
                            match rx.recv().await {
                                Ok(BlinkEvent::MessageReceived(m)) if m.msg_id == target_id => {
                                    break
                                }
                                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                                Err(broadcast::error::RecvError::Closed) => {
                                    panic!("event channel closed")
                                }
                            }
                        }
                    })
                    .await
                    .expect("fanout delivery timeout");
                }
            });
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if run >= warmup {
                samples.push(ms);
            }
        }
        for p in peers {
            p.shutdown();
        }
        sender.shutdown();
        let res = summarize(
            "sdk/group_fanout_10_members",
            warmup,
            &samples,
            Some(9.0),
            None,
            BTreeMap::from([("recipients".into(), "9".into())]),
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("ffi/list_messages_100_files") {
        let ffi_dir = dir.path().join("ffi");
        let ffi_client = FfiBlinkClient::start(
            FfiBlinkConfig {
                data_dir: ffi_dir.to_string_lossy().to_string(),
                device_name: "FfiBench".into(),
                listen_port: 0,
                auto_download_limit: 0,
            },
            Box::new(DummyFfiAdapters),
        )
        .unwrap();
        let convs = ffi_client.list_conversations().unwrap();
        let self_conv = convs[0].conv_id.clone();
        let files_dir = dir.path().join("ffi-files");
        std::fs::create_dir_all(&files_dir).unwrap();
        for i in 0..100usize {
            let fp = files_dir.join(format!("doc-{i:03}.bin"));
            std::fs::write(&fp, format!("file payload #{i:03}")).unwrap();
            ffi_client
                .send_file(self_conv.clone(), fp.to_string_lossy().to_string())
                .unwrap();
        }
        run_sync(
            cli,
            out,
            "ffi/list_messages_100_files",
            5,
            cli.iters(40, 150),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let list = ffi_client
                    .list_messages(self_conv.clone(), None, 100)
                    .unwrap();
                assert_eq!(list.len(), 100);
                black_box(list);
            },
        );
        ffi_client.shutdown();
    }
}

// ============================================================================
// 5. App (thumbnail pipeline) benchmarks
// ============================================================================

fn bench_app(cli: &Cli, out: &mut Vec<BenchResult>) {
    if !cli.matches("app/thumbnail_4k_png_cold") && !cli.matches("app/thumbnail_4k_png_warm_jpeg") {
        return;
    }
    let dir = TempDir::new("app");
    let src = dir.path().join("photo-4k.png");
    let thumb = dir.path().join("thumbs").join("photo-4k.jpg");

    // Generate a realistic non-uniform 3840x2160 RGBA image (gradient + noise).
    let (w, h) = (3840u32, 2160u32);
    let mut img = image::RgbaImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let r = ((x * 255) / w) as u8;
        let g = ((y * 255) / h) as u8;
        let b = (((x ^ y) * 13) & 0xFF) as u8;
        *px = image::Rgba([r, g, b, 255]);
    }
    image::DynamicImage::ImageRgba8(img).save(&src).unwrap();
    let src_kib = std::fs::metadata(&src).unwrap().len() as f64 / 1024.0;

    if cli.matches("app/thumbnail_4k_png_cold") {
        let iters = cli.iters(3, 8);
        let mut samples = Vec::with_capacity(iters);
        for _ in 0..iters {
            let _ = std::fs::remove_file(&thumb);
            let t0 = Instant::now();
            let (tw, th, hit) = decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert!(!hit);
            assert_eq!((tw, th), (768, 432));
        }
        let thumb_kib = std::fs::metadata(&thumb).unwrap().len() as f64 / 1024.0;
        let extra = BTreeMap::from([
            ("src_kib".into(), format!("{src_kib:.1}")),
            ("thumb_kib".into(), format!("{thumb_kib:.1}")),
        ]);
        let res = summarize(
            "app/thumbnail_4k_png_cold",
            0,
            &samples,
            Some(1.0),
            None,
            extra,
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("app/thumbnail_4k_png_warm_jpeg") {
        if !thumb.is_file() {
            decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
        }
        let thumb_kib = std::fs::metadata(&thumb).unwrap().len() as f64 / 1024.0;
        run_sync(
            cli,
            out,
            "app/thumbnail_4k_png_warm_jpeg",
            5,
            cli.iters(40, 150),
            Some(1.0),
            None,
            BTreeMap::from([("thumb_kib".into(), format!("{thumb_kib:.1}"))]),
            || {
                let (tw, th, hit) = decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
                assert!(hit);
                black_box((tw, th));
            },
        );
    }
}

fn compare_baseline(baseline_path: &Path, current: &[BenchResult], threshold_pct: f64) -> bool {
    let raw = std::fs::read_to_string(baseline_path).expect("read baseline json");
    let baseline: BenchReport = serde_json::from_str(&raw).expect("parse baseline json");
    let base_map: HashMap<&str, &BenchResult> = baseline
        .results
        .iter()
        .map(|r| (r.name.as_str(), r))
        .collect();
    println!(
        "\nComparison vs {} (regression threshold: +{threshold_pct:.1}%):",
        baseline_path.display()
    );
    let mut regressed = false;
    for r in current {
        let Some(b) = base_map.get(r.name.as_str()) else {
            println!("  NEW   {:<42} p50={:.3} ms", r.name, r.p50_ms);
            continue;
        };
        if b.p50_ms <= 0.0 {
            continue;
        }
        let delta_pct = ((r.p50_ms - b.p50_ms) / b.p50_ms) * 100.0;
        let tag = if delta_pct > threshold_pct {
            regressed = true;
            "REGR!"
        } else if delta_pct < -threshold_pct {
            "FAST "
        } else {
            "OK   "
        };
        println!(
            "  {tag} {:<42} base={:.3} ms -> now={:.3} ms ({delta_pct:+.1}%)",
            r.name, b.p50_ms, r.p50_ms
        );
    }
    regressed
}

fn main() {
    let cli = Cli::parse();
    let mode = if cli.full { "full" } else { "quick" };
    println!(
        "BlinkIM Benchmark Suite (mode={mode}, schema=v{SCHEMA_VERSION}, proto=v{PROTOCOL_VERSION}, chunk={} KiB)\n",
        DEFAULT_CHUNK_SIZE / 1024
    );
    print_header();

    let mut results = Vec::new();
    bench_crypto(&cli, &mut results);
    bench_store(&cli, &mut results);
    bench_net(&cli, &mut results);
    bench_sdk_and_ffi(&cli, &mut results);
    bench_app(&cli, &mut results);

    let report = BenchReport {
        schema_version: SCHEMA_VERSION,
        protocol_version: PROTOCOL_VERSION,
        chunk_size_bytes: DEFAULT_CHUNK_SIZE,
        mode: mode.to_string(),
        timestamp_ms: current_wall_ms(),
        results,
    };

    if let Some(ref path) = cli.json_out {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        std::fs::write(path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
        println!("\nWrote JSON report to {}", path.display());
    }
    if let Some(ref path) = cli.markdown_out {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        std::fs::write(path, render_markdown(&report)).unwrap();
        println!("Wrote Markdown report to {}", path.display());
    }
    if let Some(ref base) = cli.compare {
        if compare_baseline(base, &report.results, cli.threshold_pct) {
            eprintln!("\nBenchmark regression detected (> {:.1}%).", cli.threshold_pct);
            std::process::exit(2);
        }
    }
}
