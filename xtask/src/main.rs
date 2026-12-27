//! `xtask`: Automated test, check, LOC gate, UniFFI Kotlin/Swift binding generation,
//! and Android (.aar) / iOS (BlinkFFI.xcframework) build pipelines.

mod bindings;
mod check_loc;
mod lucide_icons;
mod release_manifest;
mod stickers;
mod windows_icon;

use std::env;
use std::process::{Command, ExitCode};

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


fn main() -> ExitCode {
    let task = env::args().nth(1).unwrap_or_else(|| "help".to_string());
    match task.as_str() {
        "check-loc" => {
            let update = env::args().any(|a| a == "--update-baseline");
            match check_loc::run(update) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            }
        }
        "gen-icons" => match lucide_icons::generate() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("failed to generate Lucide icons: {err}");
                ExitCode::FAILURE
            }
        },
        "gen-stickers" => match stickers::generate() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("failed to generate Fluent 2D stickers: {err}");
                ExitCode::FAILURE
            }
        },
        "gen-windows-icons" => match windows_icon::generate() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("failed to generate Windows icons: {err}");
                ExitCode::FAILURE
            }
        },
        "gen-update-key" => match release_manifest::gen_update_key() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
        "build-release-manifest" => {
            let extra: Vec<String> = env::args().skip(2).collect();
            match release_manifest::build_release_manifest(&extra) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            }
        }
        "merge-release-manifest" => {
            let extra: Vec<String> = env::args().skip(2).collect();
            match release_manifest::merge_release_manifest(&extra) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("{err}");
                    ExitCode::FAILURE
                }
            }
        }
        "test" => {
            if run("cargo", &["test", "--workspace"]) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "check" => {
            if run("cargo", &["check", "--workspace"]) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "pre-commit" => {
            if let Err(err) = check_loc::run(false) {
                eprintln!("{err}");
                return ExitCode::FAILURE;
            }
            let ok_clippy = run(
                "cargo",
                &[
                    "clippy",
                    "-q",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
            );
            if !ok_clippy {
                return ExitCode::FAILURE;
            }
            let ok_fast_tests = run(
                "cargo",
                &[
                    "test",
                    "-q",
                    "-p",
                    "xtask",
                    "-p",
                    "blink-core",
                    "-p",
                    "blink-store",
                    "-p",
                    "blink-ffi",
                ],
            );
            if ok_fast_tests {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "ci" => {
            if let Err(err) = check_loc::run(false) {
                eprintln!("{err}");
                return ExitCode::FAILURE;
            }
            if let Err(err) = bindings::check() {
                eprintln!("{err}");
                return ExitCode::FAILURE;
            }
            let ok_clippy = run(
                "cargo",
                &[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
            );
            if !ok_clippy {
                return ExitCode::FAILURE;
            }
            let ok_test = run("cargo", &["test", "--workspace", "--locked", "--all-targets"]);
            if ok_test {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "gen-bindings" => match bindings::generate() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
        "check-bindings" => match bindings::check() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        },
        "build-android" => {
            let ok = run(
                "cargo",
                &[
                    "ndk",
                    "-t",
                    "arm64-v8a",
                    "-t",
                    "armeabi-v7a",
                    "-t",
                    "x86_64",
                    "-o",
                    "dist/android/jniLibs",
                    "build",
                    "--release",
                    "-p",
                    "blink-ffi",
                ],
            );
            if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        "build-ios" => {
            let ok1 = run(
                "cargo",
                &[
                    "build",
                    "--release",
                    "-p",
                    "blink-ffi",
                    "--target",
                    "aarch64-apple-ios",
                ],
            );
            let ok2 = run(
                "cargo",
                &[
                    "build",
                    "--release",
                    "-p",
                    "blink-ffi",
                    "--target",
                    "aarch64-apple-ios-sim",
                ],
            );
            if ok1 && ok2 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        _ => {
            println!("BlinkIM xtask commands:");
            println!("  cargo xtask pre-commit    Fast local gate (check-loc + clippy + core/store tests)");
            println!("  cargo xtask ci            Full local Rust CI gate (check-loc + clippy + workspace tests)");
            println!("  cargo xtask test          Run all workspace unit & E2E tests");
            println!("  cargo xtask check         Check entire 11-crate workspace");
            println!("  cargo xtask check-loc     Enforce <=500 LOC limit & ratchet baseline");
            println!("  cargo xtask gen-bindings    Generate Kotlin & Swift UniFFI bindings");
            println!("  cargo xtask check-bindings  Verify generated Kotlin & Swift bindings match blink-ffi");
            println!("  cargo xtask build-android Build Android JNI libs (.aar pipeline)");
            println!("  cargo xtask build-ios     Build iOS static libs (XCFramework pipeline)");
            println!("  cargo xtask gen-icons     Generate Lucide icon atlas, Rust & Kotlin bindings");
            println!("  cargo xtask gen-windows-icons  Generate Windows icons from the macOS SVG");
            ExitCode::SUCCESS
        }
    }
}
