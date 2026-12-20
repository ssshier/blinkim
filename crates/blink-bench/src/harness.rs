//! Shared CLI, timing, reporting, and baseline comparison harness for `blink-bench`.

use blink_core::{current_wall_ms, DeviceInfo, PlatformOs, TrustLevel};
use blink_crypto::DeviceIdentity;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const MIB: f64 = 1024.0 * 1024.0;
pub const DEFAULT_REGRESSION_THRESHOLD_PCT: f64 = 15.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BenchReport {
    pub schema_version: i32,
    pub protocol_version: u16,
    pub chunk_size_bytes: usize,
    pub mode: String,
    pub timestamp_ms: u64,
    pub results: Vec<BenchResult>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BenchResult {
    pub name: String,
    pub warmup: usize,
    pub iterations: usize,
    pub min_ms: f64,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ops_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_per_sec: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

pub struct Cli {
    pub full: bool,
    pub filter: Option<String>,
    pub json_out: Option<PathBuf>,
    pub markdown_out: Option<PathBuf>,
    pub compare: Option<PathBuf>,
    pub threshold_pct: f64,
}

impl Cli {
    pub fn parse() -> Self {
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

    pub fn matches(&self, name: &str) -> bool {
        self.filter
            .as_deref()
            .is_none_or(|pat| name.contains(pat))
    }

    pub fn iters(&self, quick: usize, full: usize) -> usize {
        if self.full {
            full
        } else {
            quick
        }
    }
}

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "blink-bench-{prefix}-{}-{}",
            std::process::id(),
            uuid::Uuid::now_v7()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p / 100.0) * (sorted.len().saturating_sub(1)) as f64).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

pub fn summarize(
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

#[allow(clippy::too_many_arguments)]
pub fn run_sync<F: FnMut()>(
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

pub fn make_deterministic_bytes(len: usize, seed: u8) -> Vec<u8> {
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

pub fn device_info_from_identity(id: &DeviceIdentity, name: &str, trust: TrustLevel) -> DeviceInfo {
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

pub fn print_header() {
    println!(
        "{:<44} {:>5} {:>9} {:>9} {:>9} {:>11} {:>10}  {}",
        "Benchmark", "Iters", "p50 (ms)", "p95 (ms)", "mean (ms)", "ops/s", "MiB/s", "Extra"
    );
}

pub fn print_row(r: &BenchResult) {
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

pub fn render_markdown(report: &BenchReport) -> String {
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

pub fn compare_baseline(baseline_path: &Path, current: &[BenchResult], threshold_pct: f64) -> bool {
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
