//! Signed `SelfCluster` membership & revocation roster sync.
//!
//! When device A and device C are both `SelfCluster` peers of device B (e.g. a phone), B vouches
//! for each of them via a domain-separated Ed25519-signed `ControlFrame::SelfClusterRoster`.
//! Removals persist HLC-ordered revocation tombstones (with ties broken in favor of revocation) so
//! stale rosters can never resurrect a removed device, while a subsequent manual pairing or
//! `SelfUpgrade` advances the HLC strictly past the tombstone and cleanly re-admits the device.

use super::BlinkClient;
use blink_core::{
    BlinkEvent, ControlFrame, DeviceId, DeviceInfo, HlcTimestamp, MemberRole, PlatformOs,
    SelfClusterRosterEntry, TrustLevel, MAX_SELF_CLUSTER_ROSTER_ENTRIES,
};
use blink_crypto::DeviceIdentity;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

const SELF_CLUSTER_ROSTER_DOMAIN: &[u8] = b"blinkim.self_cluster.roster.v1";
const ROSTER_SYNC_COOLDOWN: Duration = Duration::from_secs(15);
const MAX_ROSTER_NICKNAME_CHARS: usize = 64;
/// Minimal non-zero HLC used when synthesizing roster entries for pre-upgrade `SelfCluster` rows.
/// Because any real wall-clock revocation is vastly larger, an un-upgraded peer reconnecting after
/// a removal can never resurrect the removed device.
const PRE_UPGRADE_BASELINE_HLC: HlcTimestamp = HlcTimestamp(1u64 << 16);

fn write_len_prefixed_u16(buf: &mut Vec<u8>, bytes: &[u8]) {
    let clamped = &bytes[..bytes.len().min(u16::MAX as usize)];
    buf.extend_from_slice(&(clamped.len() as u16).to_le_bytes());
    buf.extend_from_slice(clamped);
}

pub(super) fn self_cluster_roster_bytes(
    from: DeviceId,
    to: DeviceId,
    want_reply: bool,
    entries: &[SelfClusterRosterEntry],
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(
        SELF_CLUSTER_ROSTER_DOMAIN.len() + 32 + 32 + 1 + 4 + entries.len() * 160,
    );
    buf.extend_from_slice(SELF_CLUSTER_ROSTER_DOMAIN);
    buf.extend_from_slice(from.as_bytes());
    buf.extend_from_slice(to.as_bytes());
    buf.push(u8::from(want_reply));
    buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for entry in entries {
        buf.extend_from_slice(entry.device_id.as_bytes());
        buf.extend_from_slice(&entry.ed25519_pub);
        buf.extend_from_slice(&entry.x25519_pub);
        write_len_prefixed_u16(&mut buf, entry.os.as_str().as_bytes());
        write_len_prefixed_u16(&mut buf, entry.nickname.as_bytes());
        match &entry.last_ip {
            Some(ip) => {
                buf.push(1);
                write_len_prefixed_u16(&mut buf, ip.as_bytes());
            }
            None => buf.push(0),
        }
        buf.extend_from_slice(&entry.port.to_le_bytes());
        buf.extend_from_slice(&entry.updated_hlc.as_u64().to_le_bytes());
        buf.push(u8::from(entry.revoked));
        buf.extend_from_slice(entry.actor_device_id.as_bytes());
    }
    buf
}

fn sanitize_roster_nickname(raw: &str, device_id: DeviceId) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let trimmed: String = cleaned.chars().take(MAX_ROSTER_NICKNAME_CHARS).collect();
    if trimmed.is_empty() {
        device_id.short_fingerprint()
    } else {
        trimmed
    }
}

fn parse_roster_addr(last_ip: Option<&str>, port: u16) -> Option<SocketAddr> {
    if port == 0 {
        return None;
    }
    let ip: IpAddr = last_ip?.trim().parse().ok()?;
    Some(SocketAddr::new(ip, port))
}

fn pinned_keys_conflict(
    existing: &DeviceInfo,
    ed25519_pub: &[u8; 32],
    x25519_pub: &[u8; 32],
) -> bool {
    (existing.ed25519_pub != [0u8; 32] && existing.ed25519_pub != *ed25519_pub)
        || (existing.x25519_pub != [0u8; 32] && existing.x25519_pub != *x25519_pub)
}

fn make_revocation_tombstone(
    device_id: DeviceId,
    updated_hlc: HlcTimestamp,
    actor_device_id: DeviceId,
) -> SelfClusterRosterEntry {
    SelfClusterRosterEntry {
        device_id,
        nickname: String::new(),
        ed25519_pub: [0u8; 32],
        x25519_pub: [0u8; 32],
        os: PlatformOs::Unknown,
        last_ip: None,
        port: 0,
        updated_hlc,
        revoked: true,
        actor_device_id,
    }
}

impl BlinkClient {
    fn next_roster_hlc(&self, prev: Option<HlcTimestamp>) -> HlcTimestamp {
        match prev {
            Some(ts) => self.clock.receive(ts),
            None => self.clock.now(),
        }
    }

    pub(super) fn device_display_name(
        &self,
        device_id: DeviceId,
        fallback_nick: Option<&str>,
    ) -> String {
        if let Ok(Some(name)) = self.store.device_name_override(device_id) {
            if !name.trim().is_empty() {
                return name;
            }
        }
        if let Some(dev) = self.discovered.read().get(&device_id) {
            if !dev.nickname.trim().is_empty() {
                return dev.nickname.clone();
            }
        }
        if let Ok(Some(dev)) = self.store.get_device(device_id) {
            if !dev.nickname.trim().is_empty() {
                return dev.nickname;
            }
        }
        if let Some(nick) = fallback_nick {
            if !nick.trim().is_empty() {
                return nick.trim().to_string();
            }
        }
        device_id.short_fingerprint()
    }

    fn should_trigger_roster_sync(&self, peer_id: DeviceId, force: bool) -> bool {
        let now = Instant::now();
        let mut map = self.roster_sync_cooldown.lock();
        if !force
            && map
                .get(&peer_id)
                .is_some_and(|last| now.duration_since(*last) < ROSTER_SYNC_COOLDOWN)
        {
            return false;
        }
        map.insert(peer_id, now);
        if map.len() > 128 {
            map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(300));
        }
        true
    }

    fn live_peer_info(&self, device_id: DeviceId) -> Option<DeviceInfo> {
        let mut dev = self
            .store
            .get_device(device_id)
            .ok()
            .flatten()
            .or_else(|| self.discovered.read().get(&device_id).cloned())?;
        if let Some(live) = self.discovered.read().get(&device_id) {
            if !live.nickname.trim().is_empty() {
                dev.nickname = live.nickname.clone();
            }
            if live.os != PlatformOs::Unknown {
                dev.os = live.os;
            }
            if live.last_ip.is_some() {
                dev.last_ip = live.last_ip.clone();
            }
            if live.port > 0 {
                dev.port = live.port;
            }
            dev.online = live.online;
        }
        if let Some(addr) = self.net.peer_addr(device_id) {
            dev.last_ip = Some(addr.ip().to_string());
            dev.port = addr.port();
        }
        Some(dev)
    }

    pub(super) fn record_local_self_cluster_join(
        &self,
        device_id: DeviceId,
    ) -> Option<SelfClusterRosterEntry> {
        let self_id = self.self_device_id();
        if device_id == self_id {
            return None;
        }
        let dev = self.live_peer_info(device_id)?;
        if dev.ed25519_pub == [0u8; 32]
            || dev.x25519_pub == [0u8; 32]
            || DeviceId::from_ed25519_pub(&dev.ed25519_pub) != device_id
        {
            return None;
        }
        let prev_hlc = self
            .store
            .get_self_cluster_roster_entry(device_id)
            .ok()
            .flatten()
            .map(|e| e.updated_hlc);
        let hint = parse_roster_addr(dev.last_ip.as_deref(), dev.port);
        let entry = SelfClusterRosterEntry {
            device_id,
            nickname: sanitize_roster_nickname(&dev.nickname, device_id),
            ed25519_pub: dev.ed25519_pub,
            x25519_pub: dev.x25519_pub,
            os: dev.os,
            last_ip: hint.map(|a| a.ip().to_string()),
            port: hint.map(|a| a.port()).unwrap_or(0),
            updated_hlc: self.next_roster_hlc(prev_hlc),
            revoked: false,
            actor_device_id: self_id,
        };
        if self.store.upsert_self_cluster_roster_entry(&entry).is_ok() {
            Some(entry)
        } else {
            None
        }
    }

    pub(super) fn record_local_self_cluster_revocation(
        &self,
        device_id: DeviceId,
    ) -> Option<(SelfClusterRosterEntry, Vec<DeviceInfo>)> {
        let self_id = self.self_device_id();
        if device_id == self_id {
            return None;
        }
        let was_self = self
            .store
            .get_device(device_id)
            .ok()
            .flatten()
            .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster);
        let prev = self
            .store
            .get_self_cluster_roster_entry(device_id)
            .ok()
            .flatten();
        if !was_self && !prev.as_ref().is_some_and(|e| !e.revoked) {
            return None;
        }
        let remaining_peers: Vec<DeviceInfo> = self
            .self_cluster_peers()
            .into_iter()
            .filter(|d| d.device_id != device_id)
            .collect();
        let tombstone = make_revocation_tombstone(
            device_id,
            self.next_roster_hlc(prev.map(|e| e.updated_hlc)),
            self_id,
        );
        if self
            .store
            .upsert_self_cluster_roster_entry(&tombstone)
            .is_ok()
        {
            Some((tombstone, remaining_peers))
        } else {
            None
        }
    }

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

    pub(super) fn send_self_cluster_roster_to_peer(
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

    pub(super) fn broadcast_self_cluster_entries(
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

    pub(super) async fn handle_self_cluster_roster(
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
            if !changed {
                // If the sender pushed a stale active entry for a device we revoked, reply with
                // our snapshot so the sender immediately learns the revocation tombstone.
                if self
                    .store
                    .get_self_cluster_roster_entry(entry.device_id)
                    .ok()
                    .flatten()
                    .is_some_and(|cur| cur.revoked)
                {
                    need_reply_for_newer_local = true;
                }
                continue;
            }
            let _ = self.clock.receive(normalized.updated_hlc);

            let was_self = existing_dev
                .as_ref()
                .is_some_and(|d| d.trust_level == TrustLevel::SelfCluster);
            let was_online = live_dev.as_ref().is_some_and(|d| d.online);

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
                } else if let Some(addr) = hint_addr {
                    if self.net.peer_addr(entry.device_id).is_none() {
                        self.net.register_peer_addr(entry.device_id, addr);
                    }
                    let hb = self.build_heartbeat();
                    let net = self.net.clone();
                    self.runtime.spawn(async move {
                        let _ = net.send_control(addr, &hb).await;
                    });
                }
            }
        }

        if !changed_for_gossip.is_empty() {
            self.broadcast_self_cluster_entries(changed_for_gossip, Some(from_device), None);
        }
        if need_reply_for_newer_local {
            self.send_self_cluster_roster_to_peer(from_device, Some(peer_addr), false, true);
        }
    }
}
