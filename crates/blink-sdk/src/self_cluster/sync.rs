use super::{
    make_revocation_tombstone, parse_roster_addr, pinned_keys_conflict,
    sanitize_roster_nickname, self_cluster_roster_bytes,
    PRE_UPGRADE_BASELINE_HLC,
};
use crate::BlinkClient;
use blink_core::{
    BlinkEvent, ControlFrame, DeviceId, DeviceInfo, MemberRole, PlatformOs,
    SelfClusterRosterEntry, TrustLevel, MAX_SELF_CLUSTER_ROSTER_ENTRIES,
};
use blink_crypto::DeviceIdentity;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::net::SocketAddr;

impl BlinkClient {
    fn build_self_cluster_roster_snapshot(
        &self,
        exclude_peer: Option<DeviceId>,
    ) -> Vec<SelfClusterRosterEntry> {
        let self_id = self.self_device_id();
        let mut map: HashMap<DeviceId, SelfClusterRosterEntry> = self
            .store
            .list_self_cluster_roster()
            .unwrap_or_default()
            .into_iter()
            .map(|e| (e.device_id, e))
            .collect();

        for peer in self.self_cluster_peers() {
            if peer.device_id == self_id
                || DeviceId::from_ed25519_pub(&peer.ed25519_pub) != peer.device_id
            {
                continue;
            }
            let resolved = self.resolve_peer_socket_addr(&peer);
            let last_ip = resolved
                .map(|a| a.ip().to_string())
                .or_else(|| peer.last_ip.clone());
            let port = resolved.map(|a| a.port()).unwrap_or(peer.port);
            let hint = parse_roster_addr(last_ip.as_deref(), port);
            let nickname = sanitize_roster_nickname(&peer.nickname, peer.device_id);
            match map.get_mut(&peer.device_id) {
                Some(entry) if !entry.revoked => {
                    entry.nickname = nickname;
                    entry.ed25519_pub = peer.ed25519_pub;
                    entry.x25519_pub = peer.x25519_pub;
                    entry.os = peer.os;
                    entry.last_ip = hint.map(|a| a.ip().to_string());
                    entry.port = hint.map(|a| a.port()).unwrap_or(0);
                }
                Some(_) => {
                    // Existing revocation tombstone takes precedence over any stale device row.
                }
                None => {
                    map.insert(
                        peer.device_id,
                        SelfClusterRosterEntry {
                            device_id: peer.device_id,
                            nickname,
                            ed25519_pub: peer.ed25519_pub,
                            x25519_pub: peer.x25519_pub,
                            os: peer.os,
                            last_ip: hint.map(|a| a.ip().to_string()),
                            port: hint.map(|a| a.port()).unwrap_or(0),
                            updated_hlc: PRE_UPGRADE_BASELINE_HLC,
                            revoked: false,
                            actor_device_id: self_id,
                        },
                    );
                }
            }
        }

        let mut list: Vec<SelfClusterRosterEntry> = map
            .into_values()
            .filter(|e| e.device_id != self_id && Some(e.device_id) != exclude_peer)
            .collect();
        list.sort_by_key(|e| (Reverse(e.updated_hlc), e.device_id));
        list.truncate(MAX_SELF_CLUSTER_ROSTER_ENTRIES);
        list
    }

    fn send_roster_frame(
        &self,
        peer_id: DeviceId,
        addr: SocketAddr,
        want_reply: bool,
        entries: Vec<SelfClusterRosterEntry>,
    ) {
        let self_id = self.self_device_id();
        let sig_bytes = self_cluster_roster_bytes(self_id, peer_id, want_reply, &entries);
        let frame = ControlFrame::SelfClusterRoster {
            from_device: self_id,
            to_device: peer_id,
            want_reply,
            entries,
            signature: self.identity.sign(&sig_bytes).to_vec(),
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &frame).await;
        });
    }

    pub(crate) fn send_self_cluster_roster_to_peer(
        &self,
        peer_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
        want_reply: bool,
        force: bool,
    ) {
        let self_id = self.self_device_id();
        if peer_id == self_id || !self.should_trigger_roster_sync(peer_id, force) {
            return;
        }
        let addr = self.net.peer_addr(peer_id).or(fallback_addr).or_else(|| {
            let peer = self.store.get_device(peer_id).ok().flatten()?;
            self.resolve_peer_socket_addr(&peer)
        });
        let Some(addr) = addr else {
            return;
        };
        let entries = self.build_self_cluster_roster_snapshot(Some(peer_id));
        if entries.is_empty() && !want_reply {
            return;
        }
        self.send_roster_frame(peer_id, addr, want_reply, entries);
    }

    pub(crate) fn broadcast_self_cluster_entries(
        &self,
        entries: Vec<SelfClusterRosterEntry>,
        exclude_peer: Option<DeviceId>,
        explicit_peers: Option<Vec<DeviceInfo>>,
    ) {
        if entries.is_empty() {
            return;
        }
        let peers = explicit_peers.unwrap_or_else(|| self.self_cluster_peers());
        for peer in peers {
            if Some(peer.device_id) == exclude_peer {
                continue;
            }
            let Some(addr) = self.resolve_peer_socket_addr(&peer) else {
                continue;
            };
            let mut filtered: Vec<SelfClusterRosterEntry> = entries
                .iter()
                .filter(|e| e.device_id != peer.device_id)
                .cloned()
                .collect();
            if filtered.is_empty() {
                continue;
            }
            filtered.sort_by_key(|e| (Reverse(e.updated_hlc), e.device_id));
            filtered.truncate(MAX_SELF_CLUSTER_ROSTER_ENTRIES);
            self.send_roster_frame(peer.device_id, addr, false, filtered);
        }
    }

    pub(crate) async fn handle_self_cluster_roster(
        &self,
        peer_addr: SocketAddr,
        from_device: DeviceId,
        to_device: DeviceId,
        want_reply: bool,
        entries: Vec<SelfClusterRosterEntry>,
        signature: Vec<u8>,
    ) {
        if entries.len() > MAX_SELF_CLUSTER_ROSTER_ENTRIES {
            return;
        }
        let Some(sender) = self.verify_self_cluster_sender(from_device, to_device) else {
            return;
        };
        let sig_bytes = self_cluster_roster_bytes(from_device, to_device, want_reply, &entries);
        if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err() {
            return;
        }

        let self_id = self.self_device_id();
        let via_device_name = self.device_display_name(from_device, Some(&sender.nickname));
        let mut changed_for_gossip: Vec<SelfClusterRosterEntry> = Vec::new();
        let mut need_reply_for_newer_local = want_reply;

        for entry in entries {
            if entry.device_id == self_id || entry.device_id == from_device {
                continue;
            }

            if entry.revoked {
                let existing_dev = self.store.get_device(entry.device_id).ok().flatten();
                let was_self = existing_dev
                    .as_ref()
                    .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster);
                let device_name = self.device_display_name(
                    entry.device_id,
                    existing_dev.as_ref().map(|d| d.nickname.as_str()),
                );
                let tombstone = make_revocation_tombstone(
                    entry.device_id,
                    entry.updated_hlc,
                    entry.actor_device_id,
                );
                let changed = self
                    .store
                    .upsert_self_cluster_roster_entry(&tombstone)
                    .unwrap_or(false);
                if !changed {
                    continue;
                }
                let _ = self.clock.receive(tombstone.updated_hlc);
                changed_for_gossip.push(tombstone);

                if was_self {
                    self.pending_pairings.lock().remove(&entry.device_id);
                    self.pending_self_upgrades.lock().remove(&entry.device_id);
                    self.discovered.write().remove(&entry.device_id);
                    let _ = self
                        .store
                        .remove_conversation_member(self.self_conversation_id(), entry.device_id);
                    let _ = self.store.delete_device(entry.device_id);
                    let _ = self
                        .events_tx
                        .send(BlinkEvent::DeviceRemoved(entry.device_id));
                    let _ = self.events_tx.send(BlinkEvent::SelfClusterMemberRevoked {
                        device_id: entry.device_id,
                        device_name,
                        via_device_id: from_device,
                        via_device_name: via_device_name.clone(),
                    });
                }
                continue;
            }

            if entry.ed25519_pub == [0u8; 32]
                || entry.x25519_pub == [0u8; 32]
                || DeviceId::from_ed25519_pub(&entry.ed25519_pub) != entry.device_id
            {
                continue;
            }

            let existing_dev = self.store.get_device(entry.device_id).ok().flatten();
            if existing_dev
                .as_ref()
                .is_some_and(|d| pinned_keys_conflict(d, &entry.ed25519_pub, &entry.x25519_pub))
            {
                continue;
            }
            let live_dev = self.discovered.read().get(&entry.device_id).cloned();
            if live_dev
                .as_ref()
                .is_some_and(|d| pinned_keys_conflict(d, &entry.ed25519_pub, &entry.x25519_pub))
            {
                continue;
            }

            let nickname = sanitize_roster_nickname(&entry.nickname, entry.device_id);
            let hint_addr = parse_roster_addr(entry.last_ip.as_deref(), entry.port);
            let normalized = SelfClusterRosterEntry {
                device_id: entry.device_id,
                nickname: nickname.clone(),
                ed25519_pub: entry.ed25519_pub,
                x25519_pub: entry.x25519_pub,
                os: entry.os,
                last_ip: hint_addr.map(|a| a.ip().to_string()),
                port: hint_addr.map(|a| a.port()).unwrap_or(0),
                updated_hlc: entry.updated_hlc,
                revoked: false,
                actor_device_id: entry.actor_device_id,
            };

            let changed = self
                .store
                .upsert_self_cluster_roster_entry(&normalized)
                .unwrap_or(false);
            let was_self = existing_dev
                .as_ref()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster);
            let was_online = live_dev.as_ref().is_some_and(|d| d.online);

            if !changed {
                let stored_revoked = self
                    .store
                    .get_self_cluster_roster_entry(entry.device_id)
                    .ok()
                    .flatten()
                    .is_some_and(|cur| cur.revoked);
                if stored_revoked {
                    need_reply_for_newer_local = true;
                } else if was_self {
                    self.probe_self_cluster_hint(entry.device_id, hint_addr, existing_dev.as_ref());
                }
                continue;
            }
            let _ = self.clock.receive(normalized.updated_hlc);

            self.pending_pairings.lock().remove(&entry.device_id);
            self.pending_self_upgrades.lock().remove(&entry.device_id);

            if was_self {
                let _ = self
                    .store
                    .set_device_trust(entry.device_id, TrustLevel::SelfCluster);
            } else {
                let merged_nickname = existing_dev
                    .as_ref()
                    .map(|d| d.nickname.as_str())
                    .filter(|n| !n.trim().is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| nickname.clone());
                let merged_os = existing_dev
                    .as_ref()
                    .map(|d| d.os)
                    .filter(|os| *os != PlatformOs::Unknown)
                    .unwrap_or(entry.os);
                let existing_addr = existing_dev
                    .as_ref()
                    .and_then(|d| parse_roster_addr(d.last_ip.as_deref(), d.port));
                let chosen_addr = existing_addr.or(hint_addr);
                let last_seen_at = existing_dev.as_ref().map(|d| d.last_seen_at).unwrap_or(0);
                let dev = DeviceInfo {
                    device_id: entry.device_id,
                    nickname: merged_nickname,
                    ed25519_pub: entry.ed25519_pub,
                    x25519_pub: entry.x25519_pub,
                    trust_level: TrustLevel::SelfCluster,
                    is_self: false,
                    os: merged_os,
                    last_ip: chosen_addr.map(|a| a.ip().to_string()),
                    port: chosen_addr.map(|a| a.port()).unwrap_or(0),
                    last_seen_at,
                    online: was_online,
                };
                if self.store.upsert_device(&dev).is_err() {
                    continue;
                }
                let _ = self.store.add_conversation_member(
                    self.self_conversation_id(),
                    entry.device_id,
                    MemberRole::Member,
                    1,
                );
            }
            if let Some(dev) = self.discovered.write().get_mut(&entry.device_id) {
                dev.trust_level = TrustLevel::SelfCluster;
            }

            changed_for_gossip.push(normalized);

            if !was_self {
                let device_name = self.device_display_name(entry.device_id, Some(&nickname));
                let _ = self.events_tx.send(BlinkEvent::SelfClusterAutoLinked {
                    device_id: entry.device_id,
                    device_name,
                    via_device_id: from_device,
                    via_device_name: via_device_name.clone(),
                });
                if was_online {
                    self.request_totp_sync(entry.device_id, None, true);
                } else {
                    self.probe_self_cluster_hint(entry.device_id, hint_addr, None);
                }
            } else if !was_online {
                self.probe_self_cluster_hint(entry.device_id, hint_addr, existing_dev.as_ref());
            }
        }

        if !changed_for_gossip.is_empty() {
            self.broadcast_self_cluster_entries(changed_for_gossip, Some(from_device), None);
        }
        if need_reply_for_newer_local {
            self.send_self_cluster_roster_to_peer(from_device, Some(peer_addr), false, true);
        }
    }

    fn probe_self_cluster_hint(
        &self,
        device_id: DeviceId,
        hint_addr: Option<SocketAddr>,
        existing_dev: Option<&DeviceInfo>,
    ) {
        let Some(addr) = hint_addr else {
            return;
        };
        let is_connected = self
            .net
            .peer_addr(device_id)
            .is_some_and(|a| self.net.connected_peer(a) == Some(device_id));
        if is_connected {
            return;
        }
        self.net.register_peer_addr(device_id, addr);
        if let Some(dev) = existing_dev {
            let current = parse_roster_addr(dev.last_ip.as_deref(), dev.port);
            if current != Some(addr) {
                let mut updated = dev.clone();
                updated.last_ip = Some(addr.ip().to_string());
                updated.port = addr.port();
                let _ = self.store.upsert_device(&updated);
            }
        }
        let hb = self.build_heartbeat();
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &hb).await;
        });
    }
}
