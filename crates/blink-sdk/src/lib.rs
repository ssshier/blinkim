//! `blink-sdk`: Cross-platform Headless IM Engine Facade (`BlinkClient`).
//! Supports 1v1 E2EE Chat, Group Epoch key rotation & distribution, Gossip offline catch-up,
//! BLAKE3 chunked file transfer with bounded concurrency & bitmap resume, signed control frames,
//! two-way SPAKE2 device pairing, and anti-loop background clipboard sync.

mod quick_drop;
mod self_cluster;
mod totp;
mod transfer;

pub use blink_core::{
    BlobGcReport, BlobStorageStats, PairingQrPayload, QuickDropDirection, QuickDropFileMeta,
    QuickDropReceivePolicy, QuickDropSessionView, QuickDropStatus, TotpImportReport,
    DEFAULT_CHUNK_SIZE,
};
pub use quick_drop::{
    sanitize_quick_drop_rel_path, QUICK_DROP_MAX_HISTORY, QUICK_DROP_PREHASH_LIMIT_BYTES,
};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use blink_clipboard::SystemClipboard;
use blink_clipboard::{prepare_clipboard_payload, ClipboardAntiLoopGuard, PreparedClipboard};
use blink_core::{
    current_wall_ms, AppLifecycleState, BlinkError, BlinkEvent, BlinkResult, BlobRecord,
    ClipboardContentType, ClipboardItemRecord, ControlFrame, ConversationId, ConversationSummary,
    ConversationType, DeliveryState, DeviceId, DeviceInfo, EncryptedMessageEnvelope, HlcClock,
    HlcTimestamp, MemberRole, MessageBody, MessageId, MessageView, PlatformOs, SearchHit,
    TrustLevel, DEFAULT_AUTO_DOWNLOAD_LIMIT,
};
use blink_crypto::{
    aead_decrypt, aead_encrypt, generate_pairing_pin, hash_stream, DeviceIdentity, FileChunkCipher,
    GroupKeyManager, GroupKeyProvider, Spake2PairingSession, StoredIdentitySecret,
};
use blink_net::{BlinkNetNode, NetInbound, BLOB_CHANNEL_CAPACITY, CONTROL_CHANNEL_CAPACITY};
use blink_store::BlinkStore;
use parking_lot::{Mutex, RwLock};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs::File;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, Instant};
use tokio::runtime::{Builder as RuntimeBuilder, Runtime};
use tokio::sync::{broadcast, mpsc, Semaphore};
use transfer::{ActiveDownload, MAX_OPEN_SEND_FILES};
pub use transfer::{DEFAULT_MANAGED_BLOB_QUOTA_BYTES, DEFAULT_ORPHAN_MIN_AGE_SECS};

pub(crate) const MAX_CONCURRENT_CHUNK_REQUESTS: usize = 16;
const MAX_CONCURRENT_BLOB_TASKS: usize = 8;
const DEVICE_LAST_SEEN_PERSIST_INTERVAL_MS: u64 = 60_000;
const KEY_SYNC_COOLDOWN: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub struct BlinkConfig {
    pub data_dir: String,
    pub device_name: String,
    pub listen_port: u16,
    pub auto_download_limit: u64,
    pub enable_lan_discovery: bool,
}

impl BlinkConfig {
    pub fn system_device_name() -> String {
        #[cfg(target_os = "macos")]
        if let Ok(output) = std::process::Command::new("/usr/sbin/scutil")
            .args(["--get", "ComputerName"])
            .output()
        {
            let name = String::from_utf8_lossy(&output.stdout);
            if output.status.success() && !name.trim().is_empty() {
                return name.trim().to_owned();
            }
        }
        #[cfg(unix)]
        if let Ok(output) = std::process::Command::new("/bin/hostname").output() {
            let name = String::from_utf8_lossy(&output.stdout);
            if output.status.success() && !name.trim().is_empty() {
                return name.trim().to_owned();
            }
        }
        ["COMPUTERNAME", "HOSTNAME"]
            .iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|name| !name.trim().is_empty())
            .unwrap_or_else(|| std::env::consts::OS.to_owned())
    }

    /// Returns the OS-standard per-user data directory for BlinkIM:
    /// - Windows: `%LOCALAPPDATA%\BlinkIM`
    /// - macOS: `~/Library/Application Support/BlinkIM`
    /// - Linux/Unix: `$XDG_DATA_HOME/blinkim` or `~/.local/share/blinkim`
    pub fn default_data_dir() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                if !local.is_empty() {
                    return PathBuf::from(local).join("BlinkIM");
                }
            }
            if let Ok(profile) = std::env::var("USERPROFILE") {
                if !profile.is_empty() {
                    return PathBuf::from(profile)
                        .join("AppData")
                        .join("Local")
                        .join("BlinkIM");
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    return PathBuf::from(home)
                        .join("Library")
                        .join("Application Support")
                        .join("BlinkIM");
                }
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
                if !xdg.is_empty() {
                    return PathBuf::from(xdg).join("blinkim");
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                if !home.is_empty() {
                    return PathBuf::from(home)
                        .join(".local")
                        .join("share")
                        .join("blinkim");
                }
            }
        }
        PathBuf::from("./blinkim-data")
    }
}

impl Default for BlinkConfig {
    fn default() -> Self {
        Self {
            data_dir: Self::default_data_dir().to_string_lossy().to_string(),
            device_name: Self::system_device_name(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: true,
        }
    }
}

/// Platform-specific capability adapter (KeyStore / Clipboard / Network / FileIO).
pub trait PlatformAdapters: Send + Sync {
    fn load_identity_secret(&self) -> Option<Vec<u8>>;
    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()>;
    fn read_clipboard_text(&self) -> BlinkResult<String>;
    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()>;
    fn read_clipboard_image_fingerprint(&self) -> Option<[u8; 32]> {
        None
    }
    fn read_clipboard_image_png(&self) -> BlinkResult<Vec<u8>> {
        Err(BlinkError::Clipboard("clipboard image unsupported".into()))
    }
    fn write_clipboard_image_png(&self, _png_bytes: &[u8]) -> BlinkResult<()> {
        Err(BlinkError::Clipboard("clipboard image unsupported".into()))
    }
}

/// Default desktop adapter storing identity secret in `data_dir`.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub struct DesktopAdapters {
    key_path: PathBuf,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl DesktopAdapters {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let mut p = data_dir.into();
        p.push("device_identity.key");
        Self { key_path: p }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl PlatformAdapters for DesktopAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        std::fs::read(&self.key_path).ok()
    }

    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()> {
        if let Some(parent) = self.key_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| BlinkError::Storage(format!("create key dir failed: {e}")))?;
        }
        std::fs::write(&self.key_path, bytes)
            .map_err(|e| BlinkError::Storage(format!("save key failed: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ =
                std::fs::set_permissions(&self.key_path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    fn read_clipboard_text(&self) -> BlinkResult<String> {
        SystemClipboard::read_text()
    }

    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        SystemClipboard::write_text(text)
    }

    fn read_clipboard_image_fingerprint(&self) -> Option<[u8; 32]> {
        SystemClipboard::read_image_fingerprint().ok()
    }

    fn read_clipboard_image_png(&self) -> BlinkResult<Vec<u8>> {
        SystemClipboard::read_image_png()
    }

    fn write_clipboard_image_png(&self, png_bytes: &[u8]) -> BlinkResult<()> {
        SystemClipboard::write_image_png(png_bytes)
    }
}

/// In-memory adapter ideal for unit/integration tests and headless CI.
#[derive(Default)]
pub struct MemoryAdapters {
    secret: Mutex<Option<Vec<u8>>>,
    clipboard: Mutex<String>,
    clipboard_image: Mutex<Option<Vec<u8>>>,
}

impl MemoryAdapters {
    pub fn set_clipboard(&self, text: impl Into<String>) {
        *self.clipboard.lock() = text.into();
        *self.clipboard_image.lock() = None;
    }

    pub fn set_clipboard_image(&self, png_bytes: Vec<u8>) {
        *self.clipboard_image.lock() = Some(png_bytes);
        self.clipboard.lock().clear();
    }

    pub fn get_clipboard_image(&self) -> Option<Vec<u8>> {
        self.clipboard_image.lock().clone()
    }
}

impl PlatformAdapters for MemoryAdapters {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        self.secret.lock().clone()
    }

    fn save_identity_secret(&self, bytes: &[u8]) -> BlinkResult<()> {
        *self.secret.lock() = Some(bytes.to_vec());
        Ok(())
    }

    fn read_clipboard_text(&self) -> BlinkResult<String> {
        Ok(self.clipboard.lock().clone())
    }

    fn write_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        *self.clipboard.lock() = text.to_string();
        Ok(())
    }

    fn read_clipboard_image_png(&self) -> BlinkResult<Vec<u8>> {
        self.clipboard_image
            .lock()
            .clone()
            .ok_or_else(|| BlinkError::Clipboard("no clipboard image".into()))
    }

    fn write_clipboard_image_png(&self, png_bytes: &[u8]) -> BlinkResult<()> {
        *self.clipboard_image.lock() = Some(png_bytes.to_vec());
        Ok(())
    }
}

pub trait BlinkEventListener: Send + Sync {
    fn on_event(&self, event: BlinkEvent);
}

struct PendingPairing {
    started: std::time::Instant,
    phase: PairingPhase,
}

struct ActiveQrPairing {
    pin: String,
    allow_self: bool,
    started: std::time::Instant,
}

enum PairingPhase {
    Initiator {
        pin: String,
        session: Spake2PairingSession,
        allow_self: bool,
    },
    Incoming(Vec<u8>),
    AwaitingProof {
        key: [u8; 32],
        request_self: bool,
    },
}

// SPAKE2 already binds the device IDs and the exchange transcript. Use
// distinct role proofs, never the shared secret itself, on the wire.
fn pairing_proof(key: &[u8; 32], initiator: bool, self_cluster: bool) -> blake3::Hash {
    let mut mac = blake3::Hasher::new_keyed(key);
    mac.update(b"blinkim.pairing.proof.v2");
    mac.update(&[initiator as u8, self_cluster as u8]);
    mac.finalize()
}

const SELF_UPGRADE_REQ_DOMAIN: &[u8] = b"blinkim.self_upgrade.req.v1";
const SELF_UPGRADE_RESP_DOMAIN: &[u8] = b"blinkim.self_upgrade.resp.v1";

struct PendingSelfUpgrade {
    started: Instant,
    nonce: [u8; 16],
    outgoing: bool,
}

fn generate_self_upgrade_nonce() -> [u8; 16] {
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&FileChunkCipher::generate_file_key()[..16]);
    nonce
}

fn self_upgrade_req_bytes(from: DeviceId, to: DeviceId, nonce: &[u8; 16]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(SELF_UPGRADE_REQ_DOMAIN.len() + 32 + 32 + 16);
    buf.extend_from_slice(SELF_UPGRADE_REQ_DOMAIN);
    buf.extend_from_slice(from.as_bytes());
    buf.extend_from_slice(to.as_bytes());
    buf.extend_from_slice(nonce);
    buf
}

fn self_upgrade_resp_bytes(
    from: DeviceId,
    to: DeviceId,
    nonce: &[u8; 16],
    accepted: bool,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(SELF_UPGRADE_RESP_DOMAIN.len() + 32 + 32 + 16 + 1);
    buf.extend_from_slice(SELF_UPGRADE_RESP_DOMAIN);
    buf.extend_from_slice(from.as_bytes());
    buf.extend_from_slice(to.as_bytes());
    buf.extend_from_slice(nonce);
    buf.push(accepted as u8);
    buf
}

fn ack_payload(
    recipient: DeviceId,
    conv: ConversationId,
    msg: MessageId,
    hlc: HlcTimestamp,
) -> Vec<u8> {
    let mut bytes = b"blinkim.delivery.v1".to_vec();
    bytes.extend_from_slice(recipient.as_bytes());
    bytes.extend_from_slice(conv.as_bytes());
    bytes.extend_from_slice(msg.as_bytes());
    bytes.extend_from_slice(&hlc.as_u64().to_le_bytes());
    bytes
}

const PEER_TIMEOUT_MS: u64 = 24_000;

fn device_ui_changed(prev: Option<&DeviceInfo>, next: &DeviceInfo) -> bool {
    let Some(old) = prev else {
        return true;
    };
    old.nickname != next.nickname
        || old.trust_level != next.trust_level
        || old.os != next.os
        || old.last_ip != next.last_ip
        || old.port != next.port
        || old.online != next.online
        || old.ed25519_pub != next.ed25519_pub
        || old.x25519_pub != next.x25519_pub
}

fn heartbeat_signing_bytes(
    device_id: &DeviceId,
    ed25519_pub: &[u8; 32],
    x25519_pub: &[u8; 32],
    listen_port: u16,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(110);
    out.extend_from_slice(b"blinkim.hb.v1");
    out.extend_from_slice(device_id.as_bytes());
    out.extend_from_slice(ed25519_pub);
    out.extend_from_slice(x25519_pub);
    out.extend_from_slice(&listen_port.to_be_bytes());
    out
}

fn recall_signing_bytes(
    conv_id: &ConversationId,
    msg_id: &MessageId,
    sender_id: &DeviceId,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(b"blinkim.recall.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(msg_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out
}

fn reaction_signing_bytes(
    conv_id: &ConversationId,
    msg_id: &MessageId,
    emoji: &str,
    sender_id: &DeviceId,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(96 + emoji.len());
    out.extend_from_slice(b"blinkim.react.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(msg_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(emoji.as_bytes());
    out
}

fn group_key_signing_bytes(
    sender_id: &DeviceId,
    conv_id: &ConversationId,
    epoch: u64,
    nonce: &[u8; 24],
    wrapped_key: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(112 + wrapped_key.len());
    out.extend_from_slice(b"blinkim.gkey.v1");
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(&epoch.to_be_bytes());
    out.extend_from_slice(nonce);
    out.extend_from_slice(wrapped_key);
    out
}

fn group_key_sync_req_signing_bytes(
    conv_id: &ConversationId,
    sender_id: &DeviceId,
    have_epoch: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(90);
    out.extend_from_slice(b"blinkim.gkeysync.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(&have_epoch.to_be_bytes());
    out
}

fn group_member_left_signing_bytes(conv_id: &ConversationId, sender_id: &DeviceId) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    out.extend_from_slice(b"blinkim.gleft.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out
}

fn group_member_removed_signing_bytes(
    conv_id: &ConversationId,
    sender_id: &DeviceId,
    target_id: &DeviceId,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(114);
    out.extend_from_slice(b"blinkim.gremove.v1");
    out.extend_from_slice(conv_id.as_bytes());
    out.extend_from_slice(sender_id.as_bytes());
    out.extend_from_slice(target_id.as_bytes());
    out
}

/// Unified Headless IM Client managing Tokio runtime, SQLite WAL store, E2EE, and QUIC transport.
pub struct BlinkClient {
    config: BlinkConfig,
    runtime: Runtime,
    workers: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    identity: Arc<DeviceIdentity>,
    store: Arc<BlinkStore>,
    clock: Arc<HlcClock>,
    group_keys: Arc<GroupKeyManager>,
    clipboard_guard: Arc<ClipboardAntiLoopGuard>,
    adapters: Arc<dyn PlatformAdapters>,
    net: Arc<BlinkNetNode>,
    events_tx: broadcast::Sender<BlinkEvent>,
    discovered: Arc<RwLock<HashMap<DeviceId, DeviceInfo>>>,
    pending_pairings: Arc<Mutex<HashMap<DeviceId, PendingPairing>>>,
    active_qr_pairing: Arc<Mutex<Option<ActiveQrPairing>>>,
    pending_self_upgrades: Arc<Mutex<HashMap<DeviceId, PendingSelfUpgrade>>>,
    self_weak: OnceLock<Weak<BlinkClient>>,
    active_downloads: Mutex<HashMap<[u8; 32], ActiveDownload>>,
    send_file_cache: Arc<Mutex<VecDeque<([u8; 32], PathBuf, Arc<File>)>>>,
    cancelled_sends: Arc<Mutex<HashMap<(DeviceId, [u8; 32]), Instant>>>,
    device_persisted_at: Mutex<HashMap<DeviceId, u64>>,
    retrying_peers: Arc<Mutex<HashSet<DeviceId>>>,
    key_sync_cooldown: Mutex<HashMap<(ConversationId, DeviceId), Instant>>,
    totp_cache: RwLock<HashMap<[u8; 16], blink_core::TotpEntry>>,
    totp_sync_cooldown: Mutex<HashMap<DeviceId, Instant>>,
    roster_sync_cooldown: Mutex<HashMap<DeviceId, Instant>>,
    quick_drop: Mutex<quick_drop::QuickDropState>,
    lifecycle: RwLock<AppLifecycleState>,
    auto_clipboard_sync: Arc<AtomicBool>,
    shutdown_flag: Arc<AtomicBool>,
}

impl BlinkClient {
    pub fn start(
        config: BlinkConfig,
        adapters: Arc<dyn PlatformAdapters>,
    ) -> BlinkResult<Arc<Self>> {
        let worker_threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(2);
        let runtime = RuntimeBuilder::new_multi_thread()
            .worker_threads(worker_threads)
            .enable_all()
            .thread_name("blink-sdk-worker")
            .build()
            .map_err(|e| BlinkError::Internal(format!("tokio runtime failed: {e}")))?;

        let identity = if let Some(raw) = adapters.load_identity_secret() {
            let stored: StoredIdentitySecret = serde_json::from_slice(&raw)
                .map_err(|e| BlinkError::Crypto(format!("corrupt stored identity: {e}")))?;
            Arc::new(DeviceIdentity::from_stored(&stored))
        } else {
            let id = DeviceIdentity::generate();
            let raw = serde_json::to_vec(&id.export_secret())
                .map_err(|e| BlinkError::Crypto(format!("serialize identity failed: {e}")))?;
            adapters.save_identity_secret(&raw)?;
            Arc::new(id)
        };

        let storage_key = blake3::derive_key(
            "blinkim-local-storage-v1",
            &identity.export_secret().ed25519_secret,
        );
        let store = if config.data_dir == ":memory:" {
            Arc::new(BlinkStore::open_in_memory_with_key(storage_key)?)
        } else {
            let data_root = PathBuf::from(&config.data_dir);
            let _ = std::fs::create_dir_all(data_root.join("blobs"));
            let _ = std::fs::create_dir_all(data_root.join("downloads"));
            let db_path = data_root.join("blinkim.db");
            Arc::new(BlinkStore::open_with_key(db_path, storage_key)?)
        };

        let self_device = DeviceInfo {
            device_id: identity.device_id(),
            nickname: store
                .device_name_override(identity.device_id())?
                .unwrap_or_else(|| config.device_name.clone()),
            ed25519_pub: identity.ed25519_public(),
            x25519_pub: identity.x25519_public(),
            trust_level: TrustLevel::SelfCluster,
            is_self: true,
            os: PlatformOs::current(),
            last_ip: None,
            port: config.listen_port,
            last_seen_at: current_wall_ms(),
            online: true,
        };
        store.upsert_device(&self_device)?;

        let self_conv_id = ConversationId::self_cluster(identity.device_id().as_bytes());
        store.upsert_conversation(&ConversationSummary {
            conv_id: self_conv_id,
            conv_type: ConversationType::SelfCluster,
            title: "我的设备".to_string(),
            current_epoch: 1,
            pinned: true,
            muted: false,
            unread_count: 0,
            last_msg_hlc: HlcTimestamp::default(),
            last_preview: None,
            updated_at: current_wall_ms(),
        })?;
        store.add_conversation_member(self_conv_id, identity.device_id(), MemberRole::Owner, 1)?;

        let (control_tx, mut control_rx) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
        let (blob_tx, mut blob_rx) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
        let net = runtime.block_on(async {
            BlinkNetNode::start_split(
                config.listen_port,
                self_device.clone(),
                control_tx,
                blob_tx,
                config.enable_lan_discovery,
            )
        })?;

        let (events_tx, _) = broadcast::channel(1024);
        let clock = Arc::new(HlcClock::new());
        for entry in store.list_self_cluster_roster()? {
            let _ = clock.receive(entry.updated_hlc);
        }
        let group_keys = Arc::new(GroupKeyManager::new());
        for (conv_id, epoch, key) in store.load_group_keys()? {
            group_keys.install_epoch_key(blink_crypto::GroupEpochKey {
                conv_id,
                epoch,
                key,
            });
        }
        let totp_cache: HashMap<[u8; 16], blink_core::TotpEntry> = store
            .list_totp_entries(true)?
            .into_iter()
            .map(|e| (e.id, e))
            .collect();
        let clipboard_guard = Arc::new(ClipboardAntiLoopGuard::new(identity.device_id()));
        let discovered = Arc::new(RwLock::new(HashMap::new()));
        let auto_clipboard_sync = Arc::new(AtomicBool::new(false));
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        let is_memory_mode = config.data_dir == ":memory:";
        let client = Arc::new(Self {
            config,
            runtime,
            workers: Mutex::new(Vec::new()),
            identity: identity.clone(),
            store: store.clone(),
            clock: clock.clone(),
            group_keys: group_keys.clone(),
            clipboard_guard,
            adapters,
            net: net.clone(),
            events_tx: events_tx.clone(),
            discovered: discovered.clone(),
            pending_pairings: Arc::new(Mutex::new(HashMap::new())),
            active_qr_pairing: Arc::new(Mutex::new(None)),
            pending_self_upgrades: Arc::new(Mutex::new(HashMap::new())),
            self_weak: OnceLock::new(),
            active_downloads: Mutex::new(HashMap::new()),
            send_file_cache: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_OPEN_SEND_FILES))),
            cancelled_sends: Arc::new(Mutex::new(HashMap::new())),
            device_persisted_at: Mutex::new(HashMap::new()),
            retrying_peers: Arc::new(Mutex::new(HashSet::new())),
            key_sync_cooldown: Mutex::new(HashMap::new()),
            totp_cache: RwLock::new(totp_cache),
            totp_sync_cooldown: Mutex::new(HashMap::new()),
            roster_sync_cooldown: Mutex::new(HashMap::new()),
            quick_drop: Mutex::new(quick_drop::QuickDropState::default()),
            lifecycle: RwLock::new(AppLifecycleState::Foreground),
            auto_clipboard_sync,
            shutdown_flag,
        });
        let _ = client.self_weak.set(Arc::downgrade(&client));

        let c_weak = Arc::downgrade(&client);
        client.spawn_worker(async move {
            while let Some(ev) = control_rx.recv().await {
                let Some(c) = c_weak.upgrade() else {
                    break;
                };
                c.handle_net_inbound(ev).await;
            }
        });

        let c_blob_weak = Arc::downgrade(&client);
        let blob_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_BLOB_TASKS));
        client.spawn_worker(async move {
            while let Some(ev) = blob_rx.recv().await {
                let Some(c) = c_blob_weak.upgrade() else {
                    break;
                };
                let Ok(permit) = blob_sem.clone().acquire_owned().await else {
                    break;
                };
                tokio::spawn(async move {
                    let _permit = permit;
                    c.handle_net_inbound(ev).await;
                });
            }
        });

        // A failed dial can block the delivery loop for several seconds per peer.
        // Keep presence independent of that loop, even while the app is suspended.
        let weak = Arc::downgrade(&client);
        client.spawn_worker(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                let Some(c) = weak.upgrade() else { break };
                if c.shutdown_flag.load(Ordering::Relaxed) {
                    break;
                }
                c.expire_peers(current_wall_ms());
            }
        });

        // Retry lost acknowledgments on live connections, and proactively re-establish
        // dropped connections when pending messages are waiting for a known peer.
        let weak = Arc::downgrade(&client);
        client.spawn_worker(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                let Some(c) = weak.upgrade() else { break };
                if c.shutdown_flag.load(Ordering::Relaxed) {
                    break;
                }
                if *c.lifecycle.read() == AppLifecycleState::Suspended {
                    continue;
                }
                let peer_ids: Vec<DeviceId> = c.discovered.read().keys().copied().collect();
                for id in peer_ids {
                    if let Some(addr) = c.net.peer_addr(id) {
                        let has_pending = c.store.has_pending_for(id).unwrap_or(false);
                        if c.net.connected_peer(addr) == Some(id) {
                            if has_pending {
                                c.retry_pending(id, addr);
                            }
                        } else if has_pending {
                            let net = c.net.clone();
                            let hb = c.build_heartbeat();
                            c.runtime.spawn(async move {
                                let _ = net.send_control(addr, &hb).await;
                            });
                        }
                    }
                }
            }
        });

        // Background clipboard auto-sync loop (disabled in `:memory:` test mode)
        if !is_memory_mode {
            let c_clip = Arc::downgrade(&client);
            client.spawn_worker(async move {
                let mut last_seen_key: Option<(u8, [u8; 32])> = None;
                let mut ticker = tokio::time::interval(std::time::Duration::from_millis(1000));
                ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    ticker.tick().await;
                    let Some(c) = c_clip.upgrade() else {
                        break;
                    };
                    if c.shutdown_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    if !c.auto_clipboard_sync.load(Ordering::Relaxed) {
                        continue;
                    }
                    if *c.lifecycle.read() == AppLifecycleState::Suspended {
                        continue;
                    }
                    let prev_key = last_seen_key;
                    let poll_res = tokio::task::spawn_blocking(move || {
                        match c.adapters.read_clipboard_text() {
                            Ok(text) if !text.trim().is_empty() => {
                                let hash = *blake3::hash(text.as_bytes()).as_bytes();
                                let key = (0u8, hash);
                                if prev_key == Some(key) {
                                    return Some(key);
                                }
                                if !c.clipboard_guard.should_ignore_local_event(&hash) {
                                    let _ = c.push_clipboard(c.self_conversation_id());
                                }
                                Some(key)
                            }
                            _ => {
                                if let Some(fp) = c.adapters.read_clipboard_image_fingerprint() {
                                    let key = (1u8, fp);
                                    if prev_key == Some(key) {
                                        return Some(key);
                                    }
                                    if !c.clipboard_guard.should_ignore_local_event(&fp) {
                                        if let Ok(png) = c.adapters.read_clipboard_image_png() {
                                            if !png.is_empty() {
                                                let png_hash = *blake3::hash(&png).as_bytes();
                                                if !c
                                                    .clipboard_guard
                                                    .should_ignore_local_event(&png_hash)
                                                {
                                                    let _ = c
                                                        .push_clipboard(c.self_conversation_id());
                                                }
                                            }
                                        }
                                    }
                                    Some(key)
                                } else if let Ok(png) = c.adapters.read_clipboard_image_png() {
                                    if png.is_empty() {
                                        return prev_key;
                                    }
                                    let png_hash = *blake3::hash(&png).as_bytes();
                                    let key = (2u8, png_hash);
                                    if prev_key == Some(key) {
                                        return Some(key);
                                    }
                                    if !c.clipboard_guard.should_ignore_local_event(&png_hash) {
                                        let _ = c.push_clipboard(c.self_conversation_id());
                                    }
                                    Some(key)
                                } else {
                                    prev_key
                                }
                            }
                        }
                    })
                    .await;
                    if let Ok(next_key) = poll_res {
                        last_seen_key = next_key;
                    }
                }
            });
        }

        if !is_memory_mode {
            let c_gc = Arc::downgrade(&client);
            client.spawn_worker(async move {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let Some(c) = c_gc.upgrade() else {
                    return;
                };
                if c.shutdown_flag.load(Ordering::Relaxed) {
                    return;
                }
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = c.run_blob_gc(
                        transfer::DEFAULT_MANAGED_BLOB_QUOTA_BYTES,
                        transfer::DEFAULT_ORPHAN_MIN_AGE_SECS,
                    );
                })
                .await;
            });
        }

        Ok(client)
    }

    pub fn self_device_id(&self) -> DeviceId {
        self.identity.device_id()
    }

    pub fn self_fingerprint(&self) -> String {
        self.identity.device_id().short_fingerprint()
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.net.local_addr()
    }

    pub fn self_conversation_id(&self) -> ConversationId {
        ConversationId::self_cluster(self.identity.device_id().as_bytes())
    }

    pub fn set_auto_clipboard_sync(&self, enabled: bool) {
        self.auto_clipboard_sync.store(enabled, Ordering::Relaxed);
    }

    pub fn auto_clipboard_sync(&self) -> bool {
        self.auto_clipboard_sync.load(Ordering::Relaxed)
    }

    // Workers that upgrade a weak client reference must release it before the
    // caller drops the runtime or reopens the same database on Windows.
    fn spawn_worker(&self, task: impl std::future::Future<Output = ()> + Send + 'static) {
        let mut workers = self.workers.lock();
        if !self.shutdown_flag.load(Ordering::Relaxed) {
            workers.retain(|worker| !worker.is_finished());
            workers.push(self.runtime.spawn(task));
        }
    }

    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::Relaxed);
        let workers = std::mem::take(&mut *self.workers.lock());
        for worker in &workers {
            worker.abort();
        }
        self.net.shutdown();
        if tokio::runtime::Handle::try_current().is_err() {
            self.runtime.block_on(async {
                for worker in workers {
                    let _ = worker.await;
                }
            });
        }
    }

    pub fn on_app_lifecycle(&self, state: AppLifecycleState) {
        *self.lifecycle.write() = state;
    }

    pub fn device_name(&self) -> String {
        self.net.device_name()
    }

    /// None clears the override and restores the platform name supplied at startup.
    pub fn set_device_name(&self, name: Option<String>) -> BlinkResult<String> {
        let effective = match name.as_deref() {
            Some(value) => {
                let value = value.trim();
                if value.is_empty()
                    || value.chars().count() > 60
                    || value.chars().any(char::is_control)
                {
                    return Err(BlinkError::InvalidArgument("invalid device name".into()));
                }
                value.to_owned()
            }
            None => self.config.device_name.clone(),
        };
        self.store
            .set_local_name(self.self_device_id(), &effective, name.is_some())?;
        self.net.set_device_name(effective.clone());
        let hb = self.build_heartbeat();
        for id in self.discovered.read().keys() {
            if let Some(addr) = self.net.peer_addr(*id) {
                if self.net.connected_peer(addr) == Some(*id) {
                    let net = self.net.clone();
                    let hb = hb.clone();
                    self.runtime.spawn(async move {
                        let _ = net.send_control(addr, &hb).await;
                    });
                }
            }
        }
        Ok(effective)
    }

    pub fn on_network_changed(&self) {
        let mut addrs: HashSet<SocketAddr> = self
            .discovered
            .read()
            .keys()
            .filter_map(|id| self.net.peer_addr(*id))
            .collect();
        if let Ok(stored) = self.store.list_devices() {
            for dev in stored {
                if !dev.is_self && dev.trust_level != TrustLevel::Unverified && dev.port > 0 {
                    if let Some(ip) = dev.last_ip.as_deref().and_then(|s| s.parse().ok()) {
                        addrs.insert(SocketAddr::new(ip, dev.port));
                    }
                }
            }
        }
        let hb = self.build_heartbeat();
        let net = self.net.clone();
        self.runtime.spawn(async move {
            for addr in addrs {
                let _ = net.send_control(addr, &hb).await;
            }
        });
    }

    fn build_heartbeat(&self) -> ControlFrame {
        let device_id = self.identity.device_id();
        let ed25519_pub = self.identity.ed25519_public();
        let x25519_pub = self.identity.x25519_public();
        let listen_port = self.net.local_addr().port();
        let sig_payload =
            heartbeat_signing_bytes(&device_id, &ed25519_pub, &x25519_pub, listen_port);
        let signature = self.identity.sign(&sig_payload).to_vec();
        ControlFrame::Heartbeat {
            device_id,
            nickname: self.device_name(),
            ed25519_pub,
            x25519_pub,
            os: PlatformOs::current(),
            listen_port,
            signature,
        }
    }

    /// Connect to a remote peer by raw `IP:Port` string (triggers signed Heartbeat exchange).
    pub fn connect_manual_address(&self, ip_port: &str) -> BlinkResult<()> {
        let addr: SocketAddr = ip_port
            .trim()
            .parse()
            .map_err(|_| BlinkError::InvalidArgument("invalid IP:Port format".into()))?;
        let hb = self.build_heartbeat();
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &hb).await;
        });
        Ok(())
    }

    pub fn add_manual_peer(&self, peer: DeviceInfo, addr: SocketAddr) -> BlinkResult<()> {
        self.net.register_peer_addr(peer.device_id, addr);
        self.store.upsert_device(&peer)?;
        self.discovered.write().insert(peer.device_id, peer.clone());
        let _ = self.events_tx.send(BlinkEvent::DeviceDiscovered(peer));
        let hb = self.build_heartbeat();
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &hb).await;
        });
        Ok(())
    }

    fn expire_peers(&self, now: u64) {
        for (id, dev) in self.discovered.write().iter_mut() {
            if dev.online
                && now.saturating_sub(dev.last_seen_at) >= PEER_TIMEOUT_MS
                && !self
                    .net
                    .peer_addr(*id)
                    .is_some_and(|addr| self.net.connected_peer(addr) == Some(*id))
            {
                dev.online = false;
                let _ = self.events_tx.send(BlinkEvent::DeviceOffline(*id));
            }
        }
    }

    pub fn list_discovered_devices(&self) -> Vec<DeviceInfo> {
        self.expire_peers(current_wall_ms());
        let mut merged: HashMap<DeviceId, DeviceInfo> = HashMap::new();
        if let Ok(stored) = self.store.list_devices() {
            for mut d in stored {
                if !d.is_self {
                    d.online = false;
                    merged.insert(d.device_id, d);
                }
            }
        }
        for (id, dev) in self.discovered.read().iter() {
            if !dev.is_self {
                merged.insert(*id, dev.clone());
            }
        }
        let mut list: Vec<DeviceInfo> = merged
            .into_values()
            .filter(|d| {
                d.device_id != self.self_device_id()
                    && (d.online || d.trust_level != TrustLevel::Unverified)
            })
            .collect();
        list.sort_by(|a, b| {
            b.online
                .cmp(&a.online)
                .then_with(|| (b.trust_level as u8).cmp(&(a.trust_level as u8)))
                .then_with(|| b.last_seen_at.cmp(&a.last_seen_at))
        });
        list
    }

    /// Delete a paired/discovered peer device and clear its trust state & memberships.
    pub fn remove_device(&self, device_id: DeviceId) -> BlinkResult<()> {
        if device_id == self.identity.device_id() {
            return Err(BlinkError::PermissionDenied(
                "cannot delete local self device".into(),
            ));
        }
        let revocation = self.record_local_self_cluster_revocation(device_id);
        self.pending_pairings.lock().remove(&device_id);
        self.pending_self_upgrades.lock().remove(&device_id);
        self.discovered.write().remove(&device_id);
        let _ = self
            .store
            .remove_conversation_member(self.self_conversation_id(), device_id);
        self.store.delete_device(device_id)?;
        let _ = self.events_tx.send(BlinkEvent::DeviceRemoved(device_id));
        if let Some((tombstone, remaining_peers)) = revocation {
            self.broadcast_self_cluster_entries(
                vec![tombstone],
                Some(device_id),
                Some(remaining_peers),
            );
        }
        Ok(())
    }

    /// Delete a 1v1 chat or group conversation (protects the built-in SelfCluster conversation).
    pub fn delete_conversation(&self, conv_id: ConversationId) -> BlinkResult<()> {
        if conv_id == self.self_conversation_id() {
            return Err(BlinkError::PermissionDenied(
                "cannot delete built-in self cluster conversation".into(),
            ));
        }
        self.group_keys.remove_conversation(conv_id);
        let _ = self.store.delete_group_key(conv_id);
        self.store.delete_conversation(conv_id)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationDeleted(conv_id));
        Ok(())
    }

    /// Pin or unpin a 1v1 or group conversation (the built-in SelfCluster chat stays pinned).
    pub fn set_conversation_pinned(
        &self,
        conv_id: ConversationId,
        pinned: bool,
    ) -> BlinkResult<ConversationSummary> {
        if conv_id == self.self_conversation_id() && !pinned {
            return Err(BlinkError::PermissionDenied(
                "cannot unpin built-in self cluster conversation".into(),
            ));
        }
        if !self.store.set_conversation_pinned(conv_id, pinned)? {
            return Err(BlinkError::NotFound("conversation not found".into()));
        }
        let summary = self
            .store
            .get_conversation(conv_id)?
            .ok_or_else(|| BlinkError::NotFound("conversation not found".into()))?;
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(summary.clone()));
        Ok(summary)
    }

    pub fn data_dir(&self) -> PathBuf {
        PathBuf::from(&self.config.data_dir)
    }

    pub fn blobs_dir(&self) -> PathBuf {
        self.data_dir().join("blobs")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.data_dir().join("downloads")
    }

    pub fn is_storage_encrypted(&self) -> bool {
        self.store.is_encrypted()
    }

    pub fn find_blob(&self, blake3_hash: &[u8; 32]) -> BlinkResult<Option<BlobRecord>> {
        self.store.find_blob(blake3_hash)
    }

    pub fn find_blobs_batch(
        &self,
        hashes: &[[u8; 32]],
    ) -> BlinkResult<HashMap<[u8; 32], BlobRecord>> {
        self.store.find_blobs_batch(hashes)
    }

    pub fn spawn_blocking_io<F: FnOnce() + Send + 'static>(&self, f: F) {
        if !self.shutdown_flag.load(Ordering::Relaxed) {
            let _ = self.runtime.spawn_blocking(f);
        }
    }

    pub fn list_blobs(&self, limit: u32) -> BlinkResult<Vec<BlobRecord>> {
        self.store.list_blobs(limit)
    }

    /// Cache an outbound file into `<data_dir>/blobs/<blake3_hex>` (hard-link first, copy fallback)
    /// so peers can still pull chunks even if the user later moves or deletes the original file.
    fn effective_blobs_dir(&self) -> PathBuf {
        if self.config.data_dir == ":memory:" {
            std::env::temp_dir()
                .join("blinkim-mem-blobs")
                .join(self.self_fingerprint())
        } else {
            self.blobs_dir()
        }
    }

    fn cache_local_blob(&self, src_path: &std::path::Path, blake3_hash: &[u8; 32]) -> (PathBuf, bool) {
        if self.config.data_dir == ":memory:" {
            return (src_path.to_path_buf(), false);
        }
        let dir = self.blobs_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return (src_path.to_path_buf(), false);
        }
        let target = dir.join(hex::encode(blake3_hash));
        if target.exists() {
            return (target, true);
        }
        #[cfg(not(target_os = "android"))]
        if std::fs::hard_link(src_path, &target).is_ok() {
            return (target, true);
        }
        if std::fs::copy(src_path, &target).is_ok() {
            return (target, true);
        }
        (src_path.to_path_buf(), false)
    }

    fn cache_clipboard_bytes(&self, blake3_hash: &[u8; 32], bytes: &[u8]) -> BlinkResult<PathBuf> {
        let dir = self.effective_blobs_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| BlinkError::Storage(format!("create blob dir failed: {e}")))?;
        let target = dir.join(hex::encode(blake3_hash));
        if !target.exists() {
            std::fs::write(&target, bytes)
                .map_err(|e| BlinkError::Storage(format!("write clipboard blob failed: {e}")))?;
        }
        Ok(target)
    }

    pub fn list_clipboard_items(&self, limit: u32) -> BlinkResult<Vec<ClipboardItemRecord>> {
        self.store.list_clipboard_items(limit)
    }

    pub fn list_conversation_members(&self, conv_id: ConversationId) -> BlinkResult<Vec<DeviceId>> {
        self.store.list_conversation_members(conv_id)
    }

    pub fn write_clipboard_text(&self, text: &str) -> BlinkResult<()> {
        self.adapters.write_clipboard_text(text)
    }

    pub fn write_clipboard_image_png(&self, png_bytes: &[u8]) -> BlinkResult<()> {
        self.adapters.write_clipboard_image_png(png_bytes)
    }

    pub fn write_clipboard_image_from_blob(&self, blake3_hash: &[u8; 32]) -> BlinkResult<()> {
        let Some(blob) = self.store.find_blob(blake3_hash)? else {
            return Err(BlinkError::NotFound("clipboard image blob not found".into()));
        };
        let Some(local_path) = blob.local_path else {
            return Err(BlinkError::NotFound("clipboard image not downloaded yet".into()));
        };
        let bytes = std::fs::read(&local_path)
            .map_err(|e| BlinkError::Storage(format!("read clipboard image blob failed: {e}")))?;
        self.adapters.write_clipboard_image_png(&bytes)
    }

    fn begin_pairing(&self, device_id: DeviceId, phase: PairingPhase) {
        let started = std::time::Instant::now();
        self.pending_pairings
            .lock()
            .insert(device_id, PendingPairing { started, phase });
        let pending = self.pending_pairings.clone();
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(120)).await;
            let mut pending = pending.lock();
            if pending
                .get(&device_id)
                .is_some_and(|p| p.started == started)
            {
                pending.remove(&device_id);
                let _ = events.send(BlinkEvent::PairingFailed { device_id });
            }
        });
    }

    pub fn cancel_pairing(&self, device_id: DeviceId) {
        self.pending_pairings.lock().remove(&device_id);
    }

    fn send_pairing_frame(&self, device_id: DeviceId, addr: SocketAddr, frame: ControlFrame) {
        let net = self.net.clone();
        let pending = self.pending_pairings.clone();
        let started = pending.lock().get(&device_id).map(|p| p.started);
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            if net.send_control(addr, &frame).await.is_err() {
                let mut pending = pending.lock();
                if started.is_some() && pending.get(&device_id).map(|p| p.started) == started {
                    pending.remove(&device_id);
                    let _ = events.send(BlinkEvent::PairingFailed { device_id });
                }
            }
        });
    }

    pub fn start_pairing(&self, device_id: DeviceId) -> BlinkResult<String> {
        let addr = self
            .net
            .peer_addr(device_id)
            .ok_or_else(|| BlinkError::Pairing("peer is offline".into()))?;
        let pin = generate_pairing_pin();
        let session = Spake2PairingSession::start_initiator(&pin, self.self_device_id(), device_id);
        let frame = ControlFrame::PairingStart {
            from_device: self.self_device_id(),
            spake_msg: session.outbound_message().to_vec(),
        };
        self.begin_pairing(
            device_id,
            PairingPhase::Initiator {
                pin: pin.clone(),
                session,
                allow_self: false,
            },
        );
        self.send_pairing_frame(device_id, addr, frame);
        Ok(pin)
    }

    /// Submission only. Trust changes are announced through DeviceVerified.
    pub fn confirm_pairing(
        &self,
        device_id: DeviceId,
        pin: &str,
        mark_as_self: bool,
    ) -> BlinkResult<()> {
        if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
            return Err(BlinkError::Pairing("PIN must be 6 digits".into()));
        }
        let mut pairings = self.pending_pairings.lock();
        let pending = pairings
            .get_mut(&device_id)
            .ok_or_else(|| BlinkError::Pairing("no active pairing request".into()))?;
        match &mut pending.phase {
            PairingPhase::Initiator {
                pin: expected,
                allow_self,
                ..
            } => {
                if expected != pin {
                    return Err(BlinkError::Pairing("PIN mismatch".into()));
                }
                *allow_self = mark_as_self;
            }
            PairingPhase::Incoming(peer_msg) => {
                let addr = self
                    .net
                    .peer_addr(device_id)
                    .ok_or_else(|| BlinkError::Pairing("peer is offline".into()))?;
                let session =
                    Spake2PairingSession::start_responder(pin, device_id, self.self_device_id());
                let spake_msg = session.outbound_message().to_vec();
                let key = session.finish(peer_msg)?;
                pending.phase = PairingPhase::AwaitingProof {
                    key,
                    request_self: mark_as_self,
                };
                drop(pairings);
                self.send_pairing_frame(
                    device_id,
                    addr,
                    ControlFrame::PairingProof {
                        from_device: self.self_device_id(),
                        spake_msg,
                        proof: *pairing_proof(&key, false, mark_as_self).as_bytes(),
                        request_self: mark_as_self,
                    },
                );
            }
            PairingPhase::AwaitingProof { .. } => {
                return Err(BlinkError::Pairing("already awaiting confirmation".into()));
            }
        }
        Ok(())
    }

    fn is_usable_lan_ipv4(v4: std::net::Ipv4Addr) -> bool {
        let o = v4.octets();
        let is_benchmark_or_fake_ip = o[0] == 198 && (o[1] == 18 || o[1] == 19);
        let is_cgnat = o[0] == 100 && (64..=127).contains(&o[1]);
        !v4.is_loopback()
            && !v4.is_unspecified()
            && !v4.is_link_local()
            && !v4.is_multicast()
            && !v4.is_broadcast()
            && !is_benchmark_or_fake_ip
            && !is_cgnat
    }

    fn is_virtual_interface_name(name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        const VIRTUAL_PREFIXES: &[&str] = &[
            "utun", "tun", "tap", "wg", "tailscale", "bridge", "vmenet", "docker", "virbr",
            "vboxnet", "vmnet", "awdl", "llw", "anpi", "lo", "gif", "stf", "ppp", "zt", "ham",
            "veth", "cni", "flannel", "podman", "vethernet", "wsl",
        ];
        VIRTUAL_PREFIXES.iter().any(|p| lower.starts_with(p)) || lower.contains("hyper-v")
    }

    fn select_best_lan_ip(
        interfaces: &[(String, std::net::IpAddr)],
        peer_ips: &[std::net::IpAddr],
    ) -> Option<std::net::IpAddr> {
        let peer_v4_prefixes: Vec<[u8; 3]> = peer_ips
            .iter()
            .filter_map(|ip| match ip {
                std::net::IpAddr::V4(v4) if Self::is_usable_lan_ipv4(*v4) => {
                    let o = v4.octets();
                    Some([o[0], o[1], o[2]])
                }
                _ => None,
            })
            .collect();

        let mut best: Option<(i32, &str, std::net::Ipv4Addr)> = None;
        for (name, ip) in interfaces {
            let std::net::IpAddr::V4(v4) = *ip else {
                continue;
            };
            if !Self::is_usable_lan_ipv4(v4) || Self::is_virtual_interface_name(name) {
                continue;
            }
            let o = v4.octets();
            let mut score = 0i32;
            if peer_v4_prefixes.contains(&[o[0], o[1], o[2]]) {
                score += 1000;
            }
            if v4.is_private() {
                score += 200;
                if o[0] == 192 && o[1] == 168 {
                    score += 20;
                }
            }
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("en")
                || lower.starts_with("eth")
                || lower.starts_with("wl")
                || lower.starts_with("wi-fi")
                || lower.starts_with("wifi")
                || lower.starts_with("ethernet")
            {
                score += 100;
                if lower == "en0" || lower == "wlan0" || lower == "eth0" {
                    score += 10;
                }
            }
            let replace = match best {
                None => true,
                Some((best_score, best_name, best_ip)) => {
                    score > best_score
                        || (score == best_score
                            && (name.as_str() < best_name
                                || (name.as_str() == best_name && v4 < best_ip)))
                }
            };
            if replace {
                best = Some((score, name.as_str(), v4));
            }
        }
        best.map(|(_, _, v4)| std::net::IpAddr::V4(v4))
    }

    fn detect_local_lan_ip(&self) -> std::net::IpAddr {
        if let Ok(addrs) = if_addrs::get_if_addrs() {
            let interfaces: Vec<(String, std::net::IpAddr)> = addrs
                .into_iter()
                .map(|iface| {
                    let ip = iface.ip();
                    (iface.name, ip)
                })
                .collect();
            let peer_ips: Vec<std::net::IpAddr> = self
                .discovered
                .read()
                .values()
                .filter(|d| d.online)
                .filter_map(|d| d.last_ip.as_deref()?.parse().ok())
                .collect();
            if let Some(best) = Self::select_best_lan_ip(&interfaces, &peer_ips) {
                return best;
            }
        }
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect("8.8.8.8:80").is_ok() {
                if let Ok(local) = sock.local_addr() {
                    if let std::net::IpAddr::V4(v4) = local.ip() {
                        if Self::is_usable_lan_ipv4(v4) {
                            return std::net::IpAddr::V4(v4);
                        }
                    }
                }
            }
        }
        std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
    }

    /// Generate a single-use `blinkim://pair?...` QR pairing URI valid for 120 seconds.
    /// When another device scans and connects via `connect_and_pair_via_uri`, this node
    /// automatically completes the SPAKE2 handshake without manual PIN entry.
    pub fn create_pairing_qr(
        &self,
        addr_override: Option<String>,
        allow_self: bool,
    ) -> BlinkResult<String> {
        let addr = match addr_override {
            Some(raw) if !raw.trim().is_empty() => {
                let parsed: SocketAddr = raw
                    .trim()
                    .parse()
                    .map_err(|_| BlinkError::InvalidArgument("invalid socket address".into()))?;
                parsed.to_string()
            }
            _ => {
                let local = self.net.local_addr();
                let ip = if local.ip().is_unspecified() {
                    self.detect_local_lan_ip()
                } else {
                    local.ip()
                };
                SocketAddr::new(ip, local.port()).to_string()
            }
        };
        let pin = generate_pairing_pin();
        let started = Instant::now();
        *self.active_qr_pairing.lock() = Some(ActiveQrPairing {
            pin: pin.clone(),
            allow_self,
            started,
        });
        let active_qr = self.active_qr_pairing.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(120)).await;
            let mut guard = active_qr.lock();
            if guard.as_ref().is_some_and(|q| q.started == started) {
                *guard = None;
            }
        });
        let payload = PairingQrPayload {
            device_id: self.self_device_id(),
            addr,
            pin,
            allow_self,
            device_name: self.device_name(),
        };
        payload.to_uri()
    }

    /// Cancel any active QR pairing session immediately.
    pub fn cancel_pairing_qr(&self) {
        *self.active_qr_pairing.lock() = None;
    }

    /// Parse a scanned `blinkim://pair?...` URI, directly connect to the peer's `ip:port`,
    /// exchange heartbeats, and initiate one-tap SPAKE2 pairing.
    pub fn connect_and_pair_via_uri(
        &self,
        uri: &str,
        mark_as_self: bool,
    ) -> BlinkResult<DeviceId> {
        let payload = PairingQrPayload::parse_uri(uri)?;
        if payload.device_id == self.self_device_id() {
            return Err(BlinkError::InvalidArgument(
                "cannot pair with self device".into(),
            ));
        }
        let addr: SocketAddr = payload
            .addr
            .parse()
            .map_err(|_| BlinkError::InvalidArgument("invalid pairing address".into()))?;
        self.net.register_peer_addr(payload.device_id, addr);

        let session = Spake2PairingSession::start_initiator(
            &payload.pin,
            self.self_device_id(),
            payload.device_id,
        );
        let spake_msg = session.outbound_message().to_vec();
        self.begin_pairing(
            payload.device_id,
            PairingPhase::Initiator {
                pin: payload.pin,
                session,
                allow_self: mark_as_self,
            },
        );

        let hb = self.build_heartbeat();
        let frame = ControlFrame::PairingStart {
            from_device: self.self_device_id(),
            spake_msg,
        };
        let net = self.net.clone();
        let pending = self.pending_pairings.clone();
        let device_id = payload.device_id;
        let started = pending.lock().get(&device_id).map(|p| p.started);
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            let ok = net.send_control(addr, &hb).await.is_ok();
            if ok {
                tokio::time::sleep(Duration::from_millis(80)).await;
                if net.send_control(addr, &frame).await.is_ok() {
                    return;
                }
            }
            let mut pending = pending.lock();
            if started.is_some() && pending.get(&device_id).map(|p| p.started) == started {
                pending.remove(&device_id);
                let _ = events.send(BlinkEvent::PairingFailed { device_id });
            }
        });
        Ok(payload.device_id)
    }

    fn verify_verified_sender(
        &self,
        from_device: DeviceId,
        to_device: DeviceId,
    ) -> Option<DeviceInfo> {
        let self_id = self.self_device_id();
        if to_device != self_id || from_device == self_id {
            return None;
        }
        let sender = self.store.get_device(from_device).ok().flatten()?;
        if !matches!(
            sender.trust_level,
            TrustLevel::Verified | TrustLevel::SelfCluster
        ) || sender.ed25519_pub == [0u8; 32]
        {
            return None;
        }
        Some(sender)
    }

    fn begin_self_upgrade(&self, device_id: DeviceId, nonce: [u8; 16], outgoing: bool) -> Instant {
        let started = Instant::now();
        self.pending_self_upgrades.lock().insert(
            device_id,
            PendingSelfUpgrade {
                started,
                nonce,
                outgoing,
            },
        );
        let pending = self.pending_self_upgrades.clone();
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(120)).await;
            let mut pending = pending.lock();
            if pending
                .get(&device_id)
                .is_some_and(|p| p.started == started)
            {
                pending.remove(&device_id);
                let _ = events.send(BlinkEvent::SelfUpgradeDeclined { device_id });
            }
        });
        started
    }

    /// Request upgrading an already-`Verified` peer to `SelfCluster` without a PIN.
    /// Authenticated by pinned Ed25519 signatures over a fresh 16-byte challenge nonce.
    pub fn request_self_upgrade(&self, device_id: DeviceId) -> BlinkResult<()> {
        let self_id = self.self_device_id();
        if device_id == self_id {
            return Err(BlinkError::InvalidArgument(
                "cannot upgrade local self device".into(),
            ));
        }
        let peer = self
            .store
            .get_device(device_id)?
            .ok_or_else(|| BlinkError::NotFound("device not found".into()))?;
        match peer.trust_level {
            TrustLevel::SelfCluster => {
                return Err(BlinkError::Pairing(
                    "device is already in SelfCluster".into(),
                ));
            }
            TrustLevel::Unverified => {
                return Err(BlinkError::Pairing(
                    "device must be paired and verified first".into(),
                ));
            }
            TrustLevel::Verified => {}
        }
        let has_incoming = matches!(
            self.pending_self_upgrades.lock().get(&device_id),
            Some(p) if !p.outgoing
        );
        if has_incoming {
            return self.respond_self_upgrade(device_id, true);
        }
        let addr = self
            .net
            .peer_addr(device_id)
            .ok_or_else(|| BlinkError::Pairing("peer is offline".into()))?;
        let nonce = generate_self_upgrade_nonce();
        let sig_bytes = self_upgrade_req_bytes(self_id, device_id, &nonce);
        let frame = ControlFrame::SelfUpgradeRequest {
            from_device: self_id,
            to_device: device_id,
            nonce,
            signature: self.identity.sign(&sig_bytes).to_vec(),
        };
        let started = self.begin_self_upgrade(device_id, nonce, true);
        let net = self.net.clone();
        let pending = self.pending_self_upgrades.clone();
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            if net.send_control(addr, &frame).await.is_err() {
                let mut pending = pending.lock();
                if pending
                    .get(&device_id)
                    .is_some_and(|p| p.started == started)
                {
                    pending.remove(&device_id);
                    let _ = events.send(BlinkEvent::SelfUpgradeDeclined { device_id });
                }
            }
        });
        Ok(())
    }

    /// Accept or decline a pending incoming `SelfCluster` upgrade request.
    /// On accept, elevates locally only after the signed response is sent.
    pub fn respond_self_upgrade(&self, device_id: DeviceId, accept: bool) -> BlinkResult<()> {
        let addr = if accept {
            let peer = self
                .store
                .get_device(device_id)?
                .ok_or_else(|| BlinkError::NotFound("device not found".into()))?;
            if !matches!(
                peer.trust_level,
                TrustLevel::Verified | TrustLevel::SelfCluster
            ) {
                return Err(BlinkError::Pairing(
                    "device must be paired and verified first".into(),
                ));
            }
            Some(
                self.net
                    .peer_addr(device_id)
                    .ok_or_else(|| BlinkError::Pairing("peer is offline".into()))?,
            )
        } else {
            self.net.peer_addr(device_id)
        };
        let pending = {
            let mut map = self.pending_self_upgrades.lock();
            if !matches!(map.get(&device_id), Some(p) if !p.outgoing) {
                return Err(BlinkError::Pairing(
                    "no pending self-upgrade request".into(),
                ));
            }
            map.remove(&device_id).expect("checked above")
        };
        let self_id = self.self_device_id();
        let sig_bytes = self_upgrade_resp_bytes(self_id, device_id, &pending.nonce, accept);
        let frame = ControlFrame::SelfUpgradeResponse {
            from_device: self_id,
            to_device: device_id,
            nonce: pending.nonce,
            accepted: accept,
            signature: self.identity.sign(&sig_bytes).to_vec(),
        };
        if let Some(addr) = addr {
            let net = self.net.clone();
            let weak = self.self_weak.get().cloned();
            let events = self.events_tx.clone();
            self.runtime.spawn(async move {
                let sent = net.send_control(addr, &frame).await.is_ok();
                if accept {
                    let upgraded = sent
                        && weak
                            .and_then(|w| w.upgrade())
                            .is_some_and(|c| c.elevate_device_trust(device_id, true).is_ok());
                    if !upgraded {
                        let _ = events.send(BlinkEvent::SelfUpgradeDeclined { device_id });
                    }
                }
            });
        }
        Ok(())
    }

    /// Cancel a pending local upgrade request; if outgoing, notifies the peer best-effort.
    pub fn cancel_self_upgrade(&self, device_id: DeviceId) {
        let Some(entry) = self.pending_self_upgrades.lock().remove(&device_id) else {
            return;
        };
        if entry.outgoing {
            if let Some(addr) = self.net.peer_addr(device_id) {
                let self_id = self.self_device_id();
                let sig_bytes = self_upgrade_resp_bytes(self_id, device_id, &entry.nonce, false);
                let frame = ControlFrame::SelfUpgradeResponse {
                    from_device: self_id,
                    to_device: device_id,
                    nonce: entry.nonce,
                    accepted: false,
                    signature: self.identity.sign(&sig_bytes).to_vec(),
                };
                let net = self.net.clone();
                self.runtime.spawn(async move {
                    let _ = net.send_control(addr, &frame).await;
                });
            }
        }
    }

    fn elevate_device_trust(&self, device_id: DeviceId, mark_as_self: bool) -> BlinkResult<()> {
        let level = if mark_as_self {
            TrustLevel::SelfCluster
        } else {
            TrustLevel::Verified
        };
        self.store.set_device_trust(device_id, level)?;
        if let Some(dev) = self.discovered.write().get_mut(&device_id) {
            dev.trust_level = level;
        }
        if mark_as_self {
            let _ = self.store.add_conversation_member(
                self.self_conversation_id(),
                device_id,
                MemberRole::Member,
                1,
            );
            let joined_entry = self.record_local_self_cluster_join(device_id);
            self.request_totp_sync(device_id, None, true);
            self.send_self_cluster_roster_to_peer(device_id, None, true, true);
            if let Some(entry) = joined_entry {
                self.broadcast_self_cluster_entries(vec![entry], Some(device_id), None);
            }
        } else {
            self.store
                .remove_conversation_member(self.self_conversation_id(), device_id)?;
            self.open_direct_chat(device_id)?;
        }
        let _ = self.events_tx.send(BlinkEvent::DeviceVerified {
            device_id,
            trust_level: level,
        });
        Ok(())
    }

    pub fn open_direct_chat(&self, peer_device_id: DeviceId) -> BlinkResult<ConversationSummary> {
        let conv_id = ConversationId::direct_chat(self.identity.device_id(), peer_device_id);
        let title = self
            .store
            .get_device(peer_device_id)?
            .map(|d| d.nickname)
            .unwrap_or_else(|| peer_device_id.short_fingerprint());
        let summary = ConversationSummary {
            conv_id,
            conv_type: ConversationType::Chat,
            title,
            current_epoch: 0,
            pinned: false,
            muted: false,
            unread_count: 0,
            last_msg_hlc: HlcTimestamp::default(),
            last_preview: None,
            updated_at: current_wall_ms(),
        };
        self.store.upsert_conversation(&summary)?;
        self.store.add_conversation_member(
            conv_id,
            self.identity.device_id(),
            MemberRole::Owner,
            0,
        )?;
        self.store
            .add_conversation_member(conv_id, peer_device_id, MemberRole::Member, 0)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(summary.clone()));
        Ok(summary)
    }

    /// Create an encrypted Group conversation, rotate Epoch 1 key, and distribute it
    /// to every online member over their 1v1 E2EE channel.
    pub fn create_group(
        &self,
        title: String,
        member_ids: Vec<DeviceId>,
    ) -> BlinkResult<ConversationSummary> {
        let conv_id = ConversationId::new_group();
        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let mut all_members = vec![self.identity.device_id()];
        for m in &member_ids {
            if !all_members.contains(m) {
                all_members.push(*m);
            }
        }
        let summary = ConversationSummary {
            conv_id,
            conv_type: ConversationType::Group,
            title: title.clone(),
            current_epoch: epoch_key.epoch,
            pinned: false,
            muted: false,
            unread_count: 0,
            last_msg_hlc: HlcTimestamp::default(),
            last_preview: None,
            updated_at: current_wall_ms(),
        };
        self.store.upsert_conversation(&summary)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        self.store.add_conversation_member(
            conv_id,
            self.identity.device_id(),
            MemberRole::Owner,
            epoch_key.epoch,
        )?;
        for m in &member_ids {
            self.store
                .add_conversation_member(conv_id, *m, MemberRole::Member, epoch_key.epoch)?;
        }

        // Distribute signed & wrapped Epoch key to each member over 1v1 E2EE (and queue offline peers)
        self.distribute_group_key(conv_id, &title, &epoch_key, &all_members);

        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(summary.clone()));
        Ok(summary)
    }

    /// Invite additional devices into an existing Group conversation, rotating the Epoch key
    /// and distributing the new key + full member list over each member's 1v1 E2EE channel.
    pub fn invite_to_group(
        &self,
        conv_id: ConversationId,
        new_members: Vec<DeviceId>,
    ) -> BlinkResult<Vec<DeviceId>> {
        let existing_conv = self
            .store
            .get_conversation(conv_id)?
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing_conv.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations support inviting members".into(),
            ));
        }

        let mut all_members = self.store.list_conversation_members(conv_id)?;
        let self_id = self.identity.device_id();
        if !all_members.contains(&self_id) {
            all_members.push(self_id);
        }
        for m in new_members {
            if !all_members.contains(&m) {
                all_members.push(m);
            }
        }

        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let updated_summary = ConversationSummary {
            current_epoch: epoch_key.epoch,
            updated_at: current_wall_ms(),
            ..existing_conv
        };
        self.store.upsert_conversation(&updated_summary)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        for m in &all_members {
            let role = if *m == self_id {
                MemberRole::Owner
            } else {
                MemberRole::Member
            };
            self.store
                .add_conversation_member(conv_id, *m, role, epoch_key.epoch)?;
        }

        // Distribute new rotated Epoch key to all peer members (and queue offline peers)
        self.distribute_group_key(conv_id, &updated_summary.title, &epoch_key, &all_members);

        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(updated_summary));
        Ok(all_members)
    }

    fn build_group_key_dist(
        &self,
        peer_x25519_pub: &[u8; 32],
        conv_id: ConversationId,
        title: &str,
        epoch_key: &blink_crypto::GroupEpochKey,
        all_members: &[DeviceId],
    ) -> Option<ControlFrame> {
        let self_id = self.identity.device_id();
        let (nonce, wrapped_key) =
            GroupKeyManager::wrap_for_member(&self.identity, peer_x25519_pub, epoch_key).ok()?;
        let sig_payload = group_key_signing_bytes(
            &self_id,
            &conv_id,
            epoch_key.epoch,
            &nonce,
            &wrapped_key,
        );
        let signature = self.identity.sign(&sig_payload).to_vec();
        Some(ControlFrame::GroupKeyDist {
            sender_id: self_id,
            conv_id,
            title: title.to_string(),
            epoch: epoch_key.epoch,
            members: all_members.to_vec(),
            nonce,
            wrapped_key,
            signature,
        })
    }

    fn distribute_group_key(
        &self,
        conv_id: ConversationId,
        title: &str,
        epoch_key: &blink_crypto::GroupEpochKey,
        all_members: &[DeviceId],
    ) {
        let self_id = self.identity.device_id();
        let recipients: Vec<DeviceId> = all_members
            .iter()
            .copied()
            .filter(|m| *m != self_id)
            .collect();
        let _ = self
            .store
            .queue_group_key_sync(conv_id, epoch_key.epoch, &recipients);
        for m in recipients {
            let Some(peer) = self.store.get_device(m).ok().flatten() else {
                continue;
            };
            if peer.ed25519_pub == [0u8; 32] {
                continue;
            }
            let Some(addr) = self.net.peer_addr(m) else {
                continue;
            };
            let Some(dist) =
                self.build_group_key_dist(&peer.x25519_pub, conv_id, title, epoch_key, all_members)
            else {
                continue;
            };
            let net = self.net.clone();
            let store = self.store.clone();
            let epoch = epoch_key.epoch;
            self.runtime.spawn(async move {
                if net.send_control(addr, &dist).await.is_ok() {
                    let _ = store.ack_group_key_sync(m, conv_id, epoch);
                }
            });
        }
    }

    fn should_trigger_key_sync(&self, conv_id: ConversationId, peer_id: DeviceId) -> bool {
        let now = Instant::now();
        let mut map = self.key_sync_cooldown.lock();
        if map
            .get(&(conv_id, peer_id))
            .is_some_and(|last| now.duration_since(*last) < KEY_SYNC_COOLDOWN)
        {
            return false;
        }
        map.insert((conv_id, peer_id), now);
        if map.len() > 128 {
            map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(60));
        }
        true
    }

    fn maybe_request_group_key_sync(
        &self,
        conv_id: ConversationId,
        sender_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
    ) {
        let self_id = self.self_device_id();
        if conv_id == self.self_conversation_id() || sender_id == self_id {
            return;
        }
        let Ok(Some(conv)) = self.store.get_conversation(conv_id) else {
            return;
        };
        if conv.conv_type != ConversationType::Group {
            return;
        }
        let members = self
            .store
            .list_conversation_members(conv_id)
            .unwrap_or_default();
        if !members.contains(&self_id) || !members.contains(&sender_id) {
            return;
        }
        let Some(addr) = self.net.peer_addr(sender_id).or(fallback_addr) else {
            return;
        };
        if !self.should_trigger_key_sync(conv_id, sender_id) {
            return;
        }
        let have_epoch = self
            .group_keys
            .current_epoch(conv_id)
            .map(|(e, _)| e)
            .unwrap_or(0);
        let sig_payload = group_key_sync_req_signing_bytes(&conv_id, &self_id, have_epoch);
        let signature = self.identity.sign(&sig_payload).to_vec();
        let req = ControlFrame::GroupKeySyncRequest {
            conv_id,
            sender_id: self_id,
            have_epoch,
            signature,
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &req).await;
        });
    }

    fn maybe_push_latest_group_key(
        &self,
        conv_id: ConversationId,
        peer_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
    ) {
        let self_id = self.self_device_id();
        if conv_id == self.self_conversation_id() || peer_id == self_id {
            return;
        }
        let Ok(Some(conv)) = self.store.get_conversation(conv_id) else {
            return;
        };
        if conv.conv_type != ConversationType::Group {
            return;
        }
        let members = self
            .store
            .list_conversation_members(conv_id)
            .unwrap_or_default();
        if !members.contains(&self_id) || !members.contains(&peer_id) {
            return;
        }
        let Some((epoch, key)) = self.group_keys.current_epoch(conv_id) else {
            return;
        };
        let Some(peer) = self.store.get_device(peer_id).ok().flatten() else {
            return;
        };
        if peer.ed25519_pub == [0u8; 32] {
            return;
        }
        let Some(addr) = self.net.peer_addr(peer_id).or(fallback_addr) else {
            return;
        };
        if !self.should_trigger_key_sync(conv_id, peer_id) {
            return;
        }
        let epoch_key = blink_crypto::GroupEpochKey {
            conv_id,
            epoch,
            key,
        };
        let Some(dist) =
            self.build_group_key_dist(&peer.x25519_pub, conv_id, &conv.title, &epoch_key, &members)
        else {
            return;
        };
        let net = self.net.clone();
        let store = self.store.clone();
        self.runtime.spawn(async move {
            if net.send_control(addr, &dist).await.is_ok() {
                let _ = store.ack_group_key_sync(peer_id, conv_id, epoch);
            }
        });
    }

    /// Rotate the Epoch key for a Group conversation and distribute it to online members.
    pub fn rotate_group_key(&self, conv_id: ConversationId) -> BlinkResult<u64> {
        let existing = self
            .store
            .list_conversations()?
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations support key rotation".into(),
            ));
        }
        let members = self.store.list_conversation_members(conv_id)?;
        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let updated = ConversationSummary {
            current_epoch: epoch_key.epoch,
            updated_at: current_wall_ms(),
            ..existing
        };
        self.store.upsert_conversation(&updated)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        self.distribute_group_key(conv_id, &updated.title, &epoch_key, &members);
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(updated));
        Ok(epoch_key.epoch)
    }

    /// Remove a member from a Group conversation, rotate the Epoch key, and notify remaining members and the removed peer.
    pub fn remove_group_member(
        &self,
        conv_id: ConversationId,
        target_id: DeviceId,
    ) -> BlinkResult<Vec<DeviceId>> {
        let self_id = self.identity.device_id();
        if target_id == self_id {
            return Err(BlinkError::InvalidArgument(
                "use leave_group to remove yourself from a group".into(),
            ));
        }
        let existing = self
            .store
            .list_conversations()?
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations support removing members".into(),
            ));
        }
        let mut members = self.store.list_conversation_members(conv_id)?;
        if !members.contains(&target_id) {
            return Err(BlinkError::NotFound("member not found in group".into()));
        }
        self.store.remove_conversation_member(conv_id, target_id)?;
        members.retain(|m| *m != target_id);
        if !members.contains(&self_id) {
            members.push(self_id);
        }

        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let updated = ConversationSummary {
            current_epoch: epoch_key.epoch,
            updated_at: current_wall_ms(),
            ..existing
        };
        self.store.upsert_conversation(&updated)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        self.distribute_group_key(conv_id, &updated.title, &epoch_key, &members);

        if let Some(addr) = self.net.peer_addr(target_id) {
            let sig_payload = group_member_removed_signing_bytes(&conv_id, &self_id, &target_id);
            let signature = self.identity.sign(&sig_payload).to_vec();
            let frame = ControlFrame::GroupMemberRemoved {
                conv_id,
                sender_id: self_id,
                target_id,
                signature,
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }

        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(updated));
        Ok(members)
    }

    /// Leave a Group conversation, notify online peers, and delete the local group state.
    pub fn leave_group(&self, conv_id: ConversationId) -> BlinkResult<()> {
        let existing = self
            .store
            .list_conversations()?
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations can be left".into(),
            ));
        }
        let self_id = self.identity.device_id();
        let sig_payload = group_member_left_signing_bytes(&conv_id, &self_id);
        let signature = self.identity.sign(&sig_payload).to_vec();
        let frame = ControlFrame::GroupMemberLeft {
            conv_id,
            sender_id: self_id,
            signature,
        };
        self.send_control_to_conversation(conv_id, frame);
        self.group_keys.remove_conversation(conv_id);
        let _ = self.store.delete_group_key(conv_id);
        self.store.delete_conversation(conv_id)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationDeleted(conv_id));
        Ok(())
    }

    /// Initiate Gossip State Vector Sync (`SyncHello`) with a peer to catch up missed messages.
    pub fn request_sync(&self, peer_id: DeviceId, conv_id: ConversationId) -> BlinkResult<()> {
        let Some(addr) = self.net.peer_addr(peer_id) else {
            return Err(BlinkError::Network("peer address unknown".into()));
        };
        let latest_hlc = self
            .store
            .list_messages(conv_id, None, 1)?
            .last()
            .map(|m| m.hlc_ts)
            .unwrap_or_default();
        let hello = ControlFrame::SyncHello {
            from_device: self.identity.device_id(),
            conv_id,
            latest_hlc,
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &hello).await;
        });
        Ok(())
    }

    /// Resolve the sender and file key from the stored message, including after restart.
    pub fn request_message_download(
        &self,
        id: MessageId,
        dest_dir: PathBuf,
    ) -> BlinkResult<PathBuf> {
        let msg = self
            .store
            .get_message(id)?
            .ok_or_else(|| BlinkError::NotFound("attachment message".into()))?;
        self.download_attachment(&msg, dest_dir)
    }

    fn download_attachment(&self, msg: &MessageView, dest_dir: PathBuf) -> BlinkResult<PathBuf> {
        match &msg.body {
            MessageBody::File {
                file_name,
                size_bytes,
                blake3_hash,
                file_key,
                ..
            }
            | MessageBody::Image {
                file_name,
                size_bytes,
                blake3_hash,
                file_key,
                ..
            } => {
                let chunks = match &msg.body {
                    MessageBody::File { total_chunks, .. } => *total_chunks,
                    _ => size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1) as u32,
                };
                self.request_file_download(
                    msg.sender_id,
                    *blake3_hash,
                    file_name.clone(),
                    *size_bytes,
                    chunks,
                    *file_key,
                    dest_dir,
                )
            }
            _ => Err(BlinkError::InvalidArgument("not a file attachment".into())),
        }
    }

    fn persist_device_if_needed(&self, previous: Option<&DeviceInfo>, dev: &DeviceInfo) {
        let changed = device_ui_changed(previous, dev);
        let now_ms = dev.last_seen_at;
        let should_persist = if changed {
            self.device_persisted_at
                .lock()
                .insert(dev.device_id, now_ms);
            true
        } else {
            let mut map = self.device_persisted_at.lock();
            let stale = map.get(&dev.device_id).is_none_or(|&prev| {
                now_ms.saturating_sub(prev) >= DEVICE_LAST_SEEN_PERSIST_INTERVAL_MS
            });
            if stale {
                map.insert(dev.device_id, now_ms);
            }
            stale
        };
        if should_persist {
            let _ = self.store.upsert_device(dev);
        }
    }

    pub fn list_conversations(&self) -> BlinkResult<Vec<ConversationSummary>> {
        self.store.list_conversations()
    }

    pub fn list_messages(
        &self,
        conv_id: ConversationId,
        before_hlc: Option<HlcTimestamp>,
        limit: u32,
    ) -> BlinkResult<Vec<MessageView>> {
        self.store.list_messages(conv_id, before_hlc, limit)
    }

    pub fn search_messages(&self, query: &str, limit: u32) -> BlinkResult<Vec<SearchHit>> {
        self.store.search_messages(query, limit)
    }

    pub fn send_text(
        &self,
        conv_id: ConversationId,
        text: String,
        reply_to: Option<MessageId>,
        mentions: Vec<DeviceId>,
    ) -> BlinkResult<MessageView> {
        let body = MessageBody::Text { text, mentions };
        self.send_body(conv_id, body, reply_to)
    }

    pub fn send_file(&self, conv_id: ConversationId, file_path: &str) -> BlinkResult<MessageView> {
        let path = PathBuf::from(file_path);
        let file = File::open(&path)
            .map_err(|e| BlinkError::InvalidArgument(format!("cannot open file: {e}")))?;
        let (hash, size_bytes, total_chunks) = hash_stream(file, DEFAULT_CHUNK_SIZE)?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file.bin")
            .to_string();
        let file_key = FileChunkCipher::generate_file_key();

        let (managed_path, is_managed) = self.cache_local_blob(&path, &hash);
        self.store.upsert_blob_with_managed(
            &BlobRecord {
                blake3_hash: hash,
                file_name: file_name.clone(),
                size_bytes,
                mime_type: "application/octet-stream".into(),
                local_path: Some(managed_path.to_string_lossy().to_string()),
                received_chunks: total_chunks,
                total_chunks,
            },
            is_managed,
        )?;

        let body = MessageBody::File {
            file_name,
            size_bytes,
            mime_type: "application/octet-stream".into(),
            blake3_hash: hash,
            total_chunks,
            file_key,
        };
        self.send_body(conv_id, body, None)
    }

    pub fn push_clipboard(&self, conv_id: ConversationId) -> BlinkResult<MessageView> {
        let (content_type, preview_text, raw_bytes, mime_type) = match self.adapters.read_clipboard_text() {
            Ok(text) if !text.trim().is_empty() => (
                ClipboardContentType::Text,
                Self::clipboard_text_preview(&text),
                text.into_bytes(),
                "text/plain",
            ),
            _ => match self.adapters.read_clipboard_image_png() {
                Ok(png) if !png.is_empty() => (
                    ClipboardContentType::Image,
                    format!("[Image {} KB]", (png.len() + 1023) / 1024),
                    png,
                    "image/png",
                ),
                _ => return Err(BlinkError::Clipboard("clipboard is empty".into())),
            },
        };

        let raw_hash = *blake3::hash(&raw_bytes).as_bytes();
        let raw_len = raw_bytes.len() as u64;
        let total_chunks = ((raw_bytes.len().max(1) + DEFAULT_CHUNK_SIZE - 1) / DEFAULT_CHUNK_SIZE) as u32;
        if content_type == ClipboardContentType::Image
            || raw_len > blink_core::CLIPBOARD_PREVIEW_MAX_BYTES as u64
        {
            let cached_path = self.cache_clipboard_bytes(&raw_hash, &raw_bytes)?;
            let ext = if content_type == ClipboardContentType::Image { "png" } else { "txt" };
            let file_name = format!("clipboard-{}.{ext}", hex::encode(&raw_hash[..4]));
            self.store.upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: raw_hash,
                    file_name,
                    size_bytes: raw_len,
                    mime_type: mime_type.into(),
                    local_path: Some(cached_path.to_string_lossy().to_string()),
                    received_chunks: total_chunks,
                    total_chunks,
                },
                true,
            )?;
        }

        let prepared = prepare_clipboard_payload(
            self.identity.device_id(),
            content_type,
            preview_text,
            raw_bytes,
        );
        match prepared {
            PreparedClipboard::Inline { record, .. } => {
                self.store.insert_clipboard_item(&record)?;
                let _ = self
                    .events_tx
                    .send(BlinkEvent::ClipboardSynced(record.clone()));
                let body = MessageBody::Clipboard {
                    content_type: record.content_type,
                    preview_text: record.preview_text,
                    blake3_hash: record.blake3_hash,
                    blob_hash: record.blob_hash,
                };
                self.send_body(conv_id, body, None)
            }
            PreparedClipboard::DowngradedToFileCard {
                blake3_hash,
                size_bytes,
                suggested_name,
            } => {
                let body = MessageBody::File {
                    file_name: suggested_name,
                    size_bytes,
                    mime_type: mime_type.into(),
                    blake3_hash,
                    total_chunks,
                    file_key: FileChunkCipher::generate_file_key(),
                };
                self.send_body(conv_id, body, None)
            }
        }
    }

        /// Returns the full UTF-8 text from a cached managed clipboard blob if present locally.
    pub fn read_clipboard_full_text(&self, blake3_hash: &[u8; 32]) -> BlinkResult<Option<String>> {
        let Some(blob) = self.store.find_blob(blake3_hash)? else {
            return Ok(None);
        };
        let Some(path) = blob.local_path else {
            return Ok(None);
        };
        if blob.total_chunks > 0 && blob.received_chunks < blob.total_chunks {
            return Ok(None);
        }
        let bytes = std::fs::read(path).map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(String::from_utf8(bytes).ok())
    }

    /// Max inline UTF-8 byte length preserved in `MessageBody::Clipboard::preview_text`.
    /// Keeps normal/long clipboard text snapshots completely intact across devices
    /// while bounding SQLite rows and wire frames for huge dumps.
    const CLIPBOARD_PREVIEW_MAX_BYTES: usize = blink_core::CLIPBOARD_PREVIEW_MAX_BYTES;

fn clipboard_text_preview(text: &str) -> String {
    if text.len() <= Self::CLIPBOARD_PREVIEW_MAX_BYTES {
        return text.to_string();
    }
    let mut end = Self::CLIPBOARD_PREVIEW_MAX_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// Resolve only the intended recipient devices for a given conversation
    /// (never broadcast 1v1 or group payloads to unrelated LAN peers).
    fn target_peers_for_conversation(&self, conv_id: ConversationId) -> Vec<DeviceInfo> {
        let self_id = self.identity.device_id();
        let mut member_ids: HashSet<DeviceId> = self
            .store
            .list_conversation_members(conv_id)
            .unwrap_or_default()
            .into_iter()
            .collect();

        if conv_id == self.self_conversation_id() {
            for dev in self.discovered.read().values() {
                if dev.trust_level == TrustLevel::SelfCluster {
                    member_ids.insert(dev.device_id);
                }
            }
        }

        member_ids.remove(&self_id);
        let discovered_map = self.discovered.read();
        let mut targets = Vec::with_capacity(member_ids.len());
        for mid in member_ids {
            if let Some(dev) = discovered_map.get(&mid).cloned() {
                if dev.ed25519_pub != [0u8; 32] {
                    targets.push(dev);
                    continue;
                }
            }
            if let Ok(Some(dev)) = self.store.get_device(mid) {
                if dev.ed25519_pub != [0u8; 32] {
                    targets.push(dev);
                }
            }
        }
        if conv_id == self.self_conversation_id() {
            targets.retain(|dev| dev.trust_level == TrustLevel::SelfCluster);
        }
        targets
    }

    fn encrypt_envelope_for_peer(
        &self,
        msg: &MessageView,
        peer_x25519_pub: &[u8; 32],
    ) -> BlinkResult<EncryptedMessageEnvelope> {
        let plaintext = serde_json::to_vec(msg)
            .map_err(|e| BlinkError::Internal(format!("serialize msg failed: {e}")))?;
        let key = if msg.epoch > 0 {
            self.group_keys
                .key_for_epoch(msg.conv_id, msg.epoch)
                .ok_or_else(|| BlinkError::Crypto("missing group epoch key".into()))?
        } else {
            self.identity.shared_secret(peer_x25519_pub)
        };
        let (nonce, ciphertext) = aead_encrypt(&key, msg.conv_id.as_bytes(), &plaintext)?;
        let sig = self.identity.sign(&ciphertext).to_vec();
        Ok(EncryptedMessageEnvelope {
            msg_id: msg.msg_id,
            conv_id: msg.conv_id,
            sender_id: self.identity.device_id(),
            hlc_ts: msg.hlc_ts,
            epoch: msg.epoch,
            nonce,
            ciphertext,
            signature: sig,
        })
    }

    fn send_body(
        &self,
        conv_id: ConversationId,
        body: MessageBody,
        reply_to_id: Option<MessageId>,
    ) -> BlinkResult<MessageView> {
        let hlc_ts = self.clock.now();
        let epoch = self
            .group_keys
            .current_epoch(conv_id)
            .map(|(e, _)| e)
            .unwrap_or(0);
        let msg = MessageView {
            msg_id: MessageId::new(),
            conv_id,
            sender_id: self.identity.device_id(),
            hlc_ts,
            epoch,
            msg_type: body.msg_type(),
            reply_to_id,
            body,
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };

        self.store.insert_outgoing(&msg)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::MessageReceived(msg.clone()));

        let peers = self.target_peers_for_conversation(conv_id);
        let mut shared_group_envelope: Option<EncryptedMessageEnvelope> = None;
        for peer in peers {
            let Some(addr) = self.net.peer_addr(peer.device_id) else {
                continue;
            };
            let envelope = if msg.epoch > 0 {
                if let Some(env) = &shared_group_envelope {
                    env.clone()
                } else {
                    let Ok(env) = self.encrypt_envelope_for_peer(&msg, &[0u8; 32]) else {
                        break;
                    };
                    shared_group_envelope = Some(env.clone());
                    env
                }
            } else {
                let Ok(env) = self.encrypt_envelope_for_peer(&msg, &peer.x25519_pub) else {
                    continue;
                };
                env
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_message(addr, &envelope).await;
            });
        }

        Ok(msg)
    }

    pub fn mark_read(&self, conv_id: ConversationId, up_to_hlc: HlcTimestamp) -> BlinkResult<()> {
        self.store
            .mark_conversation_read(conv_id, self.identity.device_id(), up_to_hlc)
    }

    pub fn add_reaction(&self, msg_id: MessageId, emoji: String) -> BlinkResult<()> {
        if let Some(conv_id) = self
            .store
            .add_reaction(msg_id, self.identity.device_id(), &emoji)?
        {
            let _ = self.events_tx.send(BlinkEvent::ReactionUpdated {
                conv_id,
                msg_id,
                emoji: emoji.clone(),
                sender_id: self.identity.device_id(),
            });
            let sig_payload =
                reaction_signing_bytes(&conv_id, &msg_id, &emoji, &self.identity.device_id());
            let signature = self.identity.sign(&sig_payload).to_vec();
            let frame = ControlFrame::ReactionAdd {
                conv_id,
                msg_id,
                emoji,
                sender_id: self.identity.device_id(),
                signature,
            };
            self.send_control_to_conversation(conv_id, frame);
        }
        Ok(())
    }

    pub fn recall_message(&self, msg_id: MessageId) -> BlinkResult<()> {
        if let Some(orig_sender) = self.store.get_message_sender(msg_id)? {
            if orig_sender != self.identity.device_id() {
                return Err(BlinkError::PermissionDenied(
                    "only the original sender can recall a message".into(),
                ));
            }
        }
        if let Some(conv_id) = self.store.recall_message(msg_id)? {
            let _ = self
                .events_tx
                .send(BlinkEvent::MessageRecalled { conv_id, msg_id });
            let sig_payload = recall_signing_bytes(&conv_id, &msg_id, &self.identity.device_id());
            let signature = self.identity.sign(&sig_payload).to_vec();
            let frame = ControlFrame::MessageRecall {
                conv_id,
                msg_id,
                sender_id: self.identity.device_id(),
                signature,
            };
            self.send_control_to_conversation(conv_id, frame);
        }
        Ok(())
    }

    /// Forward an existing message (text, downloaded file/image, or clipboard item) to another conversation.
    pub fn forward_message(
        &self,
        msg_id: MessageId,
        target_conv_id: ConversationId,
    ) -> BlinkResult<MessageView> {
        let msg = self
            .store
            .get_message(msg_id)?
            .ok_or_else(|| BlinkError::NotFound("message not found".into()))?;
        match msg.body {
            MessageBody::Text { text, .. } => self.send_text(target_conv_id, text, None, vec![]),
            MessageBody::Image { blake3_hash, .. } | MessageBody::File { blake3_hash, .. } => {
                let path = self
                    .store
                    .find_blob(&blake3_hash)?
                    .and_then(|b| b.local_path)
                    .filter(|p| std::path::Path::new(p).is_file())
                    .ok_or_else(|| {
                        BlinkError::NotFound(
                            "file must be downloaded locally before forwarding".into(),
                        )
                    })?;
                self.send_file(target_conv_id, &path)
            }
            MessageBody::Clipboard {
                content_type,
                preview_text,
                blake3_hash,
                blob_hash,
            } => {
                if content_type == ClipboardContentType::Image {
                    let hash = blob_hash.unwrap_or(blake3_hash);
                    if let Some(path) = self
                        .store
                        .find_blob(&hash)?
                        .and_then(|b| b.local_path)
                        .filter(|p| std::path::Path::new(p).is_file())
                    {
                        return self.send_file(target_conv_id, &path);
                    }
                }
                if preview_text.is_empty() {
                    return Err(BlinkError::InvalidArgument(
                        "cannot forward empty clipboard item".into(),
                    ));
                }
                self.send_text(target_conv_id, preview_text, None, vec![])
            }
            MessageBody::Recalled | MessageBody::System { .. } => Err(BlinkError::InvalidArgument(
                "recalled or system messages cannot be forwarded".into(),
            )),
        }
    }

    /// Broadcast a transient typing indicator to online members of a conversation.
    pub fn send_typing(&self, conv_id: ConversationId, is_typing: bool) -> BlinkResult<()> {
        if conv_id == self.self_conversation_id() {
            return Ok(());
        }
        let frame = ControlFrame::Typing {
            conv_id,
            sender_id: self.identity.device_id(),
            is_typing,
        };
        self.send_control_to_conversation(conv_id, frame);
        Ok(())
    }

    fn send_control_to_conversation(&self, conv_id: ConversationId, frame: ControlFrame) {
        for peer in self.target_peers_for_conversation(conv_id) {
            if let Some(addr) = self.net.peer_addr(peer.device_id) {
                let net = self.net.clone();
                let f = frame.clone();
                self.runtime.spawn(async move {
                    let _ = net.send_control(addr, &f).await;
                });
            }
        }
    }

    pub fn subscribe_events(&self, listener: Box<dyn BlinkEventListener>) {
        let mut rx = self.events_tx.subscribe();
        self.runtime.spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(ev) => listener.on_event(ev),
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    pub fn subscribe_channel(&self) -> broadcast::Receiver<BlinkEvent> {
        self.events_tx.subscribe()
    }

    /// Remap a peer's `SelfCluster` conversation ID (`self_cluster(peer_id)`) onto
    /// this device's own `SelfCluster` conversation (`self_cluster(self_id)`) so all
    /// paired devices in "我的设备" share a single unified thread.
    fn map_inbound_conv_id(
        &self,
        wire_conv_id: ConversationId,
        peer_id: DeviceId,
    ) -> ConversationId {
        if wire_conv_id == ConversationId::self_cluster(peer_id.as_bytes()) {
            self.self_conversation_id()
        } else {
            wire_conv_id
        }
    }

    fn retry_pending(self: &Arc<Self>, id: DeviceId, addr: SocketAddr) {
        struct RetryPeerGuard {
            set: Arc<Mutex<HashSet<DeviceId>>>,
            id: DeviceId,
        }
        impl Drop for RetryPeerGuard {
            fn drop(&mut self) {
                self.set.lock().remove(&self.id);
            }
        }

        if !self.retrying_peers.lock().insert(id) {
            return;
        }
        let guard = RetryPeerGuard {
            set: self.retrying_peers.clone(),
            id,
        };
        let weak = Arc::downgrade(self);
        self.spawn_worker(async move {
            let _guard = guard;
            let Some(c) = weak.upgrade() else { return };
            let Ok(Some(peer)) = c.store.get_device(id) else {
                return;
            };
            if c.net.connected_peer(addr) != Some(id) {
                return;
            }
            // Deliver any pending group epoch keys BEFORE replaying group messages so
            // lagging members can decrypt queued messages on the first pass.
            if let Ok(pending_keys) = c.store.pending_group_keys_for(id) {
                let self_id = c.self_device_id();
                for (conv_id, _) in pending_keys {
                    if c.net.connected_peer(addr) != Some(id) {
                        return;
                    }
                    let Ok(Some(conv)) = c.store.get_conversation(conv_id) else {
                        let _ = c.store.ack_group_key_sync(id, conv_id, u64::MAX);
                        continue;
                    };
                    if conv.conv_type != ConversationType::Group {
                        let _ = c.store.ack_group_key_sync(id, conv_id, u64::MAX);
                        continue;
                    }
                    let members = c.store.list_conversation_members(conv_id).unwrap_or_default();
                    if !members.contains(&self_id) || !members.contains(&id) {
                        let _ = c.store.ack_group_key_sync(id, conv_id, u64::MAX);
                        continue;
                    }
                    let Some((epoch, key)) = c.group_keys.current_epoch(conv_id) else {
                        continue;
                    };
                    let epoch_key = blink_crypto::GroupEpochKey {
                        conv_id,
                        epoch,
                        key,
                    };
                    let Some(dist) = c.build_group_key_dist(
                        &peer.x25519_pub,
                        conv_id,
                        &conv.title,
                        &epoch_key,
                        &members,
                    ) else {
                        continue;
                    };
                    if c.net.send_control(addr, &dist).await.is_err() {
                        return;
                    }
                    let _ = c.store.ack_group_key_sync(id, conv_id, epoch);
                }
            }

            let mut cursor = 0;
            loop {
                let Some(c) = weak.upgrade() else { break };
                let Ok(Some(peer)) = c.store.get_device(id) else {
                    break;
                };
                if c.net.connected_peer(addr) != Some(id) {
                    break;
                }
                let Ok(batch) = c.store.pending_for(id, cursor, 64) else {
                    break;
                };
                if batch.is_empty() {
                    break;
                }
                for (row, msg) in batch {
                    cursor = row;
                    if msg.sender_id != c.self_device_id()
                        || matches!(
                            msg.body,
                            MessageBody::Recalled | MessageBody::Clipboard { .. }
                        )
                    {
                        continue;
                    }
                    if msg.conv_id == c.self_conversation_id()
                        && peer.trust_level != TrustLevel::SelfCluster
                    {
                        continue;
                    }
                    let Ok(envelope) = c.encrypt_envelope_for_peer(&msg, &peer.x25519_pub) else {
                        continue;
                    };
                    if c.net.send_message(addr, &envelope).await.is_err() {
                        return;
                    }
                }
            }
        });
    }

    async fn send_delivery_ack(
        &self,
        addr: SocketAddr,
        conv_id: ConversationId,
        msg_id: MessageId,
        new_hlc: HlcTimestamp,
    ) {
        let recipient = self.self_device_id();
        let signature = self
            .identity
            .sign(&ack_payload(recipient, conv_id, msg_id, new_hlc))
            .to_vec();
        let ack = ControlFrame::SignedDeliveryAck {
            recipient,
            conv_id,
            msg_id,
            new_hlc,
            signature,
        };
        let _ = self.net.send_control(addr, &ack).await;
    }

    fn acknowledge_delivery(
        &self,
        peer: DeviceId,
        conv_id: ConversationId,
        msg_id: MessageId,
        new_hlc: HlcTimestamp,
    ) {
        if self
            .store
            .acknowledge(peer, conv_id, msg_id, self.self_device_id())
            .unwrap_or(false)
        {
            let _ = self.clock.receive(new_hlc);
            let _ = self.events_tx.send(BlinkEvent::MessageStateChanged {
                conv_id,
                msg_id,
                state: DeliveryState::Delivered,
            });
        }
    }

    async fn ingest_encrypted_envelope(
        &self,
        envelope: EncryptedMessageEnvelope,
        reply_ack_to: Option<SocketAddr>,
    ) {
        let Some(peer) = self.store.get_device(envelope.sender_id).ok().flatten() else {
            return;
        };
        if DeviceIdentity::verify(&peer.ed25519_pub, &envelope.ciphertext, &envelope.signature)
            .is_err()
        {
            return;
        }
        let existing_direct = if envelope.epoch > 0 {
            self.store.get_conversation(envelope.conv_id).ok().flatten()
        } else {
            None
        };
        if let Some(ref ex) = existing_direct {
            if ex.conv_type == ConversationType::Group {
                let members = self
                    .store
                    .list_conversation_members(envelope.conv_id)
                    .unwrap_or_default();
                if !members.contains(&self.self_device_id())
                    || !members.contains(&envelope.sender_id)
                {
                    return;
                }
            }
        }
        let key = if envelope.epoch > 0 {
            match self.group_keys.key_for_epoch(envelope.conv_id, envelope.epoch) {
                Some(k) => k,
                None => {
                    self.maybe_request_group_key_sync(
                        envelope.conv_id,
                        envelope.sender_id,
                        reply_ack_to,
                    );
                    return;
                }
            }
        } else {
            self.identity.shared_secret(&peer.x25519_pub)
        };
        let Ok(plain) = aead_decrypt(
            &key,
            &envelope.nonce,
            envelope.conv_id.as_bytes(),
            &envelope.ciphertext,
        ) else {
            return;
        };
        let Ok(mut msg) = serde_json::from_slice::<MessageView>(&plain) else {
            return;
        };
        if msg.msg_id != envelope.msg_id
            || msg.conv_id != envelope.conv_id
            || msg.sender_id != envelope.sender_id
            || msg.epoch != envelope.epoch
        {
            return;
        }
        let is_peer_self_cluster =
            envelope.conv_id == ConversationId::self_cluster(envelope.sender_id.as_bytes());
        if envelope.conv_id == self.self_conversation_id()
            || (is_peer_self_cluster && peer.trust_level != TrustLevel::SelfCluster)
        {
            return;
        }
        if envelope.epoch > 0 {
            if let Some((cur_ep, _)) = self.group_keys.current_epoch(envelope.conv_id) {
                if envelope.epoch < cur_ep {
                    self.maybe_push_latest_group_key(
                        envelope.conv_id,
                        envelope.sender_id,
                        reply_ack_to,
                    );
                }
            }
        }
        let merged_hlc = self.clock.receive(msg.hlc_ts);
        // A lost ack must not repeat side effects, unread increments or FTS entries.
        if let Ok(Some(sender)) = self.store.get_message_sender(msg.msg_id) {
            if let Some(addr) = reply_ack_to.filter(|_| sender == msg.sender_id) {
                self.send_delivery_ack(addr, envelope.conv_id, msg.msg_id, merged_hlc)
                    .await;
            }
            return;
        }
        msg.state = DeliveryState::Delivered;

        msg.conv_id = self.map_inbound_conv_id(envelope.conv_id, envelope.sender_id);

        let existing = existing_direct
            .or_else(|| self.store.get_conversation(msg.conv_id).ok().flatten());

        let conv_type = if is_peer_self_cluster {
            ConversationType::SelfCluster
        } else if let Some(ref ex) = existing {
            ex.conv_type
        } else if msg.epoch > 0 {
            ConversationType::Group
        } else {
            ConversationType::Chat
        };
        let title = existing
            .as_ref()
            .map(|c| c.title.clone())
            .unwrap_or_else(|| {
                if is_peer_self_cluster {
                    "我的设备".to_string()
                } else {
                    peer.nickname.clone()
                }
            });
        let pinned = existing
            .as_ref()
            .map(|c| c.pinned)
            .unwrap_or(is_peer_self_cluster);
        let muted = existing.as_ref().map(|c| c.muted).unwrap_or(false);

        let _ = self.store.upsert_conversation(&ConversationSummary {
            conv_id: msg.conv_id,
            conv_type,
            title,
            current_epoch: msg.epoch,
            pinned,
            muted,
            unread_count: 0,
            last_msg_hlc: msg.hlc_ts,
            last_preview: Some(msg.body.plain_text()),
            updated_at: current_wall_ms(),
        });
        // Ensure both participants are registered as members for targeted replies/reactions
        let _ = self.store.add_conversation_member(
            msg.conv_id,
            self.identity.device_id(),
            MemberRole::Member,
            msg.epoch,
        );
        let _ = self.store.add_conversation_member(
            msg.conv_id,
            envelope.sender_id,
            MemberRole::Member,
            msg.epoch,
        );
        if self.store.insert_message(&msg, true).is_err() {
            return;
        }

        match &msg.body {
            MessageBody::Clipboard {
                content_type,
                preview_text,
                blake3_hash,
                blob_hash,
            } => match content_type {
                ClipboardContentType::Text => {
                    if is_peer_self_cluster && self.auto_clipboard_sync() {
                        self.clipboard_guard
                            .record_remote_write(*blake3_hash, msg.sender_id);
                        let _ = self.adapters.write_clipboard_text(preview_text);
                    }
                }
                ClipboardContentType::Image => {
                    let target_hash = blob_hash.unwrap_or(*blake3_hash);
                    let auto_write = is_peer_self_cluster && self.auto_clipboard_sync();
                    let _ = self.request_clipboard_image_download(
                        msg.sender_id,
                        target_hash,
                        auto_write,
                    );
                }
                ClipboardContentType::FileRef => {}
            }
            MessageBody::File { file_name, size_bytes, mime_type, blake3_hash, .. }
            | MessageBody::Image { file_name, size_bytes, mime_type, blake3_hash, .. } => {
                let total_chunks = match &msg.body {
                    MessageBody::File { total_chunks, .. } => *total_chunks,
                    _ => size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1) as u32,
                };
                let _ = self.store.upsert_blob(&BlobRecord {
                    blake3_hash: *blake3_hash,
                    file_name: file_name.clone(),
                    size_bytes: *size_bytes,
                    mime_type: mime_type.clone(),
                    local_path: None,
                    received_chunks: 0,
                    total_chunks,
                });
                if self.config.data_dir != ":memory:"
                    && *size_bytes <= self.config.auto_download_limit
                {
                    let _ = self.download_attachment(&msg, self.downloads_dir());
                }
            }
            _ => {}
        }

        let _ = self
            .events_tx
            .send(BlinkEvent::MessageReceived(msg.clone()));

        if let Some(peer_addr) = reply_ack_to {
            self.send_delivery_ack(peer_addr, envelope.conv_id, msg.msg_id, merged_hlc)
                .await;
        }
    }

    async fn handle_net_inbound(self: &Arc<Self>, inbound: NetInbound) {
        match inbound {
            NetInbound::PeerDiscovered(mut dev) => {
                // Preserve stored trust level & valid public keys if already known
                if let Ok(Some(existing)) = self.store.get_device(dev.device_id) {
                    if (existing.trust_level as u8) > (dev.trust_level as u8) {
                        dev.trust_level = existing.trust_level;
                    }
                    if dev.ed25519_pub == [0u8; 32] && existing.ed25519_pub != [0u8; 32] {
                        dev.ed25519_pub = existing.ed25519_pub;
                        dev.x25519_pub = existing.x25519_pub;
                    }
                }
                let needs_key_exchange = dev.ed25519_pub == [0u8; 32];
                let previous = self.discovered.write().insert(dev.device_id, dev.clone());
                self.persist_device_if_needed(previous.as_ref(), &dev);
                if device_ui_changed(previous.as_ref(), &dev) {
                    let _ = self
                        .events_tx
                        .send(BlinkEvent::DeviceDiscovered(dev.clone()));
                }

                // Discovery can be one-way after a restart. Even a known peer needs
                // our current listening port before it can send a reply.
                let new_route = previous
                    .as_ref()
                    .is_none_or(|old| !old.online || old.last_ip != dev.last_ip || old.port != dev.port);
                // The endpoint can survive an interruption at the same IP and
                // port even though its previous QUIC connection is gone.
                let reconnect = self
                    .net
                    .peer_addr(dev.device_id)
                    .is_some_and(|addr| self.net.connected_peer(addr) != Some(dev.device_id))
                    && self.store.has_pending_for(dev.device_id).unwrap_or(false);
                if needs_key_exchange || new_route || reconnect {
                    // A QUIC connection to the previous port can still look live.
                    let advertised = dev
                        .last_ip
                        .as_deref()
                        .and_then(|ip| ip.parse().ok())
                        .map(|ip| SocketAddr::new(ip, dev.port));
                    if let Some(addr) = advertised.or_else(|| self.net.peer_addr(dev.device_id)) {
                        let hb = self.build_heartbeat();
                        let net = self.net.clone();
                        self.runtime.spawn(async move {
                            let _ = net.send_control(addr, &hb).await;
                        });
                    }
                }
            }
            NetInbound::Control { peer_addr, frame } => match frame {
                ControlFrame::Heartbeat {
                    device_id,
                    nickname,
                    ed25519_pub,
                    x25519_pub,
                    os,
                    listen_port,
                    signature,
                } => {
                    // Verify DeviceId binding and Ed25519 signature
                    if DeviceId::from_ed25519_pub(&ed25519_pub) != device_id {
                        return;
                    }
                    let sig_payload =
                        heartbeat_signing_bytes(&device_id, &ed25519_pub, &x25519_pub, listen_port);
                    if DeviceIdentity::verify(&ed25519_pub, &sig_payload, &signature).is_err() {
                        return;
                    }

                    let addr = SocketAddr::new(peer_addr.ip(), listen_port);
                    self.net.register_peer_addr(device_id, addr);

                    let needs_reply = self.net.register_heartbeat(device_id, peer_addr);

                    let preserved_trust = self
                        .store
                        .get_device(device_id)
                        .ok()
                        .flatten()
                        .map(|d| d.trust_level)
                        .unwrap_or(TrustLevel::Unverified);

                    let dev = DeviceInfo {
                        device_id,
                        nickname,
                        ed25519_pub,
                        x25519_pub,
                        trust_level: preserved_trust,
                        is_self: false,
                        os,
                        last_ip: Some(peer_addr.ip().to_string()),
                        port: listen_port,
                        last_seen_at: current_wall_ms(),
                        online: true,
                    };
                    let previous = self.discovered.write().insert(device_id, dev.clone());
                    self.persist_device_if_needed(previous.as_ref(), &dev);
                    let was_offline = previous.as_ref().is_none_or(|p| !p.online);
                    if device_ui_changed(previous.as_ref(), &dev) {
                        let _ = self.events_tx.send(BlinkEvent::DeviceDiscovered(dev));
                    }

                    if self.net.connected_peer(peer_addr) == Some(device_id) {
                        self.retry_pending(device_id, peer_addr);
                    }
                    // Discovery can be one-way. Respond over the incoming QUIC connection.
                    if needs_reply {
                        let hb = self.build_heartbeat();
                        let _ = self.net.send_control(peer_addr, &hb).await;
                    }
                    if preserved_trust == TrustLevel::SelfCluster && (was_offline || needs_reply) {
                        self.request_totp_sync(device_id, Some(peer_addr), false);
                        self.send_self_cluster_roster_to_peer(device_id, Some(peer_addr), true, false);
                    }
                }
                ControlFrame::PairingInit { .. } | ControlFrame::PairingResponse { .. } => {}
                ControlFrame::PairingStart {
                    from_device,
                    spake_msg,
                } => {
                    if from_device == self.self_device_id() || spake_msg.len() != 33 {
                        return;
                    }
                    let active_qr = {
                        let guard = self.active_qr_pairing.lock();
                        guard.as_ref().and_then(|q| {
                            if q.started.elapsed() < Duration::from_secs(120) {
                                Some((q.pin.clone(), q.allow_self))
                            } else {
                                None
                            }
                        })
                    };
                    if self.store.get_device(from_device).ok().flatten().is_none() {
                        return;
                    }
                    if let Some((pin, allow_self)) = active_qr {
                        let session = Spake2PairingSession::start_responder(
                            &pin,
                            from_device,
                            self.self_device_id(),
                        );
                        let responder_msg = session.outbound_message().to_vec();
                        let Ok(key) = session.finish(&spake_msg) else {
                            let _ = self.events_tx.send(BlinkEvent::PairingFailed {
                                device_id: from_device,
                            });
                            return;
                        };
                        self.begin_pairing(
                            from_device,
                            PairingPhase::AwaitingProof {
                                key,
                                request_self: allow_self,
                            },
                        );
                        let hb = self.build_heartbeat();
                        let proof_frame = ControlFrame::PairingProof {
                            from_device: self.self_device_id(),
                            spake_msg: responder_msg,
                            proof: *pairing_proof(&key, false, allow_self).as_bytes(),
                            request_self: allow_self,
                        };
                        let net = self.net.clone();
                        let pending = self.pending_pairings.clone();
                        let started = pending.lock().get(&from_device).map(|p| p.started);
                        let events = self.events_tx.clone();
                        self.runtime.spawn(async move {
                            let _ = net.send_control(peer_addr, &hb).await;
                            tokio::time::sleep(Duration::from_millis(60)).await;
                            if net.send_control(peer_addr, &proof_frame).await.is_err() {
                                let mut pending = pending.lock();
                                if started.is_some()
                                    && pending.get(&from_device).map(|p| p.started) == started
                                {
                                    pending.remove(&from_device);
                                    let _ = events.send(BlinkEvent::PairingFailed {
                                        device_id: from_device,
                                    });
                                }
                            }
                        });
                        return;
                    }
                    self.begin_pairing(from_device, PairingPhase::Incoming(spake_msg));
                    let _ = self.events_tx.send(BlinkEvent::PairingRequested {
                        device_id: from_device,
                    });
                }
                ControlFrame::PairingProof {
                    from_device,
                    spake_msg,
                    proof,
                    request_self,
                } => {
                    let pending = {
                        let mut pending = self.pending_pairings.lock();
                        if !matches!(
                            pending.get(&from_device).map(|p| &p.phase),
                            Some(PairingPhase::Initiator { .. })
                        ) {
                            return;
                        }
                        pending.remove(&from_device)
                    };
                    let Some(PendingPairing {
                        phase:
                            PairingPhase::Initiator {
                                session,
                                allow_self,
                                ..
                            },
                        ..
                    }) = pending
                    else {
                        return;
                    };
                    let key = session.finish(&spake_msg).ok().filter(|key| {
                        pairing_proof(key, false, request_self) == blake3::Hash::from_bytes(proof)
                    });
                    let agreed_self = allow_self && request_self;
                    let reply = ControlFrame::PairingFinish {
                        from_device: self.self_device_id(),
                        proof: key.map(|k| *pairing_proof(&k, true, agreed_self).as_bytes()),
                        agreed_self,
                    };
                    let sent = self.net.send_control(peer_addr, &reply).await.is_ok();
                    if key.is_none()
                        || !sent
                        || self.elevate_device_trust(from_device, agreed_self).is_err()
                    {
                        let _ = self.events_tx.send(BlinkEvent::PairingFailed {
                            device_id: from_device,
                        });
                    }
                }
                ControlFrame::PairingFinish {
                    from_device,
                    proof,
                    agreed_self,
                } => {
                    let valid = {
                        let mut pending = self.pending_pairings.lock();
                        let Some(PendingPairing {
                            phase: PairingPhase::AwaitingProof { key, request_self },
                            ..
                        }) = pending.get(&from_device)
                        else {
                            return;
                        };
                        let ok = (!agreed_self || *request_self)
                            && proof.is_some_and(|mac| {
                                pairing_proof(key, true, agreed_self)
                                    == blake3::Hash::from_bytes(mac)
                            });
                        pending.remove(&from_device);
                        ok
                    };
                    if valid {
                        *self.active_qr_pairing.lock() = None;
                    }
                    if !valid || self.elevate_device_trust(from_device, agreed_self).is_err() {
                        let _ = self.events_tx.send(BlinkEvent::PairingFailed {
                            device_id: from_device,
                        });
                    }
                }
                ControlFrame::SignedDeliveryAck {
                    recipient,
                    conv_id,
                    msg_id,
                    new_hlc,
                    signature,
                } => {
                    let Ok(Some(peer)) = self.store.get_device(recipient) else {
                        return;
                    };
                    let bytes = ack_payload(recipient, conv_id, msg_id, new_hlc);
                    if DeviceIdentity::verify(&peer.ed25519_pub, &bytes, &signature).is_ok() {
                        self.acknowledge_delivery(recipient, conv_id, msg_id, new_hlc);
                    }
                }
                ControlFrame::DeliveryAck {
                    conv_id,
                    msg_id,
                    new_hlc,
                } => {
                    // Legacy peers did not carry their identity in the ack.
                    if let Some(peer) = self.net.connected_peer(peer_addr) {
                        self.acknowledge_delivery(peer, conv_id, msg_id, new_hlc);
                    }
                }
                ControlFrame::ReadReceipt {
                    conv_id,
                    reader_id,
                    up_to_hlc,
                } => {
                    let local_conv_id = self.map_inbound_conv_id(conv_id, reader_id);
                    if reader_id == self.self_device_id() {
                        let _ = self
                            .store
                            .mark_conversation_read(local_conv_id, reader_id, up_to_hlc);
                    } else {
                        let _ = self
                            .store
                            .record_peer_read(local_conv_id, reader_id, up_to_hlc);
                    }
                }
                ControlFrame::SyncHello {
                    from_device,
                    conv_id,
                    latest_hlc,
                } => {
                    let local_conv_id = self.map_inbound_conv_id(conv_id, from_device);
                    if !self
                        .store
                        .list_conversation_members(local_conv_id)
                        .unwrap_or_default()
                        .contains(&from_device)
                    {
                        return;
                    }
                    if local_conv_id == self.self_conversation_id()
                        && !self
                            .store
                            .get_device(from_device)
                            .ok()
                            .flatten()
                            .is_some_and(|peer| peer.trust_level == TrustLevel::SelfCluster)
                    {
                        return;
                    }
                    let Ok(missing) =
                        self.store
                            .list_messages_after(local_conv_id, latest_hlc, 200)
                    else {
                        return;
                    };
                    let Some(peer) = self.store.get_device(from_device).ok().flatten() else {
                        return;
                    };
                    let mut frames = Vec::with_capacity(missing.len());
                    for m in &missing {
                        if m.sender_id != self.self_device_id()
                            || m.deleted_at.is_some()
                            || matches!(m.body, MessageBody::Clipboard { .. })
                        {
                            continue;
                        }
                        if let Ok(env) = self.encrypt_envelope_for_peer(m, &peer.x25519_pub) {
                            frames.push(env);
                        }
                    }
                    if !frames.is_empty() {
                        let target = self.net.peer_addr(from_device).unwrap_or(peer_addr);
                        let resp = ControlFrame::MissingEvents { conv_id, frames };
                        let _ = self.net.send_control(target, &resp).await;
                    }
                }
                ControlFrame::MissingEvents { frames, .. } => {
                    for env in frames {
                        self.ingest_encrypted_envelope(env, None).await;
                    }
                }
                ControlFrame::GroupKeyDist {
                    sender_id,
                    conv_id,
                    title,
                    epoch,
                    members,
                    nonce,
                    wrapped_key,
                    signature,
                } => {
                    let self_id = self.identity.device_id();
                    if epoch == 0
                        || sender_id == self_id
                        || conv_id == self.self_conversation_id()
                    {
                        return;
                    }
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    if sender.ed25519_pub == [0u8; 32] {
                        return;
                    }
                    let sig_payload =
                        group_key_signing_bytes(&sender_id, &conv_id, epoch, &nonce, &wrapped_key);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let existing = self.store.get_conversation(conv_id).ok().flatten();
                    if let Some(ref cur) = existing {
                        if cur.conv_type != ConversationType::Group {
                            return;
                        }
                        let cur_members = self
                            .store
                            .list_conversation_members(conv_id)
                            .unwrap_or_default();
                        if !cur_members.contains(&sender_id) {
                            return;
                        }
                        if epoch < cur.current_epoch {
                            return;
                        }
                        if epoch == cur.current_epoch
                            && self.group_keys.key_for_epoch(conv_id, epoch).is_some()
                        {
                            return;
                        }
                    }
                    let Ok(record) = GroupKeyManager::unwrap_from_sender(
                        &self.identity,
                        &sender.x25519_pub,
                        conv_id,
                        epoch,
                        &nonce,
                        &wrapped_key,
                    ) else {
                        return;
                    };
                    let was_epoch_upgrade = existing
                        .as_ref()
                        .is_some_and(|cur| epoch > cur.current_epoch);
                    let mut summary = ConversationSummary {
                        conv_id,
                        conv_type: ConversationType::Group,
                        title,
                        current_epoch: epoch,
                        pinned: existing.as_ref().map(|c| c.pinned).unwrap_or(false),
                        muted: existing.as_ref().map(|c| c.muted).unwrap_or(false),
                        unread_count: existing.as_ref().map(|c| c.unread_count).unwrap_or(0),
                        last_msg_hlc: existing
                            .as_ref()
                            .map(|c| c.last_msg_hlc)
                            .unwrap_or_default(),
                        last_preview: existing.and_then(|c| c.last_preview),
                        updated_at: current_wall_ms(),
                    };
                    if self.store.upsert_conversation(&summary).is_err() {
                        return;
                    }
                    let included = members.contains(&self_id);
                    if !included {
                        self.group_keys.remove_conversation(conv_id);
                        let _ = self.store.delete_group_key(conv_id);
                    } else {
                        if self
                            .store
                            .save_group_key(conv_id, epoch, &record.key)
                            .is_err()
                        {
                            return;
                        }
                        self.group_keys.install_epoch_key(record);
                    }
                    let prev_members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    for old in prev_members {
                        if !members.contains(&old) {
                            let _ = self.store.remove_conversation_member(conv_id, old);
                        }
                    }
                    for m in members {
                        let role = if m == sender_id {
                            MemberRole::Owner
                        } else {
                            MemberRole::Member
                        };
                        let _ = self.store.add_conversation_member(conv_id, m, role, epoch);
                    }
                    summary.current_epoch = epoch;
                    let _ = self
                        .events_tx
                        .send(BlinkEvent::ConversationUpdated(summary));
                    if was_epoch_upgrade && included {
                        let _ = self.request_sync(sender_id, conv_id);
                    }
                }
                ControlFrame::MessageRecall {
                    conv_id,
                    msg_id,
                    sender_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload = recall_signing_bytes(&conv_id, &msg_id, &sender_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    // Only the original message sender may recall a message
                    let Ok(Some(orig_sender)) = self.store.get_message_sender(msg_id) else {
                        return;
                    };
                    if orig_sender != sender_id {
                        return;
                    }
                    let local_conv_id = self.map_inbound_conv_id(conv_id, sender_id);
                    let _ = self.store.recall_message(msg_id);
                    let _ = self.events_tx.send(BlinkEvent::MessageRecalled {
                        conv_id: local_conv_id,
                        msg_id,
                    });
                }
                ControlFrame::ReactionAdd {
                    conv_id,
                    msg_id,
                    emoji,
                    sender_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload = reaction_signing_bytes(&conv_id, &msg_id, &emoji, &sender_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let local_conv_id = self.map_inbound_conv_id(conv_id, sender_id);
                    let _ = self.store.add_reaction(msg_id, sender_id, &emoji);
                    let _ = self.events_tx.send(BlinkEvent::ReactionUpdated {
                        conv_id: local_conv_id,
                        msg_id,
                        emoji,
                        sender_id,
                    });
                }
                ControlFrame::Typing {
                    conv_id,
                    sender_id,
                    is_typing,
                } => {
                    if sender_id == self.identity.device_id() {
                        return;
                    }
                    if self.store.get_device(sender_id).ok().flatten().is_none() {
                        return;
                    }
                    let local_conv_id = self.map_inbound_conv_id(conv_id, sender_id);
                    let _ = self.events_tx.send(BlinkEvent::TypingIndicator {
                        conv_id: local_conv_id,
                        sender_id,
                        is_typing,
                    });
                }
                ControlFrame::GroupMemberLeft {
                    conv_id,
                    sender_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload = group_member_left_signing_bytes(&conv_id, &sender_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    if !members.contains(&sender_id) {
                        return;
                    }
                    let _ = self.store.remove_conversation_member(conv_id, sender_id);
                    let is_owner = self
                        .store
                        .get_member_role(conv_id, self.identity.device_id())
                        .ok()
                        .flatten()
                        == Some(MemberRole::Owner as i64);
                    if is_owner {
                        let _ = self.rotate_group_key(conv_id);
                    } else if let Some(summary) = self
                        .store
                        .list_conversations()
                        .ok()
                        .and_then(|list| list.into_iter().find(|c| c.conv_id == conv_id))
                    {
                        let _ = self.events_tx.send(BlinkEvent::ConversationUpdated(summary));
                    }
                }
                ControlFrame::GroupMemberRemoved {
                    conv_id,
                    sender_id,
                    target_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload =
                        group_member_removed_signing_bytes(&conv_id, &sender_id, &target_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    if !members.contains(&sender_id) {
                        return;
                    }
                    let _ = self.store.remove_conversation_member(conv_id, target_id);
                    if target_id == self.identity.device_id() {
                        self.group_keys.remove_conversation(conv_id);
                        let _ = self.store.delete_group_key(conv_id);
                    }
                    if let Some(summary) = self
                        .store
                        .list_conversations()
                        .ok()
                        .and_then(|list| list.into_iter().find(|c| c.conv_id == conv_id))
                    {
                        let _ = self.events_tx.send(BlinkEvent::ConversationUpdated(summary));
                    }
                }
                ControlFrame::GroupKeySyncRequest {
                    conv_id,
                    sender_id,
                    have_epoch,
                    signature,
                } => {
                    let self_id = self.self_device_id();
                    if conv_id == self.self_conversation_id() || sender_id == self_id {
                        return;
                    }
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    if sender.ed25519_pub == [0u8; 32] {
                        return;
                    }
                    let sig_payload =
                        group_key_sync_req_signing_bytes(&conv_id, &sender_id, have_epoch);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let Ok(Some(conv)) = self.store.get_conversation(conv_id) else {
                        return;
                    };
                    if conv.conv_type != ConversationType::Group {
                        return;
                    }
                    let members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    if !members.contains(&self_id) || !members.contains(&sender_id) {
                        return;
                    }
                    let Some((cur_epoch, _)) = self.group_keys.current_epoch(conv_id) else {
                        return;
                    };
                    if cur_epoch <= have_epoch {
                        return;
                    }
                    self.maybe_push_latest_group_key(conv_id, sender_id, Some(peer_addr));
                }
                ControlFrame::TotpVaultSyncReq {
                    sender_id,
                    recipient_id,
                    nonce,
                    ciphertext,
                    signature,
                } => {
                    self.handle_totp_sync_req(
                        peer_addr,
                        sender_id,
                        recipient_id,
                        nonce,
                        ciphertext,
                        signature,
                    );
                }
                ControlFrame::TotpVaultSync {
                    sender_id,
                    recipient_id,
                    nonce,
                    ciphertext,
                    signature,
                } => {
                    self.handle_totp_sync_batch(
                        sender_id,
                        recipient_id,
                        nonce,
                        ciphertext,
                        signature,
                    );
                }
                ControlFrame::SelfUpgradeRequest {
                    from_device,
                    to_device,
                    nonce,
                    signature,
                } => {
                    let Some(sender) = self.verify_verified_sender(from_device, to_device) else {
                        return;
                    };
                    let sig_bytes = self_upgrade_req_bytes(from_device, to_device, &nonce);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err()
                    {
                        return;
                    }
                    let self_id = self.self_device_id();
                    let already_consented = sender.trust_level == TrustLevel::SelfCluster || {
                        let mut pending = self.pending_self_upgrades.lock();
                        if matches!(pending.get(&from_device), Some(p) if p.outgoing) {
                            pending.remove(&from_device);
                            true
                        } else {
                            false
                        }
                    };
                    if already_consented {
                        let resp_bytes =
                            self_upgrade_resp_bytes(self_id, from_device, &nonce, true);
                        let reply = ControlFrame::SelfUpgradeResponse {
                            from_device: self_id,
                            to_device: from_device,
                            nonce,
                            accepted: true,
                            signature: self.identity.sign(&resp_bytes).to_vec(),
                        };
                        let sent = self.net.send_control(peer_addr, &reply).await.is_ok();
                        if sender.trust_level != TrustLevel::SelfCluster {
                            if !sent || self.elevate_device_trust(from_device, true).is_err() {
                                let _ = self.events_tx.send(BlinkEvent::SelfUpgradeDeclined {
                                    device_id: from_device,
                                });
                            }
                        } else if sent {
                            self.request_totp_sync(from_device, Some(peer_addr), true);
                            self.send_self_cluster_roster_to_peer(from_device, Some(peer_addr), true, true);
                        }
                        return;
                    }
                    self.begin_self_upgrade(from_device, nonce, false);
                    let _ = self.events_tx.send(BlinkEvent::SelfUpgradeRequested {
                        device_id: from_device,
                    });
                }
                ControlFrame::SelfUpgradeResponse {
                    from_device,
                    to_device,
                    nonce,
                    accepted,
                    signature,
                } => {
                    let Some(sender) = self.verify_verified_sender(from_device, to_device) else {
                        return;
                    };
                    let sig_bytes =
                        self_upgrade_resp_bytes(from_device, to_device, &nonce, accepted);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err()
                    {
                        return;
                    }
                    let matched = {
                        let mut pending = self.pending_self_upgrades.lock();
                        match pending.get(&from_device) {
                            Some(entry) if entry.nonce == nonce && (entry.outgoing || !accepted) => {
                                let was_outgoing = entry.outgoing;
                                pending.remove(&from_device);
                                Some(was_outgoing)
                            }
                            _ => None,
                        }
                    };
                    let Some(was_outgoing) = matched else {
                        return;
                    };
                    if was_outgoing && accepted {
                        if self.elevate_device_trust(from_device, true).is_err() {
                            let _ = self.events_tx.send(BlinkEvent::SelfUpgradeDeclined {
                                device_id: from_device,
                            });
                        }
                    } else {
                        let _ = self.events_tx.send(BlinkEvent::SelfUpgradeDeclined {
                            device_id: from_device,
                        });
                    }
                }
                ControlFrame::SelfClusterRoster {
                    from_device,
                    to_device,
                    want_reply,
                    entries,
                    signature,
                } => {
                    self.handle_self_cluster_roster(
                        peer_addr,
                        from_device,
                        to_device,
                        want_reply,
                        entries,
                        signature,
                    )
                    .await;
                }
                ControlFrame::QuickDropOffer {
                    session_id,
                    sender_id,
                    sender_name,
                    files,
                    total_bytes,
                    signature,
                } => {
                    self.handle_quick_drop_offer(
                        peer_addr,
                        session_id,
                        sender_id,
                        sender_name,
                        files,
                        total_bytes,
                        signature,
                    );
                }
                ControlFrame::QuickDropResponse {
                    session_id,
                    responder_id,
                    accepted,
                    signature,
                } => {
                    self.handle_quick_drop_response(session_id, responder_id, accepted, signature);
                }
                ControlFrame::QuickDropCancel {
                    session_id,
                    sender_id,
                    signature,
                } => {
                    self.handle_quick_drop_cancel(session_id, sender_id, signature);
                }
                ControlFrame::QuickDropComplete {
                    session_id,
                    receiver_id,
                    signature,
                } => {
                    self.handle_quick_drop_complete(session_id, receiver_id, signature);
                }
            },
            NetInbound::Message {
                peer_addr,
                envelope,
            } => {
                self.ingest_encrypted_envelope(envelope, Some(peer_addr))
                    .await;
            }
            NetInbound::Blob { peer_addr, frame } => {
                self.handle_blob_frame(peer_addr, frame).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::part_path_for;
    use std::net::{IpAddr, Ipv4Addr};
    use std::time::Duration;

    fn start_test_node(name: &str) -> (Arc<BlinkClient>, Arc<MemoryAdapters>) {
        let adapt = Arc::new(MemoryAdapters::default());
        let client = BlinkClient::start(
            BlinkConfig {
                data_dir: ":memory:".into(),
                device_name: name.into(),
                listen_port: 0,
                auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                enable_lan_discovery: false,
            },
            adapt.clone(),
        )
        .unwrap();
        (client, adapt)
    }

    fn connect_pair(a: &Arc<BlinkClient>, b: &Arc<BlinkClient>) {
        let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), a.local_addr().port());
        let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), b.local_addr().port());
        let mut info_a = a.store.get_device(a.self_device_id()).unwrap().unwrap();
        let mut info_b = b.store.get_device(b.self_device_id()).unwrap().unwrap();
        for dev in [&mut info_a, &mut info_b] {
            dev.is_self = false;
            dev.trust_level = TrustLevel::Unverified;
        }
        a.add_manual_peer(info_b, addr_b).unwrap();
        b.add_manual_peer(info_a, addr_a).unwrap();
    }

    fn start_test_pair() -> (
        Arc<BlinkClient>,
        Arc<BlinkClient>,
        Arc<MemoryAdapters>,
        Arc<MemoryAdapters>,
    ) {
        let (client_a, adapt_a) = start_test_node("Alice-Desktop");
        let (client_b, adapt_b) = start_test_node("Bob-Phone");
        connect_pair(&client_a, &client_b);
        (client_a, client_b, adapt_a, adapt_b)
    }

    #[test]
    fn device_name_override_persists_until_reset() {
        let path = std::env::temp_dir().join(format!("blink-name-{}", uuid::Uuid::now_v7()));
        let mut config = BlinkConfig {
            data_dir: path.to_string_lossy().into_owned(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let adapters = Arc::new(MemoryAdapters::default());
        let client = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        assert_eq!(client.device_name(), BlinkConfig::system_device_name());
        let id = client.self_device_id();
        assert_eq!(
            client.set_device_name(Some("  工作电脑  ".into())).unwrap(),
            "工作电脑"
        );
        for invalid in [" ".to_owned(), "a\nb".to_owned(), "字".repeat(61)] {
            assert!(client.set_device_name(Some(invalid)).is_err());
        }
        assert_eq!(
            client.store.get_device(id).unwrap().unwrap().nickname,
            "工作电脑"
        );
        client.shutdown();
        drop(client);

        config.device_name = "System B".into();
        let client = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        assert_eq!(client.device_name(), "工作电脑");
        assert_eq!(client.set_device_name(None).unwrap(), "System B");
        client.shutdown();
        drop(client);

        config.device_name = "System C".into();
        let client = BlinkClient::start(config, adapters).unwrap();
        assert_eq!(client.self_device_id(), id);
        assert_eq!(client.device_name(), "System C");
        client.shutdown();
        drop(client);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn name_changes_reach_connected_peer_and_direct_chat() {
        let (a, b, _, _) = start_test_pair();
        let id = a.self_device_id();
        wait_for(&b, || {
            b.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == id && d.online)
        });
        let chat = b.open_direct_chat(id).unwrap();
        for (name, expected) in [
            (Some("New name".into()), "New name"),
            (None, "Alice-Desktop"),
        ] {
            a.set_device_name(name).unwrap();
            wait_for(&b, || {
                b.list_discovered_devices()
                    .iter()
                    .any(|d| d.nickname == expected)
            });
            assert!(b
                .list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == chat.conv_id && c.title == expected));
        }
        b.expire_peers(current_wall_ms() + PEER_TIMEOUT_MS);
        assert!(b.list_discovered_devices()[0].online);
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn only_trusted_offline_peers_remain_visible() {
        let (client, _) = start_test_node("local");
        let mut events = client.subscribe_channel();
        let mut peer = client
            .store
            .get_device(client.self_device_id())
            .unwrap()
            .unwrap();
        peer.is_self = false;
        let seen = current_wall_ms();
        peer.last_seen_at = seen;
        for (index, trust) in [
            TrustLevel::Verified,
            TrustLevel::SelfCluster,
            TrustLevel::Unverified,
        ]
        .into_iter()
        .enumerate()
        {
            peer.device_id = DeviceId::from_ed25519_pub(&[index as u8; 32]);
            peer.trust_level = trust;
            client.store.upsert_device(&peer).unwrap();
        }
        let stored = client.list_discovered_devices();
        assert_eq!(stored.len(), 2);
        assert!(stored
            .iter()
            .all(|d| !d.online && d.trust_level != TrustLevel::Unverified));
        peer.online = true;
        client
            .discovered
            .write()
            .insert(peer.device_id, peer.clone());
        client.expire_peers(seen + PEER_TIMEOUT_MS - 1);
        assert_eq!(
            client
                .list_discovered_devices()
                .iter()
                .filter(|d| d.online)
                .count(),
            1
        );
        client.expire_peers(seen + PEER_TIMEOUT_MS);
        assert!(
            matches!(events.try_recv(), Ok(BlinkEvent::DeviceOffline(id)) if id == peer.device_id)
        );
        assert_eq!(client.list_discovered_devices().len(), 2);
        assert!(client.store.get_device(peer.device_id).unwrap().is_some());
        client.expire_peers(seen + PEER_TIMEOUT_MS + 1000);
        assert!(events.try_recv().is_err());
        client.shutdown();
    }

    #[test]
    fn group_epoch_survives_restart_and_is_removed_with_the_group() {
        let path = std::env::temp_dir().join(format!("blink-group-{}", uuid::Uuid::now_v7()));
        let config = BlinkConfig {
            data_dir: path.to_string_lossy().into_owned(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let adapters = Arc::new(MemoryAdapters::default());
        let client = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        let group = client.create_group("restart".into(), vec![]).unwrap();
        let before = client.group_keys.current_epoch(group.conv_id).unwrap();
        client.shutdown();
        drop(client);

        let restored = BlinkClient::start(config, adapters).unwrap();
        assert_eq!(
            restored.group_keys.current_epoch(group.conv_id),
            Some(before)
        );
        restored.delete_conversation(group.conv_id).unwrap();
        assert!(restored.store.load_group_keys().unwrap().is_empty());
        restored.shutdown();
        drop(restored);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn one_way_discovery_restores_the_return_route_for_known_peers() {
        let (desktop, _) = start_test_node("Desktop");
        let (phone, _) = start_test_node("Phone");
        let mut info = desktop
            .store
            .get_device(desktop.self_device_id())
            .unwrap()
            .unwrap();
        info.is_self = false;
        info.trust_level = TrustLevel::Verified;
        phone.store.upsert_device(&info).unwrap();
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, desktop.local_addr().port()));
        phone.net.register_peer_addr(info.device_id, addr);
        info.trust_level = TrustLevel::Unverified;
        info.port = addr.port();
        info.last_ip = Some(addr.ip().to_string());
        info.ed25519_pub = [0; 32];
        info.x25519_pub = [0; 32];
        let mut events = desktop.subscribe_channel();
        desktop.runtime.block_on(async {
            phone
                .handle_net_inbound(NetInbound::PeerDiscovered(info))
                .await;
            tokio::time::timeout(Duration::from_secs(3), async {
                while !matches!(
                    events.recv().await.unwrap(),
                    BlinkEvent::DeviceDiscovered(_)
                ) {}
            })
            .await
            .expect("the known peer did not announce its return route");
        });
        assert_eq!(
            desktop.net.peer_addr(phone.self_device_id()),
            Some(SocketAddr::from((
                Ipv4Addr::LOCALHOST,
                phone.local_addr().port()
            )))
        );
        phone.shutdown();
        desktop.shutdown();
    }

    #[test]
    fn manual_connect_replies_even_if_the_caller_was_already_discovered() {
        let (desktop, _) = start_test_node("Desktop");
        let (phone, _) = start_test_node("Phone");
        let info = phone
            .store
            .get_device(phone.self_device_id())
            .unwrap()
            .unwrap();
        desktop
            .runtime
            .block_on(desktop.handle_net_inbound(NetInbound::PeerDiscovered(info)));

        let mut events = phone.subscribe_channel();
        phone
            .connect_manual_address(&format!("127.0.0.1:{}", desktop.local_addr().port()))
            .unwrap();
        phone.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let BlinkEvent::DeviceDiscovered(peer) = events.recv().await.unwrap() {
                        assert_eq!(peer.device_id, desktop.self_device_id());
                        break;
                    }
                }
            })
            .await
            .expect("no signed heartbeat reply");
        });
        phone.shutdown();
        desktop.shutdown();
    }

    #[test]
    fn two_clients_e2ee_chat_search_and_clipboard_sync() {
        let (client_a, client_b, adapt_a, adapt_b) = start_test_pair();
        adapt_a.set_clipboard("cargo test --workspace");
        adapt_b.set_clipboard("keep local clipboard");

        let bob_id = client_b.self_device_id();
        let mut rx_b = client_b.subscribe_channel();
        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let sent = client_a
            .send_text(chat.conv_id, "Hello over QUIC E2EE!".into(), None, vec![])
            .unwrap();

        let received = client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if m.msg_id == sent.msg_id {
                            return m;
                        }
                    }
                }
            })
            .await
            .expect("did not receive encrypted message")
        });
        assert_eq!(received.body.plain_text(), "Hello over QUIC E2EE!");
        assert_eq!(client_b.search_messages("QUIC", 10).unwrap().len(), 1);

        client_a.push_clipboard(chat.conv_id).unwrap();
        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if matches!(m.body, MessageBody::Clipboard { .. }) {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("did not receive clipboard sync");
        });
        assert_eq!(
            adapt_b.read_clipboard_text().unwrap(),
            "keep local clipboard"
        );

        client_a.shutdown();
        client_b.shutdown();
    }

    fn wait_for(client: &BlinkClient, mut ready: impl FnMut() -> bool) {
        client.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                while !ready() {
                    tokio::time::sleep(Duration::from_millis(15)).await;
                }
            })
            .await
            .expect("condition timed out");
        });
    }

    #[test]
    fn wrong_pin_and_cancel_do_not_elevate_either_peer() {
        let (a, b, _, _) = start_test_pair();
        let (aid, bid) = (a.self_device_id(), b.self_device_id());
        let pin = a.start_pairing(bid).unwrap();
        a.confirm_pairing(bid, &pin, true).unwrap();
        wait_for(&b, || b.pending_pairings.lock().contains_key(&aid));
        let wrong = if pin == "000000" { "000001" } else { "000000" };
        b.confirm_pairing(aid, wrong, true).unwrap();
        wait_for(&b, || !b.pending_pairings.lock().contains_key(&aid));
        assert!(a.pending_pairings.lock().is_empty());
        assert_eq!(
            a.store.get_device(bid).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );
        assert_eq!(
            b.store.get_device(aid).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );
        let pin = a.start_pairing(bid).unwrap();
        wait_for(&b, || b.pending_pairings.lock().contains_key(&aid));
        b.cancel_pairing(aid);
        assert!(b.confirm_pairing(aid, &pin, false).is_err());
        a.cancel_pairing(bid);
        assert!(a.confirm_pairing(bid, &pin, true).is_err());
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn self_cluster_and_automatic_clipboard_require_consent() {
        let (a, b, aa, bb) = start_test_pair();
        let (aid, bid) = (a.self_device_id(), b.self_device_id());
        for (mutual, trust) in [
            (false, TrustLevel::Verified),
            (true, TrustLevel::SelfCluster),
        ] {
            let pin = a.start_pairing(bid).unwrap();
            if mutual {
                a.confirm_pairing(bid, &pin, true).unwrap();
            }
            wait_for(&b, || b.pending_pairings.lock().contains_key(&aid));
            b.confirm_pairing(aid, &pin, true).unwrap();
            wait_for(&a, || {
                a.store.get_device(bid).unwrap().unwrap().trust_level == trust
                    && b.store.get_device(aid).unwrap().unwrap().trust_level == trust
            });
        }
        aa.set_clipboard("controlled sync");
        b.set_auto_clipboard_sync(true);
        a.push_clipboard(a.self_conversation_id()).unwrap();
        wait_for(&b, || {
            bb.read_clipboard_text().unwrap() == "controlled sync"
        });
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn group_queue_survives_restart_and_tracks_each_recipient() {
        let path = std::env::temp_dir().join(format!("blink-outbox-{}", uuid::Uuid::now_v7()));
        let config = BlinkConfig {
            data_dir: path.to_string_lossy().into_owned(),
            enable_lan_discovery: false,
            ..BlinkConfig::default()
        };
        let adapters = Arc::new(MemoryAdapters::default());
        let a = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        let (b, _) = start_test_node("B");
        let (c, _) = start_test_node("C");
        connect_pair(&a, &b);
        connect_pair(&a, &c);
        let (bid, cid) = (b.self_device_id(), c.self_device_id());
        let group = a
            .create_group("offline".into(), vec![bid, cid])
            .unwrap()
            .conv_id;
        wait_for(&a, || {
            b.group_keys.current_epoch(group).is_some()
                && c.group_keys.current_epoch(group).is_some()
        });
        a.shutdown();
        drop(a);
        let a = BlinkClient::start(config.clone(), adapters.clone()).unwrap();
        let removed = a.send_text(group, "recalled".into(), None, vec![]).unwrap();
        a.recall_message(removed.msg_id).unwrap();
        adapters.set_clipboard("never replay");
        a.push_clipboard(group).unwrap();
        for i in 0..70 {
            a.send_text(group, format!("batch {i}"), None, vec![])
                .unwrap();
        }
        a.shutdown();
        drop(a);
        let a = BlinkClient::start(config, adapters).unwrap();
        assert_eq!(a.store.pending_for(bid, 0, 100).unwrap().len(), 70);
        connect_pair(&a, &b);
        wait_for(&a, || a.store.pending_for(bid, 0, 1).unwrap().is_empty());
        assert_eq!(a.store.pending_for(cid, 0, 100).unwrap().len(), 70);
        assert_eq!(
            a.list_messages(group, None, 1).unwrap()[0].state,
            DeliveryState::Sent
        );
        connect_pair(&a, &c);
        wait_for(&a, || a.store.pending_for(cid, 0, 1).unwrap().is_empty());
        assert_eq!(
            a.list_messages(group, None, 1).unwrap()[0].state,
            DeliveryState::Delivered
        );
        assert_eq!(b.list_messages(group, None, 100).unwrap().len(), 70);
        assert_eq!(c.list_messages(group, None, 100).unwrap().len(), 70);
        a.shutdown();
        b.shutdown();
        c.shutdown();
        drop(a);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn rediscovery_at_unchanged_address_retries_and_duplicate_is_idempotent() {
        let (a, _) = start_test_node("Sender");
        let (b, _) = start_test_node("Receiver");
        let id = b.self_device_id();
        let chat = a.open_direct_chat(id).unwrap().conv_id;
        let msg = a
            .send_text(chat, "lost receipt".into(), None, vec![])
            .unwrap();
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, b.local_addr().port()));
        let mut info = b.store.get_device(id).unwrap().unwrap();
        info.is_self = false;
        info.trust_level = TrustLevel::Unverified;
        info.last_ip = Some(addr.ip().to_string());
        info.port = addr.port();
        a.discovered.write().insert(id, info.clone());
        a.net.register_peer_addr(id, addr);
        a.runtime
            .block_on(a.handle_net_inbound(NetInbound::PeerDiscovered(info.clone())));
        wait_for(&a, || !a.store.has_pending_for(id).unwrap());
        let duplicate = a.encrypt_envelope_for_peer(&msg, &info.x25519_pub).unwrap();
        let mut events = b.subscribe_channel();
        b.runtime
            .block_on(b.ingest_encrypted_envelope(duplicate, None));
        assert!(events.try_recv().is_err());
        assert_eq!(b.list_messages(chat, None, 10).unwrap().len(), 1);
        let summary = b
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == chat)
            .unwrap();
        assert_eq!(summary.unread_count, 1);
        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn regression_no_trust_without_an_active_pairing() {
        let (alice, bob, _, _) = start_test_pair();
        let id = bob.self_device_id();
        assert!(alice.confirm_pairing(id, "123456", true).is_err());
        assert_eq!(
            alice.store.get_device(id).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );
    }

    #[test]
    fn regression_reconnect_delivers_older_messages_once() {
        let (alice, _) = start_test_node("Alice");
        let (bob, _) = start_test_node("Bob");
        let chat = alice.open_direct_chat(bob.self_device_id()).unwrap();
        let first = alice
            .send_text(chat.conv_id, "offline".into(), None, vec![])
            .unwrap();
        bob.open_direct_chat(alice.self_device_id()).unwrap();
        bob.send_text(chat.conv_id, "newer".into(), None, vec![])
            .unwrap();
        connect_pair(&alice, &bob);
        alice.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(4), async {
                loop {
                    let msgs = alice.list_messages(chat.conv_id, None, 10).unwrap();
                    if msgs.len() == 2
                        && msgs.iter().any(|m| {
                            m.msg_id == first.msg_id && m.state == DeliveryState::Delivered
                        })
                    {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("reconnect did not deliver and acknowledge both directions");
        });
        assert_eq!(bob.list_messages(chat.conv_id, None, 10).unwrap().len(), 2);
        assert_eq!(bob.search_messages("offline", 10).unwrap().len(), 1);
        assert_eq!(
            bob.list_conversations()
                .unwrap()
                .iter()
                .find(|c| c.conv_id == chat.conv_id)
                .unwrap()
                .unread_count,
            1
        );
        alice.shutdown();
        bob.shutdown();
    }

    #[test]
    fn spake2_two_way_handshake_verifies_both_peers() {
        let (client_a, client_b, _, _) = start_test_pair();
        let alice_id = client_a.self_device_id();
        let bob_id = client_b.self_device_id();
        let mut rx_a = client_a.subscribe_channel();
        let mut rx_b = client_b.subscribe_channel();

        // Alice initiates pairing -> sends PairingInit to Bob
        let pin = client_a.start_pairing(bob_id).unwrap();

        // Bob receives PairingRequested
        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::PairingRequested { device_id }) = rx_b.recv().await {
                        if device_id == alice_id {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Bob did not receive PairingInit");
        });

        // Bob confirms with the 6-digit PIN -> sends PairingResponse with confirm_mac
        client_b.confirm_pairing(alice_id, &pin, false).unwrap();

        // Alice verifies confirm_mac and automatically upgrades Bob to Verified
        client_a.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::DeviceVerified {
                        device_id,
                        trust_level,
                    }) = rx_a.recv().await
                    {
                        if device_id == bob_id && trust_level == TrustLevel::Verified {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Alice did not verify Bob via SPAKE2 PairingResponse");
        });

        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                while !matches!(rx_b.recv().await.unwrap(), BlinkEvent::DeviceVerified { device_id, .. } if device_id == alice_id) {}
            }).await.expect("responder never got the initiator proof");
        });

        assert_eq!(
            client_a
                .store
                .get_device(bob_id)
                .unwrap()
                .unwrap()
                .trust_level,
            TrustLevel::Verified
        );
        assert_eq!(
            client_b
                .store
                .get_device(alice_id)
                .unwrap()
                .unwrap()
                .trust_level,
            TrustLevel::Verified
        );

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn direct_chat_delivers_only_to_conversation_members() {
        let (alice, _) = start_test_node("Alice");
        let (bob, _) = start_test_node("Bob");
        let (charlie, _) = start_test_node("Charlie");
        connect_pair(&alice, &bob);
        connect_pair(&alice, &charlie);

        let mut rx_b = bob.subscribe_channel();
        let mut rx_c = charlie.subscribe_channel();

        let chat = alice.open_direct_chat(bob.self_device_id()).unwrap();
        let sent = alice
            .send_text(chat.conv_id, "Private for Bob only".into(), None, vec![])
            .unwrap();

        // Bob receives the message
        bob.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if m.msg_id == sent.msg_id {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Bob should receive the 1v1 message");
        });

        // Charlie must NOT receive it
        let charlie_got_msg = charlie.runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(350), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_c.recv().await {
                        if m.msg_id == sent.msg_id {
                            return true;
                        }
                    }
                }
            })
            .await
            .unwrap_or(false)
        });
        assert!(
            !charlie_got_msg,
            "Unrelated peer Charlie received 1v1 message!"
        );

        // Bob cannot recall Alice's message
        assert!(bob.recall_message(sent.msg_id).is_err());

        alice.shutdown();
        bob.shutdown();
        charlie.shutdown();
    }

    #[test]
    fn group_epoch_distribution_and_gossip_sync() {
        let (client_a, client_b, _, _) = start_test_pair();
        let bob_id = client_b.self_device_id();
        let alice_id = client_a.self_device_id();
        let mut rx_b = client_b.subscribe_channel();

        // Alice creates an encrypted Group and distributes Epoch 1 key to Bob
        let group = client_a
            .create_group("LAN Core Team".into(), vec![bob_id])
            .unwrap();

        // Wait until Bob receives GroupKeyDist
        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::ConversationUpdated(c)) = rx_b.recv().await {
                        if c.conv_id == group.conv_id {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("Bob did not receive GroupKeyDist");
        });

        // Insert a message locally on Alice (simulating offline send while Bob was away)
        let offline_msg = MessageView {
            msg_id: MessageId::new(),
            conv_id: group.conv_id,
            sender_id: alice_id,
            hlc_ts: client_a.clock.now(),
            epoch: 1,
            msg_type: blink_core::MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: "Offline group catchup via Gossip".into(),
                mentions: vec![],
            },
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };
        client_a.store.insert_message(&offline_msg, false).unwrap();

        // Bob reconnects and triggers SyncHello -> MissingEvents
        client_b.request_sync(alice_id, group.conv_id).unwrap();
        let synced = client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Ok(BlinkEvent::MessageReceived(m)) = rx_b.recv().await {
                        if m.msg_id == offline_msg.msg_id {
                            return m;
                        }
                    }
                }
            })
            .await
            .expect("Gossip catchup failed")
        });
        assert_eq!(synced.body.plain_text(), "Offline group catchup via Gossip");

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn chunked_blake3_file_transfer_over_quic() {
        let (client_a, client_b, _, _) = start_test_pair();
        let bob_id = client_b.self_device_id();

        let tmp_dir = std::env::temp_dir().join(format!("blinkim-test-{}", current_wall_ms()));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_file = tmp_dir.join("sample.bin");
        let payload: Vec<u8> = (0..DEFAULT_CHUNK_SIZE + 100_000).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src_file, &payload).unwrap();

        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let file_msg = client_a
            .send_file(chat.conv_id, src_file.to_str().unwrap())
            .unwrap();
        let MessageBody::File {
            blake3_hash,
            total_chunks,
            ..
        } = file_msg.body
        else {
            panic!("expected file message");
        };
        assert_eq!(total_chunks, 2);

        let mut rx_b = client_b.subscribe_channel();
        let dl_dir = tmp_dir.join("downloads");
        // The phone has only the message ID, not the sender's file key or path.
        wait_for(&client_b, || {
            client_b.find_blob(&blake3_hash).unwrap().is_some()
        });
        assert!(client_b
            .find_blob(&blake3_hash)
            .unwrap()
            .unwrap()
            .local_path
            .is_none());
        let dest = client_b
            .request_message_download(file_msg.msg_id, dl_dir.clone())
            .unwrap();

        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(BlinkEvent::TransferProgress {
                        received_chunks,
                        total_chunks: tc,
                        ..
                    }) = rx_b.recv().await
                    {
                        if received_chunks >= tc {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("chunked file transfer timed out");
        });

        let downloaded = std::fs::read(&dest).unwrap();
        assert_eq!(downloaded.len(), payload.len());
        assert_eq!(*blake3::hash(&downloaded).as_bytes(), blake3_hash);
        assert_eq!(
            client_b
                .request_message_download(file_msg.msg_id, dl_dir.clone())
                .unwrap(),
            dest
        );
        client_b.store.recall_message(file_msg.msg_id).unwrap();
        assert!(client_b
            .request_message_download(file_msg.msg_id, dl_dir)
            .is_err());
        let _ = std::fs::remove_dir_all(&tmp_dir);

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn clipboard_text_preview_preserves_long_cjk_and_truncates_utf8_safely() {
        let long_cjk = "生日: 1/1 测试角色\n".repeat(40); // > 120 chars, < 64 KiB
        assert!(long_cjk.chars().count() > 120);
        assert_eq!(BlinkClient::clipboard_text_preview(&long_cjk), long_cjk);

        let huge_cjk = "测".repeat(BlinkClient::CLIPBOARD_PREVIEW_MAX_BYTES); // 3 bytes/char
        let truncated = BlinkClient::clipboard_text_preview(&huge_cjk);
        assert!(truncated.len() <= BlinkClient::CLIPBOARD_PREVIEW_MAX_BYTES);
        assert!(truncated.is_char_boundary(truncated.len()));
        assert!(!truncated.is_empty());
    }

    #[test]
    fn e2e_clipboard_image_push_and_blob_transfer() {
        let (client_a, client_b, adapt_a, adapt_b) = start_test_pair();
        let bob_id = client_b.self_device_id();

        let fake_png: Vec<u8> = b"\x89PNG\r\n\x1a\nFAKE_IMAGE_PAYLOAD_FOR_TEST".to_vec();
        let expected_hash = *blake3::hash(&fake_png).as_bytes();
        adapt_a.set_clipboard_image(fake_png.clone());

        let mut rx_b = client_b.subscribe_channel();
        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let sent = client_a.push_clipboard(chat.conv_id).unwrap();
        assert!(matches!(
            sent.body,
            MessageBody::Clipboard {
                content_type: ClipboardContentType::Image,
                blob_hash: Some(h),
                ..
            } if h == expected_hash
        ));

        client_b.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(BlinkEvent::TransferProgress {
                        blake3_hash,
                        received_chunks,
                        total_chunks,
                    }) = rx_b.recv().await
                    {
                        if blake3_hash == expected_hash && received_chunks >= total_chunks {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("clipboard image blob transfer timed out");
        });

        let blob = client_b.find_blob(&expected_hash).unwrap().expect("blob should exist on B");
        assert_eq!(blob.mime_type, "image/png");
        let local_path = blob.local_path.expect("local_path should be set");
        assert_eq!(std::fs::read(&local_path).unwrap(), fake_png);
        assert!(adapt_b.get_clipboard_image().is_none());

        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn subscribe_events_survives_broadcast_lag() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        let (client, _) = start_test_node("LagNode");
        let gate = Arc::new(AtomicBool::new(true));
        let received = Arc::new(AtomicUsize::new(0));
        struct SlowListener {
            gate: Arc<AtomicBool>,
            received: Arc<AtomicUsize>,
        }
        impl BlinkEventListener for SlowListener {
            fn on_event(&self, _event: BlinkEvent) {
                while self.gate.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                self.received.fetch_add(1, Ordering::AcqRel);
            }
        }
        client.subscribe_events(Box::new(SlowListener {
            gate: gate.clone(),
            received: received.clone(),
        }));
        std::thread::sleep(Duration::from_millis(20));
        // Overflow the 1024-slot broadcast channel while the first event blocks the listener.
        let dummy = DeviceId([9u8; 32]);
        for _ in 0..1300 {
            let _ = client.events_tx.send(BlinkEvent::DeviceOffline(dummy));
        }
        gate.store(false, Ordering::Release);
        std::thread::sleep(Duration::from_millis(50));
        let before = received.load(Ordering::Acquire);
        let _ = client.events_tx.send(BlinkEvent::DeviceOffline(dummy));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while received.load(Ordering::Acquire) <= before && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            received.load(Ordering::Acquire) > before,
            "subscribe_events must keep delivering events after broadcast lag"
        );
        client.shutdown();
    }

    #[test]
    fn remote_read_receipt_keeps_local_unread_count() {
        let (client, _) = start_test_node("ReaderNode");
        let peer_id = DeviceId([7u8; 32]);
        let conv_id = ConversationId([4u8; 32]);
        let hlc = HlcTimestamp(1_750_000_000_000u64 << 16);
        client
            .store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Chat,
                title: "Peer".into(),
                current_epoch: 0,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: hlc,
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();
        client
            .store
            .add_conversation_member(conv_id, peer_id, MemberRole::Member, 0)
            .unwrap();
        let incoming = MessageView {
            msg_id: MessageId([5u8; 16]),
            conv_id,
            sender_id: peer_id,
            hlc_ts: hlc,
            epoch: 0,
            msg_type: blink_core::MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: "hi".into(),
                mentions: vec![],
            },
            state: DeliveryState::Delivered,
            edited_at: None,
            deleted_at: None,
            reactions: std::collections::BTreeMap::new(),
        };
        client.store.insert_message(&incoming, true).unwrap();
        client.store.record_peer_read(conv_id, peer_id, hlc).unwrap();
        let summary = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .unwrap();
        assert_eq!(summary.unread_count, 1);
        client.mark_read(conv_id, hlc).unwrap();
        let cleared = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .unwrap();
        assert_eq!(cleared.unread_count, 0);
        client.shutdown();
    }

    #[test]
    fn pin_unpin_and_upsert_preserve_state() {
        let (client, _) = start_test_node("PinNode");
        let self_conv = client.self_conversation_id();
        // SelfCluster stays pinned even if unpin is requested.
        let _ = client.set_conversation_pinned(self_conv, false);
        let self_sum = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == self_conv)
            .unwrap();
        assert!(self_sum.pinned);

        let g = client.create_group("Team".into(), vec![]).unwrap();
        assert!(!g.pinned);
        client.set_conversation_pinned(g.conv_id, true).unwrap();
        let pinned = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        assert!(pinned.pinned);

        // Upserting with pinned=false preserves persisted pin state.
        let mut updated = pinned.clone();
        updated.pinned = false;
        updated.title = "Team Renamed".into();
        client.store.upsert_conversation(&updated).unwrap();
        let preserved = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        assert!(preserved.pinned);
        assert_eq!(preserved.title, "Team Renamed");

        client.set_conversation_pinned(g.conv_id, false).unwrap();
        let unpinned = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap();
        assert!(!unpinned.pinned);
        client.shutdown();
    }

    #[test]
    fn group_member_removal_rotate_and_forward_text() {
        let (client, _) = start_test_node("GroupNode");
        let peer_id = DeviceId([9u8; 32]);
        let g = client.create_group("Ops".into(), vec![]).unwrap();
        client
            .store
            .add_conversation_member(g.conv_id, peer_id, MemberRole::Member, 1)
            .unwrap();
        assert!(client
            .list_conversation_members(g.conv_id)
            .unwrap()
            .contains(&peer_id));

        let remaining = client.remove_group_member(g.conv_id, peer_id).unwrap();
        assert!(!remaining.contains(&peer_id));
        let epoch_after_remove = client
            .list_conversations()
            .unwrap()
            .into_iter()
            .find(|c| c.conv_id == g.conv_id)
            .unwrap()
            .current_epoch;
        assert!(epoch_after_remove > g.current_epoch);
        assert!(!client
            .list_conversation_members(g.conv_id)
            .unwrap()
            .contains(&peer_id));

        let epoch_after_rotate = client.rotate_group_key(g.conv_id).unwrap();
        assert!(epoch_after_rotate > epoch_after_remove);

        let sent = client
            .send_text(g.conv_id, "deploy ok".into(), None, vec![])
            .unwrap();
        let target = client.self_conversation_id();
        client.forward_message(sent.msg_id, target).unwrap();
        let target_msgs = client.list_messages(target, None, 20).unwrap();
        assert!(target_msgs.iter().any(|m| match &m.body {
            MessageBody::Text { text, .. } => text == "deploy ok",
            _ => false,
        }));

        client.leave_group(g.conv_id).unwrap();
        assert!(!client
            .list_conversations()
            .unwrap()
            .iter()
            .any(|c| c.conv_id == g.conv_id));
        client.shutdown();
    }

    #[test]
    fn cross_lan_group_invite_auto_upgrades_offline_peer_and_blocks_removed() {
        let base_dir = std::env::temp_dir().join(format!("blink-cross-lan-{}", uuid::Uuid::now_v7()));
        let pc1_dir = base_dir.join("pc1");
        let app_dir = base_dir.join("app");
        let pc2_dir = base_dir.join("pc2");
        let pc1_adapt = Arc::new(MemoryAdapters::default());
        let app_adapt = Arc::new(MemoryAdapters::default());
        let pc2_adapt = Arc::new(MemoryAdapters::default());

        let pc1_cfg = BlinkConfig {
            data_dir: pc1_dir.to_string_lossy().into_owned(),
            device_name: "PC1".into(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: false,
        };
        let app_cfg = BlinkConfig {
            data_dir: app_dir.to_string_lossy().into_owned(),
            device_name: "App".into(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: false,
        };
        let pc2_cfg = BlinkConfig {
            data_dir: pc2_dir.to_string_lossy().into_owned(),
            device_name: "PC2".into(),
            listen_port: 0,
            auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
            enable_lan_discovery: false,
        };

        let pc1 = BlinkClient::start(pc1_cfg.clone(), pc1_adapt.clone()).unwrap();
        let app = BlinkClient::start(app_cfg.clone(), app_adapt.clone()).unwrap();
        connect_pair(&pc1, &app);
        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();

        wait_for(&app, || {
            app.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == pc1_id && d.online)
        });
        wait_for(&pc1, || {
            pc1.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == app_id && d.online)
        });

        // 1. LAN 1: PC1 and App create group at Epoch 1
        let group = pc1.create_group("Cross-LAN Team".into(), vec![app_id]).unwrap();
        wait_for(&app, || {
            app.list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == group.conv_id && c.current_epoch == 1)
        });

        // 2. PC1 goes offline (App moves to LAN 2)
        pc1.shutdown();
        drop(pc1);

        let pc2 = BlinkClient::start(pc2_cfg.clone(), pc2_adapt.clone()).unwrap();
        let pc2_id = pc2.self_device_id();
        connect_pair(&app, &pc2);
        wait_for(&app, || {
            app.list_discovered_devices()
                .iter()
                .any(|d| d.device_id == pc2_id && d.online)
        });

        // App invites PC2 in LAN 2 -> rotates to Epoch 2, queues PC1 offline
        app.invite_to_group(group.conv_id, vec![pc2_id]).unwrap();
        wait_for(&pc2, || {
            pc2.list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == group.conv_id && c.current_epoch == 2)
        });

        // App sends a message at Epoch 2 while PC1 is offline, then App restarts (e.g. app update)
        let msg_app_ep2 = app
            .send_text(group.conv_id, "Epoch 2 from App".into(), None, vec![])
            .unwrap();
        wait_for(&pc2, || {
            pc2.list_messages(group.conv_id, None, 20)
                .unwrap()
                .iter()
                .any(|m| m.msg_id == msg_app_ep2.msg_id)
        });
        app.shutdown();
        drop(app);

        // 3. Both App and PC1 restart and reconnect on LAN 1
        let app = BlinkClient::start(app_cfg, app_adapt).unwrap();
        let pc1 = BlinkClient::start(pc1_cfg, pc1_adapt).unwrap();
        // PC1 sends a message while still at Epoch 1 before upgrading
        let msg_pc1_ep1 = pc1
            .send_text(group.conv_id, "Epoch 1 from PC1".into(), None, vec![])
            .unwrap();
        connect_pair(&pc1, &app);

        // PC1 must auto-upgrade to Epoch 2 and receive App's Epoch 2 message
        wait_for(&pc1, || {
            pc1.list_conversations()
                .unwrap()
                .iter()
                .any(|c| c.conv_id == group.conv_id && c.current_epoch == 2)
                && pc1
                    .list_messages(group.conv_id, None, 20)
                    .unwrap()
                    .iter()
                    .any(|m| m.msg_id == msg_app_ep2.msg_id)
        });
        // App must still decrypt PC1's queued Epoch 1 message even after restart!
        wait_for(&app, || {
            app.list_messages(group.conv_id, None, 20)
                .unwrap()
                .iter()
                .any(|m| m.msg_id == msg_pc1_ep1.msg_id)
        });

        // PC1 now sends at Epoch 2
        let msg_pc1_ep2 = pc1
            .send_text(group.conv_id, "Epoch 2 from PC1".into(), None, vec![])
            .unwrap();
        assert_eq!(msg_pc1_ep2.epoch, 2);
        wait_for(&app, || {
            app.list_messages(group.conv_id, None, 20)
                .unwrap()
                .iter()
                .any(|m| m.msg_id == msg_pc1_ep2.msg_id)
        });

        // 4. Security: removed member cannot request or receive Epoch 3 keys
        app.remove_group_member(group.conv_id, pc2_id).unwrap();
        connect_pair(&app, &pc2);
        let req_payload = group_key_sync_req_signing_bytes(&group.conv_id, &pc2_id, 2);
        let req_sig = pc2.identity.sign(&req_payload).to_vec();
        let app_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), app.local_addr().port());
        pc2.runtime.block_on(async {
            let _ = pc2
                .net
                .send_control(
                    app_addr,
                    &ControlFrame::GroupKeySyncRequest {
                        conv_id: group.conv_id,
                        sender_id: pc2_id,
                        have_epoch: 2,
                        signature: req_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(250));
        assert_ne!(
            pc2.group_keys.current_epoch(group.conv_id).map(|(e, _)| e),
            Some(3),
            "removed member must never receive rotated Epoch 3 key"
        );

        pc1.shutdown();
        app.shutdown();
        pc2.shutdown();
        let _ = std::fs::remove_dir_all(base_dir);
    }

    #[test]
    fn totp_syncs_only_within_self_cluster_and_handles_multihop_older_hlc() {
        let (mac, mac_adapt) = start_test_node("Mac");
        let (phone, _) = start_test_node("Phone");
        let (home_pc, _) = start_test_node("HomePC");
        let (friend, _) = start_test_node("Friend");

        connect_pair(&mac, &phone);
        connect_pair(&phone, &home_pc);
        connect_pair(&phone, &friend);

        let mac_id = mac.self_device_id();
        let phone_id = phone.self_device_id();
        let home_id = home_pc.self_device_id();
        let friend_id = friend.self_device_id();

        mac.elevate_device_trust(phone_id, true).unwrap();
        phone.elevate_device_trust(mac_id, true).unwrap();
        phone.elevate_device_trust(home_id, true).unwrap();
        home_pc.elevate_device_trust(phone_id, true).unwrap();
        phone.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(phone_id, false).unwrap();

        let uri = "otpauth://totp/GitHub:alice@acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub";
        let preview = phone.preview_totp_uri(uri, 59).unwrap();
        assert!(preview.duplicate_entry_id.is_none());
        let added = phone
            .add_totp_from_uri(uri, None, None, "primary".into())
            .unwrap();
        let dup_preview = phone.preview_totp_uri(uri, 59).unwrap();
        assert_eq!(dup_preview.duplicate_entry_id, Some(added.id));

        wait_for(&mac, || mac.list_totp_codes(59).len() == 1);
        wait_for(&home_pc, || home_pc.list_totp_codes(59).len() == 1);
        std::thread::sleep(Duration::from_millis(180));
        assert!(friend.list_totp_codes(59).is_empty());

        // Sensitive copy writes locally and marks hash suppressed from auto-sync.
        mac.write_sensitive_clipboard_text("287082").unwrap();
        assert_eq!(mac_adapt.read_clipboard_text().unwrap(), "287082");
        let hash = *blake3::hash(b"287082").as_bytes();
        assert!(mac.clipboard_guard.should_ignore_local_event(&hash));

        // Verified (non-SelfCluster) peer cannot inject TOTP entries.
        let forged_entry = blink_core::TotpEntry {
            id: *uuid::Uuid::now_v7().as_bytes(),
            payload: blink_core::TotpEntryPayload {
                issuer: "Evil".into(),
                account: "x".into(),
                secret: b"12345678901234567890".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 1,
            },
            updated_at: HlcTimestamp::new(current_wall_ms() + 10_000, 0),
            updated_by: friend_id,
            deleted: false,
        };
        let phone_info = friend.store.get_device(phone_id).unwrap().unwrap();
        let phone_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), phone.local_addr().port());
        friend.send_totp_entries_to_peer(&phone_info, phone_addr, &[forged_entry]);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(phone.list_totp_codes(59).len(), 1);

        // Offline older-HLC entry on Mac still propagates Mac -> Phone -> HomePC via version digest.
        let old_id = *uuid::Uuid::now_v7().as_bytes();
        let old_entry = blink_core::TotpEntry {
            id: old_id,
            payload: blink_core::TotpEntryPayload {
                issuer: "LegacyVPN".into(),
                account: "ops".into(),
                secret: b"12345678901234567890".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 100,
            },
            updated_at: HlcTimestamp::new(100, 0),
            updated_by: mac_id,
            deleted: false,
        };
        mac.store.upsert_totp_entry(&old_entry).unwrap();
        mac.insert_totp_cache_lww(old_entry);

        phone.sync_totp_vault_now();
        wait_for(&phone, || phone.list_totp_codes(59).len() == 2);
        home_pc.sync_totp_vault_now();
        wait_for(&home_pc, || home_pc.list_totp_codes(59).len() == 2);
        assert!(friend.list_totp_codes(59).is_empty());

        // Update + tombstone delete propagate and clear secret bytes.
        mac.update_totp_entry(
            added.id,
            "GitHub Enterprise".into(),
            "alice@acme.test".into(),
            "updated".into(),
            true,
        )
        .unwrap();
        wait_for(&phone, || {
            phone
                .list_totp_codes(59)
                .iter()
                .any(|c| c.id == added.id && c.issuer == "GitHub Enterprise" && c.pinned)
        });
        phone.delete_totp_entry(old_id).unwrap();
        wait_for(&mac, || mac.list_totp_codes(59).len() == 1);
        wait_for(&home_pc, || home_pc.list_totp_codes(59).len() == 1);
        assert!(mac
            .store
            .get_totp_entry(old_id)
            .unwrap()
            .unwrap()
            .payload
            .secret
            .is_empty());

        mac.shutdown();
        phone.shutdown();
        home_pc.shutdown();
        friend.shutdown();
    }

    #[test]
    fn verified_peer_upgrades_to_self_cluster_without_pin_and_rejects_unverified_or_decline() {
        let (mac, _) = start_test_node("Mac");
        let (phone, _) = start_test_node("Phone");
        let (friend, _) = start_test_node("Friend");
        let (stranger, _) = start_test_node("Stranger");

        connect_pair(&mac, &phone);
        connect_pair(&mac, &friend);
        connect_pair(&mac, &stranger);

        let mac_id = mac.self_device_id();
        let phone_id = phone.self_device_id();
        let friend_id = friend.self_device_id();
        let stranger_id = stranger.self_device_id();

        mac.elevate_device_trust(phone_id, false).unwrap();
        phone.elevate_device_trust(mac_id, false).unwrap();
        mac.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(mac_id, false).unwrap();

        let uri = "otpauth://totp/GitHub:alice@acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub";
        phone
            .add_totp_from_uri(uri, None, None, String::new())
            .unwrap();
        std::thread::sleep(Duration::from_millis(120));
        assert!(mac.list_totp_codes(59).is_empty());

        // Self and Unverified peers are rejected locally.
        assert!(mac.request_self_upgrade(mac_id).is_err());
        assert!(mac.request_self_upgrade(stranger_id).is_err());

        // Forged inbound request from an Unverified peer is ignored.
        let mac_addr = stranger.net.peer_addr(mac_id).unwrap();
        let forged_nonce = [0x11; 16];
        let forged_sig = stranger
            .identity
            .sign(&self_upgrade_req_bytes(stranger_id, mac_id, &forged_nonce))
            .to_vec();
        stranger.runtime.block_on(async {
            let _ = stranger
                .net
                .send_control(
                    mac_addr,
                    &ControlFrame::SelfUpgradeRequest {
                        from_device: stranger_id,
                        to_device: mac_id,
                        nonce: forged_nonce,
                        signature: forged_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(120));
        assert!(mac.respond_self_upgrade(stranger_id, true).is_err());

        let mut rx_mac = mac.events_tx.subscribe();
        let mut rx_phone = phone.events_tx.subscribe();
        let mut rx_friend = friend.events_tx.subscribe();

        let recv_event = |rx: &mut broadcast::Receiver<BlinkEvent>,
                          pred: &dyn Fn(&BlinkEvent) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                match rx.try_recv() {
                    Ok(ev) if pred(&ev) => return true,
                    Ok(_) => continue,
                    Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
            false
        };

        // Decline path + bad-nonce rejection.
        mac.request_self_upgrade(friend_id).unwrap();
        assert!(recv_event(&mut rx_friend, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeRequested { device_id } if *device_id == mac_id
        )));

        let bad_nonce = [0xAB; 16];
        let bad_sig = friend
            .identity
            .sign(&self_upgrade_resp_bytes(friend_id, mac_id, &bad_nonce, true))
            .to_vec();
        friend.runtime.block_on(async {
            let _ = friend
                .net
                .send_control(
                    mac_addr,
                    &ControlFrame::SelfUpgradeResponse {
                        from_device: friend_id,
                        to_device: mac_id,
                        nonce: bad_nonce,
                        accepted: true,
                        signature: bad_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(
            mac.store.get_device(friend_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );

        friend.respond_self_upgrade(mac_id, false).unwrap();
        assert!(recv_event(&mut rx_mac, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeDeclined { device_id } if *device_id == friend_id
        )));
        assert_eq!(
            mac.store.get_device(friend_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );
        assert_eq!(
            friend.store.get_device(mac_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );
        assert!(friend.respond_self_upgrade(mac_id, true).is_err());

        // Initiator cancel dismisses the responder's incoming prompt.
        mac.request_self_upgrade(friend_id).unwrap();
        assert!(recv_event(&mut rx_friend, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeRequested { device_id } if *device_id == mac_id
        )));
        mac.cancel_self_upgrade(friend_id);
        assert!(recv_event(&mut rx_friend, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeDeclined { device_id } if *device_id == mac_id
        )));
        assert!(friend.respond_self_upgrade(mac_id, true).is_err());

        // Accept path upgrades both sides to SelfCluster and triggers TOTP sync.
        mac.request_self_upgrade(phone_id).unwrap();
        assert!(recv_event(&mut rx_phone, &|ev| matches!(
            ev,
            BlinkEvent::SelfUpgradeRequested { device_id } if *device_id == mac_id
        )));
        phone.respond_self_upgrade(mac_id, true).unwrap();
        wait_for(&mac, || {
            mac.store.get_device(phone_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });
        wait_for(&phone, || {
            phone.store.get_device(mac_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });
        wait_for(&mac, || mac.list_totp_codes(59).len() == 1);
        assert!(mac.request_self_upgrade(phone_id).is_err());
        assert!(friend.list_totp_codes(59).is_empty());

        // Simultaneous request from both sides upgrades cleanly without deadlock.
        mac.request_self_upgrade(friend_id).unwrap();
        friend.request_self_upgrade(mac_id).unwrap();
        wait_for(&mac, || {
            mac.store.get_device(friend_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });
        wait_for(&friend, || {
            friend.store.get_device(mac_id).unwrap().unwrap().trust_level == TrustLevel::SelfCluster
        });

        mac.shutdown();
        phone.shutdown();
        friend.shutdown();
        stranger.shutdown();
    }

    fn poll_event(
        rx: &mut broadcast::Receiver<BlinkEvent>,
        pred: &dyn Fn(&BlinkEvent) -> bool,
    ) -> bool {
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            match rx.try_recv() {
                Ok(ev) if pred(&ev) => return true,
                Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                Err(broadcast::error::TryRecvError::Empty) => {
                    std::thread::sleep(Duration::from_millis(15));
                }
                Err(broadcast::error::TryRecvError::Closed) => return false,
            }
        }
        false
    }

    #[test]
    fn self_cluster_auto_links_via_voucher_and_rejects_verified_and_forged() {
        let (pc1, _) = start_test_node("PC1");
        let (app, _) = start_test_node("App");
        let (pc2, _) = start_test_node("PC2");
        let (friend, _) = start_test_node("Friend");
        let (stranger, _) = start_test_node("Stranger");
        let (decoy, _) = start_test_node("Decoy");

        // Star topology only: PC1 and PC2 are never manually connected.
        connect_pair(&pc1, &app);
        connect_pair(&app, &pc2);
        connect_pair(&app, &friend);
        connect_pair(&pc1, &stranger);
        connect_pair(&pc1, &friend);

        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();
        let pc2_id = pc2.self_device_id();
        let friend_id = friend.self_device_id();
        let stranger_id = stranger.self_device_id();
        let decoy_info = decoy.store.get_device(decoy.self_device_id()).unwrap().unwrap();

        let mut rx_pc1 = pc1.events_tx.subscribe();
        let mut rx_pc2 = pc2.events_tx.subscribe();

        pc1.elevate_device_trust(app_id, true).unwrap();
        app.elevate_device_trust(pc1_id, true).unwrap();
        app.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(app_id, false).unwrap();
        pc1.elevate_device_trust(friend_id, false).unwrap();
        friend.elevate_device_trust(pc1_id, false).unwrap();

        // Now pair PC2 with App as SelfCluster -> PC1 and PC2 auto-link via App.
        app.elevate_device_trust(pc2_id, true).unwrap();
        pc2.elevate_device_trust(app_id, true).unwrap();

        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&pc2, || {
            pc2.store
                .get_device(pc1_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        assert!(poll_event(&mut rx_pc1, &|ev| matches!(
            ev,
            BlinkEvent::SelfClusterAutoLinked { device_id, via_device_id, .. }
                if *device_id == pc2_id && *via_device_id == app_id
        )));
        assert!(poll_event(&mut rx_pc2, &|ev| matches!(
            ev,
            BlinkEvent::SelfClusterAutoLinked { device_id, via_device_id, .. }
                if *device_id == pc1_id && *via_device_id == app_id
        )));

        // Verified friend is never auto-linked onto PC2 or promoted on PC1.
        std::thread::sleep(Duration::from_millis(180));
        assert!(pc2.store.get_device(friend_id).unwrap().is_none());
        assert_eq!(
            pc1.store.get_device(friend_id).unwrap().unwrap().trust_level,
            TrustLevel::Verified
        );

        // Forged vouchers from Verified or Unverified peers, or with tampered signatures, are ignored.
        let forged_entry = blink_core::SelfClusterRosterEntry {
            device_id: decoy_info.device_id,
            nickname: "Decoy".into(),
            ed25519_pub: decoy_info.ed25519_pub,
            x25519_pub: decoy_info.x25519_pub,
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            updated_hlc: HlcTimestamp::new(current_wall_ms() + 10_000, 0),
            revoked: false,
            actor_device_id: friend_id,
        };
        let pc1_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), pc1.local_addr().port());
        for (sender, sender_id) in [(&friend, friend_id), (&stranger, stranger_id)] {
            let entries = vec![forged_entry.clone()];
            let sig = sender
                .identity
                .sign(&self_cluster::self_cluster_roster_bytes(sender_id, pc1_id, false, &entries))
                .to_vec();
            let frame = ControlFrame::SelfClusterRoster {
                from_device: sender_id,
                to_device: pc1_id,
                want_reply: false,
                entries,
                signature: sig,
            };
            sender.runtime.block_on(async {
                let _ = sender.net.send_control(pc1_addr, &frame).await;
            });
        }
        // Mismatched pinned x25519_pub from a real SelfCluster voucher is rejected.
        let mut swapped = blink_core::SelfClusterRosterEntry {
            device_id: stranger_id,
            nickname: "Stranger".into(),
            ed25519_pub: stranger.identity.ed25519_public(),
            x25519_pub: [0x99; 32],
            os: PlatformOs::Linux,
            last_ip: None,
            port: 0,
            updated_hlc: HlcTimestamp::new(current_wall_ms() + 20_000, 0),
            revoked: false,
            actor_device_id: app_id,
        };
        let swapped_sig = app
            .identity
            .sign(&self_cluster::self_cluster_roster_bytes(app_id, pc1_id, false, &[swapped.clone()]))
            .to_vec();
        app.runtime.block_on(async {
            let _ = app
                .net
                .send_control(
                    pc1_addr,
                    &ControlFrame::SelfClusterRoster {
                        from_device: app_id,
                        to_device: pc1_id,
                        want_reply: false,
                        entries: vec![swapped.clone()],
                        signature: swapped_sig,
                    },
                )
                .await;
            // Also send valid key but tampered signature.
            swapped.x25519_pub = stranger.identity.x25519_public();
            let _ = app
                .net
                .send_control(
                    pc1_addr,
                    &ControlFrame::SelfClusterRoster {
                        from_device: app_id,
                        to_device: pc1_id,
                        want_reply: false,
                        entries: vec![swapped],
                        signature: vec![0u8; 64],
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(180));
        assert!(pc1.store.get_device(decoy_info.device_id).unwrap().is_none());
        assert_eq!(
            pc1.store.get_device(stranger_id).unwrap().unwrap().trust_level,
            TrustLevel::Unverified
        );

        // Shut down App and verify PC1 <-> PC2 communicate directly and sync TOTP.
        app.shutdown();
        let uri = "otpauth://totp/GitHub:alice@acme.test?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub";
        pc1.add_totp_from_uri(uri, None, None, String::new()).unwrap();
        wait_for(&pc2, || pc2.list_totp_codes(59).len() == 1);

        pc1.shutdown();
        pc2.shutdown();
        friend.shutdown();
        stranger.shutdown();
        decoy.shutdown();
    }

    #[test]
    fn self_cluster_revocation_broadcasts_prevents_resurrection_and_allows_repair() {
        let (pc1, _) = start_test_node("PC1");
        let (app, _) = start_test_node("App");
        let (pc2, _) = start_test_node("PC2");
        let (pc3, _) = start_test_node("PC3");

        connect_pair(&pc1, &app);
        connect_pair(&app, &pc2);
        connect_pair(&pc1, &pc3);

        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();
        let pc2_id = pc2.self_device_id();

        for (a, b) in [(&pc1, &app), (&app, &pc2), (&pc1, &pc3)] {
            a.elevate_device_trust(b.self_device_id(), true).unwrap();
            b.elevate_device_trust(a.self_device_id(), true).unwrap();
        }
        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&pc3, || {
            pc3.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        let stale_pc2_entry = pc1.store.get_self_cluster_roster_entry(pc2_id).unwrap().unwrap();

        let mut rx_pc1 = pc1.events_tx.subscribe();
        app.remove_device(pc2_id).unwrap();

        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .map(|d| d.trust_level)
                != Some(TrustLevel::SelfCluster)
        });
        wait_for(&pc3, || {
            pc3.store
                .get_device(pc2_id)
                .unwrap()
                .map(|d| d.trust_level)
                != Some(TrustLevel::SelfCluster)
        });
        assert!(poll_event(&mut rx_pc1, &|ev| matches!(
            ev,
            BlinkEvent::SelfClusterMemberRevoked { device_id, via_device_id, device_name, .. }
                if *device_id == pc2_id && *via_device_id == app_id && device_name == "PC2"
        )));

        // Replaying the older active entry (or equal-HLC active entry) must not resurrect PC2.
        let tombstone = pc1.store.get_self_cluster_roster_entry(pc2_id).unwrap().unwrap();
        assert!(tombstone.revoked);
        let mut equal_hlc_active = stale_pc2_entry.clone();
        equal_hlc_active.updated_hlc = tombstone.updated_hlc;
        equal_hlc_active.revoked = false;
        assert!(!pc1.store.upsert_self_cluster_roster_entry(&equal_hlc_active).unwrap());

        let pc1_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), pc1.local_addr().port());
        let replay_entries = vec![stale_pc2_entry, equal_hlc_active];
        let replay_sig = app
            .identity
            .sign(&self_cluster::self_cluster_roster_bytes(app_id, pc1_id, false, &replay_entries))
            .to_vec();
        app.runtime.block_on(async {
            let _ = app
                .net
                .send_control(
                    pc1_addr,
                    &ControlFrame::SelfClusterRoster {
                        from_device: app_id,
                        to_device: pc1_id,
                        want_reply: false,
                        entries: replay_entries,
                        signature: replay_sig,
                    },
                )
                .await;
        });
        std::thread::sleep(Duration::from_millis(180));
        assert!(
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .map(|d| d.trust_level)
                != Some(TrustLevel::SelfCluster)
        );

        // Manual re-pairing between App and PC2 advances HLC strictly past the tombstone.
        connect_pair(&app, &pc2);
        app.elevate_device_trust(pc2_id, true).unwrap();
        pc2.elevate_device_trust(app_id, true).unwrap();
        wait_for(&pc1, || {
            pc1.store
                .get_device(pc2_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });

        pc1.shutdown();
        app.shutdown();
        pc2.shutdown();
        pc3.shutdown();
    }

    #[test]
    fn self_cluster_backfills_pre_upgrade_members_without_overriding_revocation() {
        let (pc1, _) = start_test_node("PC1");
        let (app, _) = start_test_node("App");
        let (revoked_dev, _) = start_test_node("OldLaptop");
        let (fresh_dev, _) = start_test_node("Tablet");

        connect_pair(&pc1, &app);
        let pc1_id = pc1.self_device_id();
        let app_id = app.self_device_id();
        let revoked_id = revoked_dev.self_device_id();
        let fresh_id = fresh_dev.self_device_id();

        // Simulate pre-upgrade SelfCluster rows on App (no self_cluster_roster rows yet).
        for (id, dev) in [(revoked_id, &revoked_dev), (fresh_id, &fresh_dev)] {
            let mut info = dev.store.get_device(id).unwrap().unwrap();
            info.is_self = false;
            info.trust_level = TrustLevel::SelfCluster;
            info.online = false;
            app.store.upsert_device(&info).unwrap();
        }
        assert!(app.store.get_self_cluster_roster_entry(revoked_id).unwrap().is_none());

        // PC1 already revoked OldLaptop at a real wall-clock HLC.
        let tombstone = blink_core::SelfClusterRosterEntry {
            device_id: revoked_id,
            nickname: String::new(),
            ed25519_pub: [0u8; 32],
            x25519_pub: [0u8; 32],
            os: PlatformOs::Unknown,
            last_ip: None,
            port: 0,
            updated_hlc: pc1.clock.now(),
            revoked: true,
            actor_device_id: pc1_id,
        };
        pc1.store.upsert_self_cluster_roster_entry(&tombstone).unwrap();

        pc1.elevate_device_trust(app_id, true).unwrap();
        app.elevate_device_trust(pc1_id, true).unwrap();

        // Tablet (no tombstone) is auto-linked to PC1; OldLaptop stays revoked and propagates to App.
        wait_for(&pc1, || {
            pc1.store
                .get_device(fresh_id)
                .unwrap()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&app, || {
            app.store
                .get_self_cluster_roster_entry(revoked_id)
                .unwrap()
                .is_some_and(|e| e.revoked)
                && app.store.get_device(revoked_id).unwrap().is_none()
        });
        assert!(pc1.store.get_device(revoked_id).unwrap().is_none());

        pc1.shutdown();
        app.shutdown();
        revoked_dev.shutdown();
        fresh_dev.shutdown();
    }

    #[test]
    fn chunked_download_resumes_from_part_and_rejects_bad_total() {
        let (client_a, client_b, _, _) = start_test_pair();
        let alice_id = client_a.self_device_id();
        let bob_id = client_b.self_device_id();

        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-resume-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_file = tmp_dir.join("resume.bin");
        let payload: Vec<u8> = (0..DEFAULT_CHUNK_SIZE + 100_000).map(|i| ((i * 7 + 13) % 251) as u8).collect();
        std::fs::write(&src_file, &payload).unwrap();

        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let file_msg = client_a
            .send_file(chat.conv_id, src_file.to_str().unwrap())
            .unwrap();
        let MessageBody::File {
            blake3_hash,
            file_name,
            size_bytes,
            total_chunks,
            file_key,
            ..
        } = file_msg.body
        else {
            panic!("expected file message");
        };
        assert_eq!(total_chunks, 2);

        wait_for(&client_b, || {
            client_b.find_blob(&blake3_hash).unwrap().is_some()
        });

        let dl_dir = tmp_dir.join("downloads");
        // Mismatched total_chunks is rejected up front.
        assert!(client_b
            .request_file_download(
                alice_id,
                blake3_hash,
                file_name.clone(),
                size_bytes,
                total_chunks + 5,
                file_key,
                dl_dir.clone(),
            )
            .is_err());

        // Pre-seed chunk 0 in `.blinkpart` + persisted bitmap, and overwrite chunk 0 on sender's
        // blob file to prove chunk 0 is reused locally instead of re-downloaded.
        std::fs::create_dir_all(&dl_dir).unwrap();
        let expected_dest = dl_dir.join(&file_name);
        let part_path = part_path_for(&expected_dest);
        let mut partial = vec![0u8; payload.len()];
        partial[..DEFAULT_CHUNK_SIZE].copy_from_slice(&payload[..DEFAULT_CHUNK_SIZE]);
        std::fs::write(&part_path, &partial).unwrap();
        client_b
            .store
            .update_blob_chunk_bitmap(&blake3_hash, Some(&[0b0000_0001]))
            .unwrap();

        let sender_path = client_a
            .find_blob(&blake3_hash)
            .unwrap()
            .unwrap()
            .local_path
            .unwrap();
        let mut sender_corrupted = payload.clone();
        sender_corrupted[0] ^= 0xFF;
        std::fs::write(&sender_path, &sender_corrupted).unwrap();

        let dest = client_b
            .request_file_download(
                alice_id,
                blake3_hash,
                file_name,
                size_bytes,
                total_chunks,
                file_key,
                dl_dir,
            )
            .unwrap();
        assert_eq!(dest, expected_dest);

        wait_for(&client_b, || {
            client_b
                .find_blob(&blake3_hash)
                .unwrap()
                .is_some_and(|b| b.received_chunks == total_chunks)
                && dest.exists()
        });
        assert_eq!(std::fs::read(&dest).unwrap(), payload);
        assert!(!part_path.exists());
        assert_eq!(
            client_b.store.get_blob_chunk_bitmap(&blake3_hash).unwrap(),
            None
        );

        let _ = std::fs::remove_dir_all(&tmp_dir);
        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn batched_multi_chunk_raw_transfer_over_quic() {
        let (client_a, client_b, _, _) = start_test_pair();
        let bob_id = client_b.self_device_id();
        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-batch-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let src_file = tmp_dir.join("multi.bin");
        // 4 full 1 MiB chunks + tail exercises batched RequestChunks + BlobChunkRaw.
        let payload: Vec<u8> = (0..DEFAULT_CHUNK_SIZE * 4 + 321_000)
            .map(|i| ((i * 31 + 7) % 251) as u8)
            .collect();
        std::fs::write(&src_file, &payload).unwrap();

        let chat = client_a.open_direct_chat(bob_id).unwrap();
        let file_msg = client_a
            .send_file(chat.conv_id, src_file.to_str().unwrap())
            .unwrap();
        let MessageBody::File {
            blake3_hash,
            total_chunks,
            ..
        } = file_msg.body
        else {
            panic!("expected file message");
        };
        assert_eq!(total_chunks, 5);

        wait_for(&client_b, || {
            client_b.find_blob(&blake3_hash).unwrap().is_some()
        });
        let dl_dir = tmp_dir.join("downloads");
        let dest = client_b
            .request_message_download(file_msg.msg_id, dl_dir)
            .unwrap();
        wait_for(&client_b, || {
            client_b
                .find_blob(&blake3_hash)
                .unwrap()
                .is_some_and(|b| b.received_chunks == total_chunks)
                && dest.exists()
        });
        assert_eq!(std::fs::read(&dest).unwrap(), payload);

        let _ = std::fs::remove_dir_all(&tmp_dir);
        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn cancel_download_respects_keep_partial_flag() {
        let (client_a, client_b, _, _) = start_test_pair();
        let alice_id = client_a.self_device_id();
        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-cancel-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let dl_dir = tmp_dir.join("downloads");
        std::fs::create_dir_all(&dl_dir).unwrap();

        // Missing blob on Alice so download stays active and never finishes during the test.
        let hash = [0xABu8; 32];
        let size_bytes = (DEFAULT_CHUNK_SIZE * 2) as u64;
        let expected_dest = dl_dir.join("pending.bin");
        let part_path = part_path_for(&expected_dest);
        std::fs::write(&part_path, vec![0u8; size_bytes as usize]).unwrap();
        client_b
            .store
            .upsert_blob(&BlobRecord {
                blake3_hash: hash,
                file_name: "pending.bin".into(),
                size_bytes,
                mime_type: "application/octet-stream".into(),
                local_path: Some(expected_dest.to_string_lossy().to_string()),
                received_chunks: 1,
                total_chunks: 2,
            })
            .unwrap();
        client_b
            .store
            .update_blob_chunk_bitmap(&hash, Some(&[0b0000_0001]))
            .unwrap();

        client_b
            .request_file_download(alice_id, hash, "pending.bin".into(), size_bytes, 2, [1u8; 32], dl_dir.clone())
            .unwrap();
        assert!(client_b.cancel_download(hash, true).unwrap());
        assert!(part_path.exists());
        assert_eq!(
            client_b.store.get_blob_chunk_bitmap(&hash).unwrap(),
            Some(vec![0b0000_0001])
        );
        // Cancelling again when no longer active returns false, and keep_partial=false drops residue.
        assert!(!client_b.cancel_download(hash, false).unwrap());
        assert!(!part_path.exists());
        assert_eq!(client_b.store.get_blob_chunk_bitmap(&hash).unwrap(), None);

        // Fresh active cancel with keep_partial=false deletes part immediately.
        client_b
            .request_file_download(alice_id, hash, "pending.bin".into(), size_bytes, 2, [1u8; 32], dl_dir)
            .unwrap();
        assert!(part_path.exists());
        assert!(client_b.cancel_download(hash, false).unwrap());
        assert!(!part_path.exists());

        let _ = std::fs::remove_dir_all(&tmp_dir);
        client_a.shutdown();
        client_b.shutdown();
    }

    #[test]
    fn blob_gc_removes_orphans_enforces_quota_and_preserves_external() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "blinkim-gc-{}-{}",
            std::process::id(),
            current_wall_ms()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let data_dir = tmp_dir.join("data");
        let client = BlinkClient::start(
            BlinkConfig {
                data_dir: data_dir.to_string_lossy().to_string(),
                device_name: "GC-Node".into(),
                listen_port: 0,
                auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                enable_lan_discovery: false,
            },
            Arc::new(MemoryAdapters::default()),
        )
        .unwrap();

        let blobs_dir = client.blobs_dir();
        let thumbs_dir = client.data_dir().join("thumbs");
        std::fs::create_dir_all(&blobs_dir).unwrap();
        std::fs::create_dir_all(&thumbs_dir).unwrap();

        // 1. Orphan managed blob + thumb + stale part file
        let orphan_hash = [0x11u8; 32];
        let orphan_path = blobs_dir.join(hex::encode(orphan_hash));
        let orphan_thumb = thumbs_dir.join(format!("{}.jpg", hex::encode(orphan_hash)));
        std::fs::write(&orphan_path, vec![1u8; 4096]).unwrap();
        std::fs::write(&orphan_thumb, vec![2u8; 512]).unwrap();
        client
            .store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: orphan_hash,
                    file_name: "orphan.bin".into(),
                    size_bytes: 4096,
                    mime_type: "application/octet-stream".into(),
                    local_path: Some(orphan_path.to_string_lossy().to_string()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                true,
            )
            .unwrap();
        client
            .set_blob_thumb_path(&orphan_hash, Some(&orphan_thumb.to_string_lossy()))
            .unwrap();

        let stale_part = blobs_dir.join("stale.blinkpart");
        std::fs::write(&stale_part, vec![3u8; 1024]).unwrap();

        // 2. External (unmanaged) orphan file in user folder — must never be deleted!
        let ext_hash = [0x22u8; 32];
        let ext_path = tmp_dir.join("user-file.bin");
        std::fs::write(&ext_path, vec![4u8; 8192]).unwrap();
        client
            .store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: ext_hash,
                    file_name: "user-file.bin".into(),
                    size_bytes: 8192,
                    mime_type: "application/octet-stream".into(),
                    local_path: Some(ext_path.to_string_lossy().to_string()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                false,
            )
            .unwrap();

        // 3. Two referenced managed blobs (sent via send_file) for quota LRU eviction
        let src_old = tmp_dir.join("old.bin");
        let src_new = tmp_dir.join("new.bin");
        std::fs::write(&src_old, vec![5u8; 10_000]).unwrap();
        std::fs::write(&src_new, vec![6u8; 10_000]).unwrap();
        let self_conv = client.self_conversation_id();
        let msg_old = client.send_file(self_conv, src_old.to_str().unwrap()).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        let msg_new = client.send_file(self_conv, src_new.to_str().unwrap()).unwrap();
        let old_hash = msg_old.body.referenced_blob_hash().unwrap();
        let new_hash = msg_new.body.referenced_blob_hash().unwrap();
        let old_cached = blobs_dir.join(hex::encode(old_hash));
        let new_cached = blobs_dir.join(hex::encode(new_hash));
        assert!(old_cached.exists() && new_cached.exists());

        let before = client.blob_storage_stats().unwrap();
        assert_eq!(before.managed_blobs, 3);
        assert_eq!(before.external_blobs, 1);
        assert_eq!(before.orphan_managed_blobs, 1);

        // Quota of 12_000 keeps only the newer 10_000-byte referenced managed blob.
        let report = client.run_blob_gc(12_000, 0).unwrap();
        assert_eq!(report.removed_orphan_blobs, 1);
        assert_eq!(report.removed_thumb_files, 1);
        assert_eq!(report.removed_part_files, 1);
        assert_eq!(report.evicted_quota_blobs, 1);
        assert!(report.freed_bytes >= 4096 + 512 + 1024 + 10_000);

        assert!(!orphan_path.exists());
        assert!(!orphan_thumb.exists());
        assert!(!stale_part.exists());
        assert!(ext_path.exists(), "external file must never be deleted");
        assert!(src_old.exists(), "user source hard-link target must remain intact");
        assert!(!old_cached.exists(), "oldest managed copy evicted by quota");
        assert!(new_cached.exists(), "newest managed copy kept within quota");
        // Quota eviction clears local_path but preserves DB metadata row for re-download.
        let old_row = client.find_blob(&old_hash).unwrap().unwrap();
        assert!(old_row.local_path.is_none());
        assert!(client.find_blob(&orphan_hash).unwrap().is_none());

        client.shutdown();
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn totp_encrypted_backup_uri_batch_and_google_auth_migration() {
        let (a, _) = start_test_node("VaultSource");
        let (b, _) = start_test_node("VaultTarget");
        let (c, _) = start_test_node("VaultUriTarget");
        let ts = 1_700_000_000u64;

        let gh = a
            .add_totp_from_uri(
                "otpauth://totp/GitHub:alice@example.com?secret=JBSWY3DPEHPK3PXP&issuer=GitHub",
                None,
                None,
                "work".into(),
            )
            .unwrap();
        let cf = a
            .add_totp_manual(
                "Cloudflare".into(),
                "ops@example.com".into(),
                "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into(),
                blink_core::TotpAlgorithm::Sha256,
                8,
                30,
                String::new(),
            )
            .unwrap();

        // 1) Encrypted .blinkbackup export/import + wrong passphrase rejection + dedupe.
        let archive = a
            .export_totp_backup_with_iterations("correct-horse-battery-staple", true, 10_000)
            .unwrap();
        assert!(b.import_totp_backup(&archive, "wrong-passphrase").is_err());

        let report = b
            .import_totp_backup(&archive, "correct-horse-battery-staple")
            .unwrap();
        assert_eq!(report.imported, 2);
        assert_eq!(report.skipped_duplicates, 0);
        assert_eq!(report.skipped_invalid, 0);
        assert!(report.has_identity);

        let a_codes: Vec<_> = a
            .list_totp_codes(ts)
            .into_iter()
            .map(|v| (v.issuer, v.account, v.code))
            .collect();
        let b_codes: Vec<_> = b
            .list_totp_codes(ts)
            .into_iter()
            .map(|v| (v.issuer, v.account, v.code))
            .collect();
        assert_eq!(a_codes, b_codes);

        // Second import must deduplicate both entries.
        let dup_report = b
            .import_totp_backup(&archive, "correct-horse-battery-staple")
            .unwrap();
        assert_eq!(dup_report.imported, 0);
        assert_eq!(dup_report.skipped_duplicates, 2);

        // 2) Standard otpauth:// URI batch export/import with duplicate and invalid lines.
        let exported_uris = a.export_totp_uris().unwrap();
        assert_eq!(exported_uris.len(), 2);
        let batch = vec![
            exported_uris[0].clone(),
            exported_uris[0].clone(),
            "not-a-valid-uri".to_string(),
            exported_uris[1].clone(),
        ];
        let uri_report = c.import_totp_uris(&batch).unwrap();
        assert_eq!(uri_report.imported, 2);
        assert_eq!(uri_report.skipped_duplicates, 1);
        assert_eq!(uri_report.skipped_invalid, 1);
        let c_codes = c.list_totp_codes(ts);
        assert_eq!(c_codes.len(), 2);
        assert!(c_codes.iter().any(|v| v.issuer == gh.issuer));
        assert!(c_codes.iter().any(|v| v.issuer == cf.issuer));

        // 3) Google Authenticator otpauth-migration://offline?data=... import.
        fn encode_pb_bytes(tag: u8, data: &[u8], out: &mut Vec<u8>) {
            out.push(tag);
            let mut n = data.len();
            while n >= 0x80 {
                out.push(((n as u8) & 0x7f) | 0x80);
                n >>= 7;
            }
            out.push(n as u8);
            out.extend_from_slice(data);
        }
        let mut otp_param = Vec::new();
        encode_pb_bytes(0x0a, b"12345678901234567890", &mut otp_param); // secret
        encode_pb_bytes(0x12, b"AWS:root@corp.io", &mut otp_param); // name
        encode_pb_bytes(0x1a, b"AWS", &mut otp_param); // issuer
        otp_param.extend_from_slice(&[0x20, 1, 0x28, 1, 0x30, 2]); // SHA1, 6 digits, TOTP

        let mut payload = Vec::new();
        encode_pb_bytes(0x0a, &otp_param, &mut payload);
        let b64 = {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut s = String::new();
            for chunk in payload.chunks(3) {
                let b0 = chunk[0] as u32;
                let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
                let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
                let triple = (b0 << 16) | (b1 << 8) | b2;
                s.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
                s.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
                s.push(if chunk.len() > 1 {
                    TABLE[((triple >> 6) & 0x3f) as usize] as char
                } else {
                    '='
                });
                s.push(if chunk.len() > 2 {
                    TABLE[(triple & 0x3f) as usize] as char
                } else {
                    '='
                });
            }
            s.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D")
        };
        let mig_uri = format!("otpauth-migration://offline?data={b64}");
        let mig_report = c.import_google_authenticator_migration(&mig_uri).unwrap();
        assert_eq!(mig_report.imported, 1);
        assert_eq!(c.list_totp_codes(ts).len(), 3);
        assert!(c
            .list_totp_codes(ts)
            .iter()
            .any(|v| v.issuer == "AWS" && v.account == "root@corp.io"));

        a.shutdown();
        b.shutdown();
        c.shutdown();
    }

    #[test]
    fn qr_one_tap_pairing_connects_undiscovered_peers_and_respects_cancel_or_wrong_pin() {
        let (a, _) = start_test_node("QrHost");
        let (b, _) = start_test_node("QrScanner");
        let (c, _) = start_test_node("QrWrongPin");

        // Confirm neither node knows the other (mDNS is disabled in test_client).
        assert!(a.list_discovered_devices().iter().all(|d| d.device_id != b.self_device_id()));
        assert!(b.list_discovered_devices().iter().all(|d| d.device_id != a.self_device_id()));

        let a_loopback = format!("127.0.0.1:{}", a.local_addr().port());

        // Cancel clears active QR state.
        let cancelled_uri = a
            .create_pairing_qr(Some(a_loopback.clone()), true)
            .unwrap();
        assert!(PairingQrPayload::parse_uri(&cancelled_uri).is_ok());
        a.cancel_pairing_qr();
        assert!(a.active_qr_pairing.lock().is_none());

        // Generate fresh QR URI and one-tap pair from B without manual confirm_pairing.
        let qr_uri = a
            .create_pairing_qr(Some(a_loopback.clone()), true)
            .unwrap();
        let target_id = b.connect_and_pair_via_uri(&qr_uri, true).unwrap();
        assert_eq!(target_id, a.self_device_id());

        let aid = a.self_device_id();
        let bid = b.self_device_id();
        wait_for(&a, || {
            a.store
                .get_device(bid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&b, || {
            b.store
                .get_device(aid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        // Single-use QR must be cleared once pairing completes.
        assert!(a.active_qr_pairing.lock().is_none());

        // Tampered PIN must fail to elevate trust.
        let fresh_uri = a
            .create_pairing_qr(Some(a_loopback), false)
            .unwrap();
        let mut parsed = PairingQrPayload::parse_uri(&fresh_uri).unwrap();
        parsed.pin = if parsed.pin == "000000" {
            "111111".to_string()
        } else {
            "000000".to_string()
        };
        let bad_uri = parsed.to_uri().unwrap();
        let mut c_rx = c.events_tx.subscribe();
        c.connect_and_pair_via_uri(&bad_uri, false).unwrap();
        c.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let Ok(BlinkEvent::PairingFailed { device_id }) = c_rx.recv().await {
                        if device_id == aid {
                            return;
                        }
                    }
                }
            })
            .await
            .expect("tampered QR PIN must emit PairingFailed");
        });
        assert!(c
            .store
            .get_device(aid)
            .ok()
            .flatten()
            .is_none_or(|d| d.trust_level == TrustLevel::Unverified));

        a.shutdown();
        b.shutdown();
        c.shutdown();
    }

    #[test]
    fn on_network_changed_probes_persisted_trusted_peer_direct_address() {
        let (a, _) = start_test_node("NetProbeA");
        let (b, _) = start_test_node("NetProbeB");
        let a_loopback = format!("127.0.0.1:{}", a.local_addr().port());

        // Pair A and B via QR so both persist last_ip:port + SelfCluster trust in SQLite.
        let qr_uri = a
            .create_pairing_qr(Some(a_loopback), true)
            .unwrap();
        b.connect_and_pair_via_uri(&qr_uri, true).unwrap();

        let aid = a.self_device_id();
        let bid = b.self_device_id();
        wait_for(&a, || {
            a.store
                .get_device(bid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });
        wait_for(&b, || {
            b.store
                .get_device(aid)
                .ok()
                .flatten()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster)
        });

        // Clear in-memory discovery caches on both sides to simulate a subnet/network switch.
        a.discovered.write().clear();
        b.discovered.write().clear();

        // on_network_changed on A must probe B using persisted last_ip:port from SQLite.
        a.on_network_changed();
        wait_for(&b, || b.discovered.read().contains_key(&aid));

        a.shutdown();
        b.shutdown();
    }

    #[test]
    fn select_best_lan_ip_skips_vpn_tun_fake_ip_and_prefers_peer_subnet() {
        let interfaces = vec![
            ("lo0".to_string(), IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))),
            ("utun7".to_string(), IpAddr::V4(Ipv4Addr::new(198, 18, 0, 1))),
            ("utun4".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 0, 23))),
            ("bridge100".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 128, 1))),
            ("en0".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 31, 40))),
        ];
        assert_eq!(
            BlinkClient::select_best_lan_ip(&interfaces, &[]),
            Some(IpAddr::V4(Ipv4Addr::new(192, 168, 31, 40)))
        );

        // When two physical NICs exist, prefer the one on the same /24 as an online peer.
        let dual_nic = vec![
            ("en0".to_string(), IpAddr::V4(Ipv4Addr::new(192, 168, 31, 40))),
            ("en5".to_string(), IpAddr::V4(Ipv4Addr::new(10, 0, 8, 12))),
        ];
        assert_eq!(
            BlinkClient::select_best_lan_ip(&dual_nic, &[IpAddr::V4(Ipv4Addr::new(10, 0, 8, 99))]),
            Some(IpAddr::V4(Ipv4Addr::new(10, 0, 8, 12)))
        );

        // Purely virtual/fake-IP/CGNAT interfaces yield None.
        let virtual_only = vec![
            ("utun7".to_string(), IpAddr::V4(Ipv4Addr::new(198, 18, 0, 1))),
            ("tailscale0".to_string(), IpAddr::V4(Ipv4Addr::new(100, 100, 1, 2))),
            ("docker0".to_string(), IpAddr::V4(Ipv4Addr::new(172, 17, 0, 1))),
        ];
        assert_eq!(BlinkClient::select_best_lan_ip(&virtual_only, &[]), None);
    }
}
