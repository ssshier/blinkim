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

## Preview

### Walkthrough — Pairing · Chat · Groups · Quick Drop · 2FA · Clipboard · LAN WebDAV

<p align="center">
  <img src="assets/screenshots/demo-overview.gif" alt="BlinkIM 7-in-1 Cross-Platform Demo: Pairing, Chat, Groups, Quick Drop, 2FA, Clipboard, and LAN WebDAV" width="100%">
</p>

### Desktop (macOS · Windows · Linux)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/desktop-chat-dark.png">
    <img src="assets/screenshots/desktop-chat-light.png" alt="BlinkIM Desktop E2EE Chat" width="100%">
  </picture>
</p>

<details>
  <summary>More Desktop Screenshots (2FA Authenticator Dark Mode · LAN WebDAV Server)</summary>
  <p align="center">
    <img src="assets/screenshots/desktop-totp-dark.png" alt="BlinkIM Desktop 2FA Authenticator (Dark Mode)" width="100%">
  </p>
  <p align="center">
    <img src="assets/screenshots/desktop-webdav.png" alt="BlinkIM Desktop LAN WebDAV Server" width="100%">
  </p>
</details>

### Mobile (Android · iOS)

<table align="center">
  <tr>
    <td align="center" width="25%"><img src="assets/screenshots/android-chat.png" width="210" alt="Android E2EE Chat"><br><sub>Android · E2EE Chat</sub></td>
    <td align="center" width="25%"><img src="assets/screenshots/android-quickdrop.png" width="210" alt="Android Quick Drop"><br><sub>Android · Quick Drop</sub></td>
    <td align="center" width="25%"><img src="assets/screenshots/ios-messages.png" width="210" alt="iOS Messages"><br><sub>iOS · Messages</sub></td>
    <td align="center" width="25%"><img src="assets/screenshots/ios-toolbox.png" width="210" alt="iOS Toolbox"><br><sub>iOS · Toolbox & 2FA</sub></td>
  </tr>
</table>

## Overview

BlinkIM is a zero-server, end-to-end encrypted LAN messenger and personal device workspace powered by a shared Rust core (`UniFFI`) with native UIs on macOS, Windows, Linux (`cpui`), Android (Jetpack Compose), and iOS (SwiftUI). No accounts, no cloud relay, and no plaintext on disk.

| Pillar | Highlights |
| --- | --- |
| **Zero-Server Identity** | Local Ed25519 device identity, 6-digit SPAKE2 pairing, and `SelfCluster` auto-linking across your own devices |
| **Direct LAN Transport** | Split-channel QUIC (messages isolated from bulk transfers) with mDNS/UDP discovery and manual `IP:Port` |
| **Sealed Local Storage** | All messages, metadata, and 2FA secrets encrypted at rest in SQLite WAL with pure in-memory FTS5 search |
| **Cross-Platform Native** | Unified Floating Mist Glass UI (light/dark, 6 accents, 4 locales) and portable encrypted `.blinkbackup` archives |

## Features

| Feature | What It Does |
| --- | --- |
| **Messaging** | 1:1 E2EE chats and a personal `My Devices` channel with replies, reactions, recall, forwarding, search, drafts, and inline image preview |
| **Encrypted Groups** | LAN group chats with automatic Epoch key rotation and member invite/removal |
| **Discovery & Pairing** | Automatic mDNS/UDP discovery (with TUN proxy bypass, UDP unicast replies, and iOS Bonjour), cross-subnet `IP:Port` connect, 6-digit SPAKE2 / one-tap QR pairing, and `SelfCluster` trust |
| **File Transfer** | Resumable, BLAKE3-verified chunked QUIC transfers with instant cancel and auto-download for small files |
| **Quick Drop** | Direct LAN drop of files, photos, and folders straight to `Downloads/BlinkIM` with zero chat/search clutter; supports desktop drag-and-drop, OS right-click menu, Android share sheet, and iOS Share Extension |
| **2FA Authenticator** | RFC 6238 TOTP with QR scan and Google Authenticator import/export, synced E2EE only within `SelfCluster` (`FLAG_SECURE` & clipboard-guard protected) |
| **Clipboard** | Cross-device text and PNG clipboard history with BLAKE3 anti-loop guard and opt-in `SelfCluster` auto-sync |
| **Desktop LAN WebDAV** | Built-in desktop WebDAV file server (`blink-webdav`) with Basic auth, sandboxed folder shares, live read-only/read-write toggle, and streaming |
| **Encrypted Backup & Storage** | Password-protected `.blinkbackup` export/restore (Merge or Replace Identity) plus automatic cache quota cleanup |
| **Native Experience** | Floating Mist Glass UI (light/dark, 6 accents, 4 locales; progressive iOS Liquid Glass & Android floating swipe cards), desktop `Cmd/Ctrl+K` command palette, system tray, signed auto-updates, and Android keep-alive & quick-reply notifications |

## Platforms

| Platform | UI & Runtime Stack | Build / Package |
| --- | --- | --- |
| **macOS** | Rust + `cpui 0.4.3` + Lucide icons | `./scripts/build-macos.sh` → `dist/BlinkIM.app` (ad-hoc signed) |
| **Windows** | Rust + `cpui 0.4.3` + `Shell_NotifyIconW` tray | `.\scripts\build-windows.ps1` → Inno Setup `dist/BlinkIM-<ver>-windows-x86_64-setup.exe` |
| **Linux** | Rust + `cpui 0.4.3` + `ksni` tray | `./scripts/build-linux-appimage.sh` → `dist/BlinkIM-<ver>-linux-<arch>.AppImage` (and `.tar.gz`) |
| **Android** | Kotlin + Jetpack Compose + Material 3 + UniFFI | `./scripts/build-android-jni.sh` + `gradle -p mobile/android :app:assembleDebug` |
| **iOS** | SwiftUI (progressive Liquid Glass) + Share Extension + `BlinkFFI.xcframework` | `./mobile/ios/scripts/build-xcframework.sh` + `xcodegen generate` |

## Building from Source

### Desktop

```bash
# Run the native desktop client
cargo run -p blink

# Build macOS release bundle (dist/BlinkIM.app)
./scripts/build-macos.sh

# Build Linux AppImage (on Linux; produces dist/BlinkIM-<ver>-linux-<arch>.AppImage)
./scripts/build-linux-appimage.sh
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
| `mobile/ios` | SwiftUI iOS client (`BlinkFFI.xcframework`, XcodeGen), `ShareExtension` (App Group handoff), and `XCTest` store unit tests |
| `packaging/linux` | FreeDesktop `.desktop` entry (`blinkim.desktop`) for Linux AppImage and `.tar.gz` releases |
| `website` | Bilingual static landing page (`en` / `zh-CN`) assembled via `./scripts/build-website.sh` |
| `xtask` | CI gates (`check-loc` / `check-bindings` / `clippy` / `test`), binding & Lucide icon generators |

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — Layered architecture, protocol v2, E2EE, QUIC split channels, SQLite v2 + in-memory FTS5, and `BLINKBK2` backup design
- [docs/ENGINEERING_SPEC.md](docs/ENGINEERING_SPEC.md) — Engineering standards, `≤ 500` LOC file gate, module boundaries, and SDD+TDD workflow
- [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) — Cross-platform Floating Mist Glass 60-30-10 design tokens and component rules
- [docs/specs/](docs/specs/) — Feature specifications ([PC WebDAV Server](docs/specs/2026-12-21-pc-webdav-server.md), [App-Level Encrypted Backup](docs/specs/2026-12-23-app-encrypted-backup.md), [Signed Auto-Update](docs/specs/2026-12-25-auto-update.md), [Desktop Share & Android Keep-Alive](docs/specs/2026-12-25-desktop-share-and-android-keepalive.md))
- [AGENTS.md](AGENTS.md) — Contributor & AI coding agent playbook

## Acknowledgments

- Visual hierarchy, glassmorphism surfaces, and the 6 low-saturation accent palettes draw inspiration from **dsh-Go**.
- Desktop rendering is built on **CPUI** (`cpui 0.4.3`), and in-app icons are powered by **Lucide**.

## License

BlinkIM is licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).
