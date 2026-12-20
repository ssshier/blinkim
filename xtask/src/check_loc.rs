//! Single-file line-count (LOC) checker with ratchet baseline enforcement.
//!
//! Enforces the engineering specification:
//! - All handwritten `.rs`, `.kt`, and `.swift` files must be `<= 500` lines.
//! - Auto-generated files (icons, UniFFI bindings) are exempt.
//! - Legacy oversized files tracked in `xtask/loc_baseline.txt` may only shrink,
//!   never grow, until refactored below 500 lines and removed from the baseline.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_LINES: usize = 500;
const BASELINE_PATH: &str = "xtask/loc_baseline.txt";

const SCAN_ROOTS: &[&str] = &[
    "crates",
    "xtask",
    "mobile/android/app/src",
    "mobile/ios/App",
    "mobile/ios/Sources",
    "mobile/ios/Tests",
];

const EXEMPT_FILES: &[&str] = &[
    "crates/blink-app/src/icons.rs",
    "mobile/android/app/src/main/java/dev/blinkim/android/ui/icons/BlinkIcons.kt",
];

const SKIP_DIRS: &[&str] = &[
    "target",
    "build",
    ".git",
    ".gradle",
    "DerivedData",
    "generated",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocViolation {
    pub path: String,
    pub lines: usize,
    pub limit: usize,
    pub is_legacy: bool,
}

#[derive(Debug, Default)]
pub struct CheckReport {
    pub scanned_files: usize,
    pub violations: Vec<LocViolation>,
    pub shrink_candidates: Vec<(String, usize, usize)>,
    pub stale_baseline: Vec<String>,
}

pub fn run(update_baseline: bool) -> Result<(), String> {
    let root = Path::new(".");
    let mut files = Vec::new();
    for scan_root in SCAN_ROOTS {
        let dir = root.join(scan_root);
        if dir.exists() {
            collect_source_files(root, &dir, &mut files)?;
        }
    }
    files.sort();

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for rel in &files {
        let content = fs::read_to_string(root.join(rel))
            .map_err(|e| format!("failed to read {rel}: {e}"))?;
        counts.insert(rel.clone(), count_lines(&content));
    }

    if update_baseline {
        write_baseline(Path::new(BASELINE_PATH), &counts)?;
        let legacy_count = counts.values().filter(|&&n| n > MAX_LINES).count();
        println!(
            "Updated {BASELINE_PATH}: scanned {} files, recorded {} legacy files (> {MAX_LINES} lines).",
            counts.len(),
            legacy_count
        );
        return Ok(());
    }

    let baseline = load_baseline(Path::new(BASELINE_PATH))?;
    let report = evaluate(&counts, &baseline, MAX_LINES);

    if !report.shrink_candidates.is_empty() {
        println!("Ratchet tighten opportunities (run `cargo run -p xtask -- check-loc --update-baseline`):");
        for (path, actual, limit) in &report.shrink_candidates {
            println!("  ↓ {path}: {actual} lines (baseline {limit})");
        }
    }
    if !report.stale_baseline.is_empty() {
        println!("Stale baseline entries (file removed or now <= {MAX_LINES} lines):");
        for path in &report.stale_baseline {
            println!("  ✓ {path}");
        }
    }

    if !report.violations.is_empty() {
        eprintln!(
            "LOC check FAILED ({} violation(s), limit <= {MAX_LINES} lines):",
            report.violations.len()
        );
        for v in &report.violations {
            let tag = if v.is_legacy { "ratchet" } else { "new/limit" };
            eprintln!("  ✗ [{tag}] {}: {} lines (max {})", v.path, v.lines, v.limit);
        }
        return Err(format!("{} file(s) exceeded LOC limit", report.violations.len()));
    }

    println!(
        "LOC check passed: {} handwritten files checked ({} legacy ratchet entries tracked, max {MAX_LINES} lines for all other files).",
        report.scanned_files,
        baseline.len()
    );
    Ok(())
}

pub fn count_lines(content: &str) -> usize {
    if content.is_empty() {
        0
    } else {
        content.lines().count()
    }
}

pub fn is_exempt(rel_path: &str) -> bool {
    EXEMPT_FILES.contains(&rel_path)
}

pub fn evaluate(
    counts: &BTreeMap<String, usize>,
    baseline: &BTreeMap<String, usize>,
    max_lines: usize,
) -> CheckReport {
    let mut report = CheckReport {
        scanned_files: counts.len(),
        ..Default::default()
    };

    for (path, &lines) in counts {
        if let Some(&base_limit) = baseline.get(path) {
            if lines > base_limit {
                report.violations.push(LocViolation {
                    path: path.clone(),
                    lines,
                    limit: base_limit,
                    is_legacy: true,
                });
            } else if lines <= max_lines {
                report.stale_baseline.push(path.clone());
            } else if lines < base_limit {
                report.shrink_candidates.push((path.clone(), lines, base_limit));
            }
        } else if lines > max_lines {
            report.violations.push(LocViolation {
                path: path.clone(),
                lines,
                limit: max_lines,
                is_legacy: false,
            });
        }
    }

    for path in baseline.keys() {
        if !counts.contains_key(path) {
            report.stale_baseline.push(path.clone());
        }
    }

    report
}

fn collect_source_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("failed to read dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if SKIP_DIRS.contains(&name) {
                continue;
            }
            collect_source_files(root, &path, out)?;
        } else if is_tracked_source(&path) {
            let rel = to_posix_rel(root, &path);
            if !is_exempt(&rel) {
                out.push(rel);
            }
        }
    }
    Ok(())
}

fn is_tracked_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("rs" | "kt" | "swift")
    )
}

fn to_posix_rel(root: &Path, path: &Path) -> String {
    let rel: PathBuf = path.strip_prefix(root).unwrap_or(path).to_path_buf();
    rel.to_string_lossy().replace('\\', "/")
}

pub fn load_baseline(path: &Path) -> Result<BTreeMap<String, usize>, String> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let content = fs::read_to_string(path)
        .map_err(|e| format!("failed to read baseline {}: {e}", path.display()))?;
    parse_baseline(&content)
}

pub fn parse_baseline(content: &str) -> Result<BTreeMap<String, usize>, String> {
    let mut map = BTreeMap::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((file, limit_str)) = line.rsplit_once('=') else {
            return Err(format!("invalid baseline entry at line {}: {line}", idx + 1));
        };
        let limit: usize = limit_str
            .trim()
            .parse()
            .map_err(|_| format!("invalid line count at line {}: {line}", idx + 1))?;
        map.insert(file.trim().to_string(), limit);
    }
    Ok(map)
}

fn write_baseline(path: &Path, counts: &BTreeMap<String, usize>) -> Result<(), String> {
    let mut out = String::from(
        "# Legacy oversized files (> 500 lines) ratchet baseline.\n\
         # Format: relative/path/to/file=max_allowed_lines\n\
         # Files listed here may only shrink until <= 500 lines and removed.\n",
    );
    for (file, &lines) in counts {
        if lines > MAX_LINES {
            out.push_str(&format!("{file}={lines}\n"));
        }
    }
    fs::write(path, out).map_err(|e| format!("failed to write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluate_enforces_new_file_limit_and_ratchet() {
        let mut counts = BTreeMap::new();
        counts.insert("crates/a/src/ok.rs".into(), 480);
        counts.insert("crates/a/src/new_too_big.rs".into(), 501);
        counts.insert("crates/a/src/legacy_grew.rs".into(), 701);
        counts.insert("crates/a/src/legacy_shrunk.rs".into(), 650);
        counts.insert("crates/a/src/legacy_fixed.rs".into(), 420);

        let mut baseline = BTreeMap::new();
        baseline.insert("crates/a/src/legacy_grew.rs".into(), 700);
        baseline.insert("crates/a/src/legacy_shrunk.rs".into(), 700);
        baseline.insert("crates/a/src/legacy_fixed.rs".into(), 600);
        baseline.insert("crates/a/src/deleted.rs".into(), 800);

        let report = evaluate(&counts, &baseline, 500);
        assert_eq!(report.scanned_files, 5);
        assert_eq!(report.violations.len(), 2);
        assert!(report
            .violations
            .iter()
            .any(|v| v.path == "crates/a/src/new_too_big.rs" && !v.is_legacy));
        assert!(report
            .violations
            .iter()
            .any(|v| v.path == "crates/a/src/legacy_grew.rs" && v.is_legacy));
        assert_eq!(
            report.shrink_candidates,
            vec![("crates/a/src/legacy_shrunk.rs".into(), 650, 700)]
        );
        assert_eq!(report.stale_baseline.len(), 2);
    }

    #[test]
    fn parse_baseline_ignores_comments_and_blank_lines() {
        let raw = "# comment\n\ncrates/foo/src/lib.rs=612\nmobile/ios/Sources/BlinkIM/A.swift=532\n";
        let map = parse_baseline(raw).expect("parse baseline");
        assert_eq!(map.get("crates/foo/src/lib.rs"), Some(&612));
        assert_eq!(map.get("mobile/ios/Sources/BlinkIM/A.swift"), Some(&532));
    }
}
