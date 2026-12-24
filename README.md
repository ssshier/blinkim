<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/blinkim-icon-dark.svg">
  <img src="assets/blinkim-icon.svg" alt="BlinkIM" width="84" height="84">
</picture>

# BlinkIM

A LAN-first, local-first, end-to-end encrypted cross-platform messenger & device utility suite.

**English** | [简体中文](README.zh-CN.md)

[License: Apache-2.0](LICENSE) · Rust · Built with CPUI 0.4.3 · macOS · Windows · Linux · Android · iOS

</div>

## Overview

BlinkIM is a zero-server, end-to-end encrypted instant messenger and personal device workspace built on a shared Rust core, UniFFI bindings, and native clients for desktop (`cpui 0.4.3`), Android (Jetpack Compose), and iOS (SwiftUI).

Every device generates its own cryptographic identity (`BLAKE3(Ed25519_pub)`), discovers peers over the local network via mDNS/UDP or direct `IP:Port`, communicates over split-channel QUIC, and seals all local data at rest in SQLite WAL with in-memory full-text search.

| Dimension | Design |
| --- | --- |
| Identity & Trust | Zero-registration `Device-as-Identity`, mutual 6-digit SPAKE2 pairing, `SelfCluster` auto-linking & revocation tombstones |
| Transport | Split-channel QUIC (`Control/Message` isolated from `BlobChunkRaw`), mDNS (`_blinkim._udp.local.`) + UDP fallback + manual `IP:Port` |
| File Transfer | 1 MiB in-place XChaCha20-Poly1305 chunked streaming, 4-stage sender pipeline, `.blinkpart` crash-resilient resume & cancel |
| Local Storage | SQLite WAL v2 binary ChaCha20-Poly1305 sealed rows, in-memory `FTS5` with async hydration (`> 5,000` msgs), automatic 1 GiB quota GC |
| Encrypted Backup | Cross-platform `.blinkbackup` (`BLINKBK2`) 1 MiB streaming AEAD archive with `O(1)` manifest preview, Merge & Replace Identity restore |

## Features

| Area | Capabilities |
| --- | --- |
| **Messaging** | 1:1 E2EE chats, Self device-cluster channel, encrypted groups with Epoch key rotation (16-epoch rolling window), pinned chats, reply quotes, emoji reactions, recall, forwarding, in-chat search, typing indicators, persisted drafts, paginated history, floating jump-to-bottom unread pills, and inline image thumbnails with full-screen preview |
| **Discovery & Trust** | Zero central server; mDNS + UDP broadcast discovery and cross-subnet manual `IP:Port` connect; 6-digit mutual SPAKE2 pairing (`Verified` / `SelfCluster`); PIN-less Ed25519-signed `SelfCluster` upgrade; HLC-versioned `SelfClusterRoster` auto-linking with revocation tombstones |
| **File Transfer** | 1 MiB (`DEFAULT_CHUNK_SIZE`) raw chunk streams (`StreamKind::BlobChunkRaw`) with in-place `FileChunkCipher`, up to 64-chunk batched requests, `.blinkpart` + 500 ms `chunk_bitmap` resume across restarts, instant cancel (`BlobFrame::Cancel`), full BLAKE3 verification, and auto-download up to 5 MiB |
| **Quick Drop** | Direct LAN transfer of single/multiple files, photos, and folders to online peers without polluting `blobs/`, chat `messages`, or in-memory `FTS5`; supports desktop drag-and-drop, Android share sheet (`.QuickDropShareActivity`), receive policies (`AutoAcceptSelf` / `AutoAcceptAll` / `AlwaysAsk`), pre-hash skip above 256 MiB, and saves directly to system Downloads (`Downloads/BlinkIM`) |
| **LAN WebDAV** | Built-in desktop LAN WebDAV server (`blink-webdav`) with per-directory shares, live read-only/read-write toggle, Basic auth, symlink/path-traversal sandboxing, Range streaming, and access logs |
| **2FA Authenticator** | RFC 6238 TOTP (SHA1 / SHA256 / SHA512, 6/8 digits), `otpauth://totp/` QR scanning, Google Authenticator migration URI import/export, duplicate detection, pinning, and notes; fail-closed encrypted storage, `SelfCluster`-only LWW CRDT sync, Android `FLAG_SECURE`, and clipboard-broadcast suppression on copy |
| **Clipboard** | Cross-device text and PNG capture, chunked fetch, and write-back (payloads `> 10 MiB` auto-degrade to on-demand file cards), 16-entry BLAKE3 anti-loop ring buffer, 500-item local history trim; auto-sync defaults to off and writes back only within `SelfCluster` |
| **Encrypted Backup** | Unified cross-platform `.blinkbackup` (`BLINKBK2`) streaming 1 MiB AEAD archive (`PBKDF2-HMAC-SHA256`, 600,000 iterations, ≥ 8-char passphrase) with tail-positioned encrypted Manifest for `O(1)` preview and full-stream BLAKE3 check; supports **Merge into Current** (no silent trust escalation) and **Replace Identity** (pre-validated before engine shutdown, atomic staging + rollback, desktop hot-reload) |
| **Storage & Search** | SQLite WAL v2 binary sealed columns (plaintext never touches disk), in-memory `FTS5` (`unicode61`) with background hydration above 5,000 messages, strict isolation between managed cache (`is_managed = 1`) and external user files, automatic startup quota GC (1 GiB default) + Settings cleanup |
| **Interface** | Unified **Floating Mist Glass 60-30-10** design across Desktop, Android, and iOS; 6 low-saturation accent palettes with light/dark modes, 4 locales (`zh-CN` / `en-US` / `ja-JP` / `ko-KR`), desktop `Cmd/Ctrl+K` command palette, macOS/Windows notifications, and Windows/Linux system tray (`close_to_background`) |

## Platforms

| Platform | UI & Runtime Stack | Build / Package |
| --- | --- | --- |
| **macOS** | Rust + `cpui 0.4.3` + Lucide icons | `./scripts/build-macos.sh` → `dist/BlinkIM.app` (ad-hoc signed) |
| **Windows** | Rust + `cpui 0.4.3` + `Shell_NotifyIconW` tray | `.\scripts\build-windows.ps1` → Inno Setup `dist/BlinkIM-<ver>-windows-x86_64-setup.exe` |
| **Linux** | Rust + `cpui 0.4.3` + `ksni` tray | `cargo build --release -p blink` |
| **Android** | Kotlin + Jetpack Compose + Material 3 + UniFFI | `./scripts/build-android-jni.sh` + `gradle -p mobile/android :app:assembleDebug` |
| **iOS** | SwiftUI + `BlinkFFI.xcframework` + XcodeGen | `./mobile/ios/scripts/build-xcframework.sh` + `xcodegen generate` |

## Building from Source

### Desktop

```bash
# Run the native desktop client
cargo run -p blink

# Build macOS release bundle (dist/BlinkIM.app)
./scripts/build-macos.sh
```

On Windows x64, install the Rust MSVC toolchain, Windows SDK, and Inno Setup 6, then run:

```powershell
.\scripts\build-windows.ps1
```

The Windows installer installs to the current user directory by default and preserves `%LOCALAPPDATA%\BlinkIM` on uninstall. Generated installers are unsigned. Pass `-CargoConfig` if you need to override Cargo `--config` flags (e.g., a registry mirror).

### Android

Requires `cargo-ndk`, JDK 17, Android SDK, and Android NDK:

```bash
cargo install cargo-ndk --locked
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

./scripts/build-android-jni.sh
gradle -p mobile/android :app:assembleDebug
# Output: mobile/android/app/build/outputs/apk/debug/app-debug.apk
```

### iOS

Requires full Xcode, XcodeGen, and Rust iOS targets (`aarch64-apple-ios`, `aarch64-apple-ios-sim`):

```bash
./mobile/ios/scripts/build-xcframework.sh
cd mobile/ios && xcodegen generate
# Or build Rust iOS static libraries only:
cargo run -p xtask -- build-ios
```

## Development

```bash
# Full local Rust CI gate (check-loc + check-bindings + clippy -D warnings + workspace tests)
cargo run -p xtask -- ci

# Individual gates & generators
cargo run -p xtask -- check-loc       # Enforce ≤ 500 LOC on all handwritten .rs/.kt/.swift files
cargo run -p xtask -- check-bindings  # Verify Kotlin & Swift UniFFI bindings match blink-ffi
cargo run -p xtask -- gen-bindings    # Regenerate Kotlin & Swift UniFFI bindings
cargo run -p xtask -- gen-icons       # Regenerate Lucide icon bindings for Rust & Kotlin
cargo test --workspace                # Run all Rust unit & end-to-end integration tests

# Android unit tests & Debug APK
gradle -p mobile/android :app:testDebugUnitTest :app:assembleDebug

# iOS unsigned Simulator build & XCTest
xcodebuild test -project mobile/ios/BlinkIM.xcodeproj -scheme BlinkIM \
  -destination 'platform=iOS Simulator,name=iPhone 16' CODE_SIGNING_ALLOWED=NO

# Full cross-platform verification (Rust CI + Android + iOS; add --live for simulator interop)
./scripts/e2e-cross-platform.sh

# Local 5-layer performance benchmarks (on demand; --compare <baseline.json> checks 15% regression gate)
./scripts/run-benchmarks.sh --quick
./scripts/run-benchmarks.sh --full --json target/bench.json --markdown target/bench.md
```

### Workspace Structure

| Crate / Directory | Responsibility |
| --- | --- |
| `crates/blink-core` | Protocol v2 frames, device/chat/message IDs, 64-bit HLC, TOTP, backup models, and unified errors |
| `crates/blink-crypto` | Ed25519/X25519, SPAKE2, `FileChunkCipher`, `BLINKBK2` streaming backup codec, Group Epoch keys, and RFC 6238 TOTP |
| `crates/blink-store` | SQLite WAL v2 binary sealed storage, in-memory `FTS5` (async hydration), backup export/import re-sealing, and blob GC |
| `crates/blink-net` | QUIC split-channel transport (`Control/Message` vs `BlobChunkRaw`) and mDNS / UDP discovery |
| `crates/blink-clipboard` | Cross-platform text/PNG clipboard read/write and BLAKE3 anti-loop ring guard |
| `crates/blink-sdk` | Headless `BlinkClient` engine: messaging, pairing, `SelfCluster`, transfer, Quick Drop, TOTP, backup, and GC |
| `crates/blink-ffi` | UniFFI 0.28 strongly-typed enums/records/events and `uniffi-bindgen` binary |
| `crates/blink-i18n` | Fluent localization bundles (`zh-CN` / `en-US` / `ja-JP` / `ko-KR`) |
| `crates/blink-webdav` | Desktop LAN WebDAV file-sharing server |
| `crates/blink-app` | Native desktop UI (`cpui 0.4.3`), state, dialogs, notifications, and system tray |
| `crates/blink` | Desktop executable entry point |
| `crates/blink-bench` | 5-layer performance benchmark suite (`crypto` / `store` / `net` / `sdk+ffi` / `app`) |
| `mobile/android` | Jetpack Compose + Material 3 Android client and JVM controller unit tests |
| `mobile/ios` | SwiftUI iOS client (`BlinkFFI.xcframework`, XcodeGen) and `XCTest` store unit tests |
| `xtask` | CI gates (`check-loc` / `check-bindings` / `clippy` / `test`), binding & Lucide icon generators |

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Layered architecture, protocol v2, E2EE, QUIC split channels, SQLite v2 + in-memory FTS5, and `BLINKBK2` backup design
- [docs/ENGINEERING_SPEC.md](docs/ENGINEERING_SPEC.md) — Engineering standards, `≤ 500` LOC file gate, module boundaries, and SDD+TDD workflow
- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) — Cross-platform Floating Mist Glass 60-30-10 design tokens and component rules
- [docs/specs/](docs/specs/) — Feature specifications (including [PC WebDAV Server](docs/specs/2026-12-21-pc-webdav-server.md) and [App-Level Encrypted Backup](docs/specs/2026-12-23-app-encrypted-backup.md))
- [AGENTS.md](AGENTS.md) — Contributor & AI coding agent playbook

## Acknowledgments

- Visual hierarchy, glassmorphism surfaces, and the 6 low-saturation accent palettes draw inspiration from **dsh-Go**.
- Desktop rendering is built on **CPUI** (`cpui 0.4.3`), and in-app icons are powered by **Lucide**.

## License

BlinkIM is licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).
