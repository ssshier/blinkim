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

mod bench_app;
mod bench_crypto;
mod bench_net;
mod bench_sdk;
mod bench_store;
mod bench_store_fixture;
mod harness;

use blink_core::{current_wall_ms, DEFAULT_CHUNK_SIZE, PROTOCOL_VERSION};
use blink_store::SCHEMA_VERSION;
use harness::{compare_baseline, print_header, render_markdown, BenchReport, Cli};

fn main() {
    let cli = Cli::parse();
    let mode = if cli.full { "full" } else { "quick" };
    println!(
        "BlinkIM Benchmark Suite (mode={mode}, schema=v{SCHEMA_VERSION}, proto=v{PROTOCOL_VERSION}, chunk={} KiB)\n",
        DEFAULT_CHUNK_SIZE / 1024
    );
    print_header();

    let mut results = Vec::new();
    bench_crypto::bench_crypto(&cli, &mut results);
    bench_store::bench_store(&cli, &mut results);
    bench_net::bench_net(&cli, &mut results);
    bench_sdk::bench_sdk_and_ffi(&cli, &mut results);
    bench_app::bench_app(&cli, &mut results);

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
