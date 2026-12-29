mod chat_frames;
mod pairing_frames;

use crate::signing::device_ui_changed;
use crate::BlinkClient;
use blink_core::{BlinkEvent, ControlFrame};
use blink_net::NetInbound;
use std::net::SocketAddr;
use std::sync::Arc;

impl BlinkClient {
    pub(crate) async fn handle_net_inbound(self: &Arc<Self>, inbound: NetInbound) {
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
            NetInbound::NetworkChanged => {
                self.on_network_changed();
            }
            NetInbound::Control { peer_addr, frame } => match frame {
                ControlFrame::PairingInit { .. }
                | ControlFrame::PairingResponse { .. }
                | ControlFrame::PairingStart { .. }
                | ControlFrame::PairingProof { .. }
                | ControlFrame::PairingFinish { .. }
                | ControlFrame::SelfUpgradeRequest { .. }
                | ControlFrame::SelfUpgradeResponse { .. } => {
                    self.handle_pairing_frame(peer_addr, frame).await;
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
                other => {
                    self.handle_chat_control_frame(peer_addr, other).await;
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
