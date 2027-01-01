use crate::BlinkEventListener;
use tokio::sync::broadcast;
use crate::signing::{device_ui_changed, heartbeat_signing_bytes, PEER_TIMEOUT_MS};
use crate::{BlinkClient, DEVICE_LAST_SEEN_PERSIST_INTERVAL_MS};
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, BlobRecord, ClipboardItemRecord,
    ControlFrame, ConversationId, ConversationSummary, DeviceId, DeviceInfo, HlcTimestamp,
    MessageView, PlatformOs, SearchHit, TrustLevel,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::net::SocketAddr;
use std::path::PathBuf;

impl BlinkClient {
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

    pub fn on_app_lifecycle(&self, state: blink_core::AppLifecycleState) {
        *self.lifecycle.write() = state;
        #[cfg(target_os = "ios")]
        match state {
            blink_core::AppLifecycleState::Suspended => {
                self.ios_needs_transport_recovery
                    .store(true, Ordering::Release);
            }
            blink_core::AppLifecycleState::Foreground => {
                if self
                    .ios_needs_transport_recovery
                    .swap(false, Ordering::AcqRel)
                {
                    self.recover_ios_transport_and_probe();
                }
            }
            blink_core::AppLifecycleState::Background => {}
        }
    }

    pub fn on_network_changed(&self) {
        #[cfg(target_os = "ios")]
        self.recover_ios_transport_and_probe();
        #[cfg(not(target_os = "ios"))]
        self.probe_known_devices();
    }

    #[cfg(target_os = "ios")]
    fn recover_ios_transport_and_probe(&self) {
        if self.shutdown_flag.load(Ordering::Relaxed)
            || *self.lifecycle.read() == blink_core::AppLifecycleState::Suspended
        {
            return;
        }
        let _guard = self.runtime.enter();
        match self.net.recover_transport() {
            Ok(new_addr) => {
                tracing::info!(
                    port = new_addr.port(),
                    "ios QUIC transport rebound after resume/refresh"
                );
            }
            Err(err) => {
                tracing::warn!(error = %err, "ios QUIC transport recovery failed");
            }
        }
        self.probe_known_devices();
    }

    pub(crate) fn collect_known_probe_addrs(&self) -> Vec<SocketAddr> {
        const MAX_PROBE_PEERS: usize = 32;
        let mut seen = HashSet::new();
        let mut addrs = Vec::new();
        let mut push_addr = |addr: SocketAddr| {
            let valid_v4 = matches!(
                addr.ip(),
                std::net::IpAddr::V4(v4)
                    if !v4.is_unspecified()
                        && !v4.is_link_local()
                        && !v4.is_multicast()
                        && !v4.is_broadcast()
                        && !matches!(v4.octets(), [198, 18 | 19, _, _])
            );
            if valid_v4 && addr.port() > 0 && seen.insert(addr) && addrs.len() < MAX_PROBE_PEERS {
                addrs.push(addr);
            }
        };

        for id in self.discovered.read().keys() {
            if let Some(addr) = self.net.peer_addr(*id) {
                push_addr(addr);
            }
        }
        if let Ok(mut stored) = self.store.list_devices() {
            stored.sort_by(|a, b| {
                (b.trust_level != TrustLevel::Unverified)
                    .cmp(&(a.trust_level != TrustLevel::Unverified))
                    .then_with(|| b.last_seen_at.cmp(&a.last_seen_at))
            });
            for dev in stored {
                if dev.is_self || dev.port == 0 {
                    continue;
                }
                if dev.trust_level == TrustLevel::Unverified && dev.last_seen_at == 0 {
                    continue;
                }
                if let Some(ip) = dev.last_ip.as_deref().and_then(|s| s.parse().ok()) {
                    push_addr(SocketAddr::new(ip, dev.port));
                }
            }
        }
        addrs
    }

    /// Concurrently probe known/paired devices at their last known `IP:Port` via signed QUIC
    /// heartbeat so startup and network transitions recover even when multicast/broadcast is blocked.
    pub fn probe_known_devices(&self) {
        if self.shutdown_flag.load(Ordering::Relaxed)
            || *self.lifecycle.read() == blink_core::AppLifecycleState::Suspended
        {
            return;
        }
        let addrs = self.collect_known_probe_addrs();
        if addrs.is_empty() {
            return;
        }
        let hb = self.build_heartbeat();
        for addr in addrs {
            let net = self.net.clone();
            let hb = hb.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &hb).await;
            });
        }
    }

    pub(crate) fn build_heartbeat(&self) -> ControlFrame {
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

    pub(crate) fn expire_peers(&self, now: u64) {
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
            drop(self.runtime.spawn_blocking(f));
        }
    }

    pub fn list_blobs(&self, limit: u32) -> BlinkResult<Vec<BlobRecord>> {
        self.store.list_blobs(limit)
    }

    /// Cache an outbound file into `<data_dir>/blobs/<blake3_hex>` (hard-link first, copy fallback)
    /// so peers can still pull chunks even if the user later moves or deletes the original file.
    pub(crate) fn effective_blobs_dir(&self) -> PathBuf {
        if self.config.data_dir == ":memory:" {
            std::env::temp_dir()
                .join("blinkim-mem-blobs")
                .join(self.self_fingerprint())
        } else {
            self.blobs_dir()
        }
    }

    pub(crate) fn cache_local_blob(&self, src_path: &std::path::Path, blake3_hash: &[u8; 32]) -> (PathBuf, bool) {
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

    pub(crate) fn cache_clipboard_bytes(&self, blake3_hash: &[u8; 32], bytes: &[u8]) -> BlinkResult<PathBuf> {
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


    pub(crate) fn persist_device_if_needed(&self, previous: Option<&DeviceInfo>, dev: &DeviceInfo) {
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

}
