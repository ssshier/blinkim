//! UniFFI Kotlin & Swift binding generation and drift verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const GENERATED_FILES: &[(&str, &str)] = &[
    (
        "mobile/android/generated/uniffi/blink_ffi/blink_ffi.kt",
        "kotlin/uniffi/blink_ffi/blink_ffi.kt",
    ),
    ("mobile/ios/generated/blink_ffi.swift", "swift/blink_ffi.swift"),
    ("mobile/ios/generated/blink_ffiFFI.h", "swift/blink_ffiFFI.h"),
    (
        "mobile/ios/generated/blink_ffiFFI.modulemap",
        "swift/blink_ffiFFI.modulemap",
    ),
];

fn run(cmd: &str, args: &[&str]) -> bool {
    println!(">> {cmd} {}", args.join(" "));
    match Command::new(cmd).args(args).status() {
        Ok(s) => s.success(),
        Err(e) => {
            eprintln!("failed to run {cmd}: {e}");
            false
        }
    }
}

fn find_ffi_cdylib() -> Option<String> {
    for candidate in [
        "target/debug/libblink_ffi.so",
        "target/debug/libblink_ffi.dylib",
        "target/debug/blink_ffi.dll",
        "target/release/libblink_ffi.so",
        "target/release/libblink_ffi.dylib",
        "target/release/blink_ffi.dll",
    ] {
        if Path::new(candidate).exists() {
            return Some(candidate.to_string());
        }
    }
    None
}

fn generate_to(lib_path: &str, kotlin_out: &str, swift_out: &str) -> Result<(), String> {
    fs::create_dir_all(kotlin_out)
        .map_err(|e| format!("failed to create {kotlin_out}: {e}"))?;
    fs::create_dir_all(swift_out)
        .map_err(|e| format!("failed to create {swift_out}: {e}"))?;

    let ok_kt = run(
        "cargo",
        &[
            "run",
            "-p",
            "blink-ffi",
            "--bin",
            "uniffi-bindgen",
            "--",
            "generate",
            "--library",
            lib_path,
            "--language",
            "kotlin",
            "--out-dir",
            kotlin_out,
        ],
    );
    let ok_sw = run(
        "cargo",
        &[
            "run",
            "-p",
            "blink-ffi",
            "--bin",
            "uniffi-bindgen",
            "--",
            "generate",
            "--library",
            lib_path,
            "--language",
            "swift",
            "--out-dir",
            swift_out,
        ],
    );

    if ok_kt && ok_sw {
        Ok(())
    } else {
        Err("uniffi-bindgen failed for kotlin or swift".to_string())
    }
}

pub fn generate() -> Result<(), String> {
    if !run("cargo", &["build", "-p", "blink-ffi", "--lib"]) {
        return Err("failed to build blink-ffi library".to_string());
    }
    let lib_path = find_ffi_cdylib()
        .ok_or_else(|| "could not locate compiled blink_ffi shared library in target/".to_string())?;
    generate_to(&lib_path, "mobile/android/generated", "mobile/ios/generated")?;
    println!("Generated Kotlin & Swift bindings under mobile/android/generated and mobile/ios/generated");
    Ok(())
}

pub fn check() -> Result<(), String> {
    if !run("cargo", &["build", "-p", "blink-ffi", "--lib"]) {
        return Err("failed to build blink-ffi library".to_string());
    }
    let lib_path = find_ffi_cdylib()
        .ok_or_else(|| "could not locate compiled blink_ffi shared library in target/".to_string())?;

    let tmp_root = PathBuf::from("target/xtask-check-bindings");
    if tmp_root.exists() {
        let _ = fs::remove_dir_all(&tmp_root);
    }
    let kotlin_tmp = tmp_root.join("kotlin");
    let swift_tmp = tmp_root.join("swift");

    let gen_res = generate_to(
        &lib_path,
        kotlin_tmp.to_str().unwrap_or("target/xtask-check-bindings/kotlin"),
        swift_tmp.to_str().unwrap_or("target/xtask-check-bindings/swift"),
    );

    let mut drifted = Vec::new();
    if gen_res.is_ok() {
        for (repo_rel, tmp_rel) in GENERATED_FILES {
            let repo_path = Path::new(repo_rel);
            let tmp_path = tmp_root.join(tmp_rel);
            let repo_bytes = fs::read(repo_path);
            let tmp_bytes = fs::read(&tmp_path);
            match (repo_bytes, tmp_bytes) {
                (Ok(a), Ok(b)) if a == b => {}
                (Err(_), _) => drifted.push(format!("{repo_rel} (missing in repo)")),
                (_, Err(_)) => drifted.push(format!("{repo_rel} (not produced by bindgen)")),
                (Ok(_), Ok(_)) => drifted.push(format!("{repo_rel} (out of sync)")),
            }
        }
    }

    let _ = fs::remove_dir_all(&tmp_root);
    gen_res?;

    if !drifted.is_empty() {
        return Err(format!(
            "UniFFI bindings drift detected:\n  - {}\nRun `cargo xtask gen-bindings` to regenerate.",
            drifted.join("\n  - ")
        ));
    }

    println!(
        "check-bindings: OK ({} Kotlin & Swift binding files are in sync)",
        GENERATED_FILES.len()
    );
    Ok(())
}
