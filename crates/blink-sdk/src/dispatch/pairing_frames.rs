use crate::signing::{
    pairing_proof, self_upgrade_req_bytes, self_upgrade_resp_bytes, PairingPhase, PendingPairing,
};
use crate::BlinkClient;
use blink_core::{BlinkEvent, ControlFrame, TrustLevel};
use blink_crypto::{DeviceIdentity, Spake2PairingSession};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

impl BlinkClient {
    pub(super) async fn handle_pairing_frame(
        self: &Arc<Self>,
        peer_addr: SocketAddr,
        frame: ControlFrame,
    ) {
        match frame {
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
            _ => {}
        }
    }
}
