//! Signed `SelfCluster` membership & revocation roster sync.
//!
//! When device A and device C are both `SelfCluster` peers of device B (e.g. a phone), B vouches
//! for each of them via a domain-separated Ed25519-signed `ControlFrame::SelfClusterRoster`.
//! Removals persist HLC-ordered revocation tombstones (with ties broken in favor of revocation) so
//! stale rosters can never resurrect a removed device, while a subsequent manual pairing or
//! `SelfUpgrade` advances the HLC strictly past the tombstone and cleanly re-admits the device.

mod sync;


use crate::BlinkClient;
use blink_core::{
    DeviceId, DeviceInfo, HlcTimestamp, PlatformOs,
    SelfClusterRosterEntry, TrustLevel,
};
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

pub(super) const SELF_CLUSTER_ROSTER_DOMAIN: &[u8] = b"blinkim.self_cluster.roster.v1";
pub(super) const ROSTER_SYNC_COOLDOWN: Duration = Duration::from_secs(15);
pub(super) const MAX_ROSTER_NICKNAME_CHARS: usize = 64;
/// Minimal non-zero HLC used when synthesizing roster entries for pre-upgrade `SelfCluster` rows.
/// Because any real wall-clock revocation is vastly larger, an un-upgraded peer reconnecting after
/// a removal can never resurrect the removed device.
pub(super) const PRE_UPGRADE_BASELINE_HLC: HlcTimestamp = HlcTimestamp(1u64 << 16);

pub(super) fn write_len_prefixed_u16(buf: &mut Vec<u8>, bytes: &[u8]) {
    let clamped = &bytes[..bytes.len().min(u16::MAX as usize)];
    buf.extend_from_slice(&(clamped.len() as u16).to_le_bytes());
    buf.extend_from_slice(clamped);
}

pub(crate) fn self_cluster_roster_bytes(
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

pub(super) fn sanitize_roster_nickname(raw: &str, device_id: DeviceId) -> String {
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

pub(super) fn parse_roster_addr(last_ip: Option<&str>, port: u16) -> Option<SocketAddr> {
    if port == 0 {
        return None;
    }
    let ip: IpAddr = last_ip?.trim().parse().ok()?;
    Some(SocketAddr::new(ip, port))
}

pub(super) fn pinned_keys_conflict(
    existing: &DeviceInfo,
    ed25519_pub: &[u8; 32],
    x25519_pub: &[u8; 32],
) -> bool {
    (existing.ed25519_pub != [0u8; 32] && existing.ed25519_pub != *ed25519_pub)
        || (existing.x25519_pub != [0u8; 32] && existing.x25519_pub != *x25519_pub)
}

pub(super) fn make_revocation_tombstone(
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
    pub(crate) fn next_roster_hlc(&self, prev: Option<HlcTimestamp>) -> HlcTimestamp {
        match prev {
            Some(ts) => self.clock.receive(ts),
            None => self.clock.now(),
        }
    }

    pub(crate) fn device_display_name(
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

    pub(crate) fn should_trigger_roster_sync(&self, peer_id: DeviceId, force: bool) -> bool {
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

    pub(crate) fn live_peer_info(&self, device_id: DeviceId) -> Option<DeviceInfo> {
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

    pub(crate) fn record_local_self_cluster_join(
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

    pub(crate) fn record_local_self_cluster_revocation(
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

}
