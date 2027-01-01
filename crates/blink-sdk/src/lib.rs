//! `blink-sdk`: Cross-platform Headless IM Engine Facade (`BlinkClient`).
//! Supports 1v1 E2EE Chat, Group Epoch key rotation & distribution, Gossip offline catch-up,
//! BLAKE3 chunked file transfer with bounded concurrency & bitmap resume, signed control frames,
//! two-way SPAKE2 device pairing, and anti-loop background clipboard sync.

mod adapters;
mod backup;
mod clipboard;
mod devices;
mod dispatch;
mod group;
mod ingest;
mod messaging;
mod pairing;
mod quick_drop;
mod self_cluster;
mod signing;
mod totp;
mod transfer;
mod updater;
#[cfg(test)]
mod tests;

pub use adapters::{BlinkConfig, BlinkEventListener, MemoryAdapters, PlatformAdapters};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use adapters::DesktopAdapters;
pub use backup::{inspect_app_backup_file, restore_app_backup_replace_identity};
pub use blink_core::{
    default_backup_filename, AppBackupScope, AppBackupSummary, AppRestoreMode, AppRestoreReport,
    BlobGcReport, BlobStorageStats, PairingQrPayload, PendingUpdateRecord, QuickDropDirection,
    QuickDropFileMeta, QuickDropReceivePolicy, QuickDropSessionView, QuickDropStatus,
    TotpImportReport, UpdatePlatform, UpdateReleaseInfo, UpdateStatus, DEFAULT_CHUNK_SIZE,
};
pub use quick_drop::{
    sanitize_quick_drop_rel_path, QUICK_DROP_MAX_HISTORY, QUICK_DROP_PREHASH_LIMIT_BYTES,
};
pub use transfer::{DEFAULT_MANAGED_BLOB_QUOTA_BYTES, DEFAULT_ORPHAN_MIN_AGE_SECS};

use blink_clipboard::ClipboardAntiLoopGuard;
use blink_core::{
    current_wall_ms, AppLifecycleState, BlinkError, BlinkEvent, BlinkResult, ConversationId,
    ConversationSummary, ConversationType, DeviceId, DeviceInfo, HlcClock, HlcTimestamp, MemberRole, PlatformOs,
    TrustLevel,
};
use blink_crypto::{DeviceIdentity, GroupKeyManager, GroupKeyProvider, StoredIdentitySecret};
use blink_net::{BlinkNetNode, BLOB_CHANNEL_CAPACITY, CONTROL_CHANNEL_CAPACITY};
use blink_store::BlinkStore;
use parking_lot::{Mutex, RwLock};
use signing::{ActiveQrPairing, PendingPairing, PendingSelfUpgrade};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, Instant};
use tokio::runtime::{Builder as RuntimeBuilder, Runtime};
use tokio::sync::{broadcast, mpsc, Semaphore};
use transfer::{ActiveDownload, MAX_OPEN_SEND_FILES};

pub(crate) const MAX_CONCURRENT_CHUNK_REQUESTS: usize = 32;
pub(crate) const MAX_CONCURRENT_BLOB_TASKS: usize = 16;
pub(crate) const DEVICE_LAST_SEEN_PERSIST_INTERVAL_MS: u64 = 60_000;
pub(crate) const KEY_SYNC_COOLDOWN: Duration = Duration::from_secs(2);

pub(crate) type SendFileCache = Arc<Mutex<VecDeque<([u8; 32], PathBuf, Arc<File>)>>>;
pub(crate) type CancelledSendsMap = Arc<Mutex<HashMap<(DeviceId, [u8; 32]), Instant>>>;

pub struct BlinkClient {
    pub(crate) config: BlinkConfig,
    pub(crate) runtime: Runtime,
    pub(crate) workers: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    pub(crate) identity: Arc<DeviceIdentity>,
    pub(crate) store: Arc<BlinkStore>,
    pub(crate) clock: Arc<HlcClock>,
    pub(crate) group_keys: Arc<GroupKeyManager>,
    pub(crate) clipboard_guard: Arc<ClipboardAntiLoopGuard>,
    pub(crate) adapters: Arc<dyn PlatformAdapters>,
    pub(crate) net: Arc<BlinkNetNode>,
    pub(crate) events_tx: broadcast::Sender<BlinkEvent>,
    pub(crate) discovered: Arc<RwLock<HashMap<DeviceId, DeviceInfo>>>,
    pub(crate) pending_pairings: Arc<Mutex<HashMap<DeviceId, PendingPairing>>>,
    pub(crate) active_qr_pairing: Arc<Mutex<Option<ActiveQrPairing>>>,
    pub(crate) pending_self_upgrades: Arc<Mutex<HashMap<DeviceId, PendingSelfUpgrade>>>,
    pub(crate) self_weak: OnceLock<Weak<BlinkClient>>,
    pub(crate) active_downloads: Mutex<HashMap<[u8; 32], ActiveDownload>>,
    pub(crate) send_file_cache: SendFileCache,
    pub(crate) cancelled_sends: CancelledSendsMap,
    pub(crate) device_persisted_at: Mutex<HashMap<DeviceId, u64>>,
    pub(crate) retrying_peers: Arc<Mutex<HashSet<DeviceId>>>,
    pub(crate) key_sync_cooldown: Mutex<HashMap<(ConversationId, DeviceId), Instant>>,
    pub(crate) totp_cache: RwLock<HashMap<[u8; 16], blink_core::TotpEntry>>,
    pub(crate) totp_sync_cooldown: Mutex<HashMap<DeviceId, Instant>>,
    pub(crate) roster_sync_cooldown: Mutex<HashMap<DeviceId, Instant>>,
    pub(crate) quick_drop: Mutex<quick_drop::QuickDropState>,
    pub(crate) backup_op_lock: Mutex<()>,
    pub(crate) updater: Arc<updater::UpdaterManager>,
    pub(crate) lifecycle: RwLock<AppLifecycleState>,
    #[cfg(target_os = "ios")]
    pub(crate) ios_needs_transport_recovery: AtomicBool,
    pub(crate) auto_clipboard_sync: Arc<AtomicBool>,
    pub(crate) shutdown_flag: Arc<AtomicBool>,
}

impl BlinkClient {
    pub fn start(
        config: BlinkConfig,
        adapters: Arc<dyn PlatformAdapters>,
    ) -> BlinkResult<Arc<Self>> {
        let worker_threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 6))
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
            backup::cleanup_stale_restore_staging(&data_root);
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
        let updater = Arc::new(updater::UpdaterManager::new(
            config.data_dir.clone(),
            events_tx.clone(),
        ));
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
            backup_op_lock: Mutex::new(()),
            updater,
            lifecycle: RwLock::new(AppLifecycleState::Foreground),
            #[cfg(target_os = "ios")]
            ios_needs_transport_recovery: AtomicBool::new(false),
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

        if client.config.enable_lan_discovery {
            client.probe_known_devices();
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
    pub(crate) fn spawn_worker(&self, task: impl std::future::Future<Output = ()> + Send + 'static) {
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

}
