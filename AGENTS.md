# BlinkIM — Agent & Contributor Guidelines (`AGENTS.md`)

This file is the concise, authoritative playbook for AI coding agents and human contributors working in this repository. For deep architecture, engineering, and UI details, read:
- `docs/ENGINEERING_SPEC.md` (engineering standards, module layout, SDD + TDD)
- `docs/ARCHITECTURE.md` (protocol v2, E2EE, QUIC split channels, SQLite v2 + in-memory FTS5)
- `docs/DESIGN_SYSTEM.md` (Floating Mist Glass 60-30-10 tokens & component rules)

---

## 1. Repository Layout & Strict Dependency Direction

Dependencies must remain strictly acyclic:

```text
blink-core (+ blink-i18n)
  ├── blink-crypto     (Ed25519/X25519, SPAKE2, XChaCha20-Poly1305, BLINKBK2 backup, Group Epoch, TOTP)
  ├── blink-store      (SQLite WAL v2 binary sealed storage, in-memory FTS5, backup re-sealing, blob GC)
  ├── blink-net        (QUIC split control/blob channels, mDNS + UDP fallback discovery)
  └── blink-clipboard  (cross-platform text/PNG clipboard + anti-loop guard)
        └── blink-sdk  (headless BlinkClient, messaging, pairing, SelfCluster, transfer/, quick_drop/, totp/, backup/)
              ├── blink-ffi (UniFFI 0.28 strongly-typed enums/records/events)
              │     ├── mobile/android (Jetpack Compose + Material 3)
              │     └── mobile/ios     (SwiftUI + BlinkFFI.xcframework)
              └── blink-app + blink (desktop UI on cpui 0.4.3, + blink-webdav LAN server)
```

Supporting crates: `crates/blink-bench` (5-layer benchmarks) and `xtask` (CI checks, UniFFI bindings, Lucide icons).

---

## 2. Hard Engineering Gates (Zero-Tolerance)

1. **Single-File Size Limit (`≤ 500` LOC)**:
   - Every handwritten `.rs`, `.kt`, and `.swift` file MUST stay `≤ 500` lines (target 200–450).
   - `xtask/loc_baseline.txt` is at **0 legacy entries** — never add new exemptions or re-introduce baseline entries.
   - Auto-generated files (`icons.rs`, `BlinkIcons.kt`, `blink_ffi.kt`, `blink_ffi.swift`) and `.ftl` localization files are exempt.
2. **Zero Warnings**:
   - `cargo clippy --workspace --all-targets -- -D warnings` must pass cleanly.
3. **UniFFI Binding Parity**:
   - Whenever `crates/blink-ffi` public types, enums, errors, or methods change, run `cargo run -p xtask -- gen-bindings` and keep `mobile/android/generated/uniffi/blink_ffi/blink_ffi.kt` and `mobile/ios/generated/blink_ffi.swift` in sync.
   - Verify with `cargo run -p xtask -- check-bindings`.
   - Never expose raw `u8` magic status codes over FFI — use `#[derive(uniffi::Enum)]` and structured `FfiBlinkError` variants.
4. **Protocol & Storage Backward Compatibility**:
   - Append new `ControlFrame` / `BlinkEvent` variants at the end of enums (bincode compatibility) and protect new optional fields with `#[serde(default)]`.
   - Never write plaintext messages, TOTP secrets, or FTS5 indexes to disk; TOTP must remain fail-closed when local storage encryption is disabled.
5. **SDD + TDD Discipline**:
   - For non-trivial features or cross-layer refactors, draft a spec using `docs/specs/TEMPLATE.md` (`docs/specs/<YYYY-MM-DD>-<slug>.md`), write failing tests first (Red), implement minimal passing code (Green), then refactor within the `≤ 500` LOC budget (Refactor).

---

## 3. Architecture & UI Boundaries

- **Rust SDK (`blink-sdk`)**:
  - Keep `lib.rs` as a thin `BlinkClient` facade; place domain logic in dedicated modules/subdirectories (`transfer/`, `quick_drop/`, `totp/`, `backup/`, `self_cluster/`, `dispatch/`, etc.).
  - Never scatter `#[cfg(target_os = ...)]` inside `blink-sdk` to bypass `PlatformAdapters`.
- **Desktop (`crates/blink-app`)**:
  - Respect L0 (`theme.rs`), L1 (`components/`), L2 (`views/<domain>/`), state (`state/`, incl. `app_backup.rs`), dialogs (`dialogs/`, incl. `app_backup.rs`), `desktop_os/` (notifications + Windows/Linux system tray), and declarative `toolbox.rs`.
- **Android (`mobile/android`)**:
  - UI talks to thin `BlinkViewModel` backed by `BlinkEngineGateway` + domain controllers (`ChatController`, `DevicesController`, `TotpController`, `QuickDropController`, `ClipboardController`, `AppBackupController`) and `BlinkUiModels.kt`.
  - Keep pure JVM unit tests in `src/test/` using `FakeBlinkEngineGateway` (`BlinkControllersTest`).
  - Keep `FLAG_SECURE` active on the 2FA TOTP screen and suppress clipboard broadcast when copying TOTP codes.
- **iOS (`mobile/ios`)**:
  - UI talks to thin `BlinkViewModel` backed by `protocol BlinkEngineGateway: Sendable` (`Engine/`) + `@MainActor` domain `Stores/` (`ChatStore`, `DevicesStore`, `TotpStore`, `QuickDropStore`, `ClipboardStore`, `AppBackupStore`).
  - Keep L0 tokens in `Theme/BlinkPalette.swift`, L1 primitives in `Components/`, L2 views in `Views/<Domain>/`, and declarative tools in `Views/Toolbox/BlinkToolboxRegistry.swift`.
  - Maintain `Tests/BlinkIMTests/` with `MockBlinkEngineGateway`.
- **Cross-Platform UI & Localization**:
  - Follow Floating Mist Glass 60-30-10 (`docs/DESIGN_SYSTEM.md`): no hardcoded colors/hexes in feature views, no opaque white headers with hard dividers.
  - Never hardcode UI copy; always update all 4 locales (`zh-CN`, `en-US`, `ja-JP`, `ko-KR`) in `blink-i18n`, `mobile/android/.../ui/i18n/`, and `mobile/ios/Sources/BlinkIM/I18n/`.
  - Every icon button must provide accessibility metadata (`tooltip` on Desktop, `contentDescription` on Android, `.accessibilityLabel(...)` on iOS).

---

## 4. Standing Product & Workflow Rules

- **Quick Drop Scope**: Quick Drop is strictly for direct LAN transfers to discovered/paired BlinkIM peers with zero chat-DB/FTS5 pollution. Do **NOT** add temporary QR/manual `IP:Port` Quick Drop targets or LocalSend-style temporary LAN web sharing.
- **No Signing / No Unsolicited Redesign**: Do not add or require code signing, APK signing, or iOS provisioning profiles for local builds/tests, and do not redesign the Mist Glass visual system unless explicitly requested.
- **Git Hygiene**: Do **NOT** run `git commit` or `git push` unless the user explicitly asks to commit.

---

## 5. Verification Commands

Run these before reporting work complete:

```bash
# 1. Full Rust + LOC + UniFFI binding + Clippy + Workspace Tests gate
cargo run -p xtask -- ci

# 2. Android unit tests & Debug APK (when Android files or FFI changed)
gradle -p mobile/android :app:testDebugUnitTest :app:assembleDebug

# 3. iOS Simulator build-for-testing / unit tests (when iOS files or FFI changed)
xcodebuild build-for-testing \
  -project mobile/ios/BlinkIM.xcodeproj \
  -scheme BlinkIM \
  -destination 'generic/platform=iOS Simulator' \
  CODE_SIGNING_ALLOWED=NO

# 4. Full cross-platform E2E verification (Rust CI + Android + iOS; add --live for simulator interop)
./scripts/e2e-cross-platform.sh

# 5. Optional local performance benchmark (not in CI)
./scripts/run-benchmarks.sh --quick
```

> Note: On macOS with Xcode 27+, if `xcodebuild` macro plugin execution hits a sandbox issue in restricted environments, pass `OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -disable-sandbox'`.
