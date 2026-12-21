mod self_upgrade;

use crate::signing::{pairing_proof, ActiveQrPairing, PairingPhase, PendingPairing};
use crate::BlinkClient;
use blink_core::{
    BlinkError, BlinkEvent, BlinkResult, ControlFrame, DeviceId, PairingQrPayload,
};
use blink_crypto::{generate_pairing_pin, Spake2PairingSession};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

impl BlinkClient {
    pub(crate) fn begin_pairing(&self, device_id: DeviceId, phase: PairingPhase) {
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

    pub(crate) fn send_pairing_frame(&self, device_id: DeviceId, addr: SocketAddr, frame: ControlFrame) {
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

    pub(crate) fn select_best_lan_ip(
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

    /// Returns the best reachable LAN IPv4 address (skipping VPN/virtual adapters).
    pub fn preferred_lan_ip(&self) -> std::net::IpAddr {
        self.detect_local_lan_ip()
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

}
