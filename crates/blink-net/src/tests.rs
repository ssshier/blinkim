use super::*;
use crate::stream::bincode_decode_bounded;
use blink_core::{ConversationId, HlcTimestamp, MessageId, PlatformOs, TrustLevel};

#[tokio::test]
async fn quic_loopback_multiplexed_streams() {
    let (tx_a, _rx_a) = mpsc::unbounded_channel();
    let (tx_b, mut rx_b) = mpsc::unbounded_channel();

    let dev_a = DeviceInfo {
        device_id: DeviceId::from_ed25519_pub(&[1u8; 32]),
        nickname: "Node-A".into(),
        ed25519_pub: [1u8; 32],
        x25519_pub: [1u8; 32],
        trust_level: TrustLevel::SelfCluster,
        is_self: true,
        os: PlatformOs::Linux,
        last_ip: None,
        port: 0,
        last_seen_at: 0,
        online: true,
    };
    let dev_b = DeviceInfo {
        device_id: DeviceId::from_ed25519_pub(&[2u8; 32]),
        nickname: "Node-B".into(),
        ed25519_pub: [2u8; 32],
        x25519_pub: [2u8; 32],
        trust_level: TrustLevel::SelfCluster,
        is_self: true,
        os: PlatformOs::Linux,
        last_ip: None,
        port: 0,
        last_seen_at: 0,
        online: true,
    };

    let node_a = BlinkNetNode::start(0, dev_a.clone(), tx_a, false).unwrap();
    let node_b = BlinkNetNode::start(0, dev_b, tx_b, false).unwrap();
    let target_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    let env = EncryptedMessageEnvelope {
        msg_id: MessageId::new(),
        conv_id: ConversationId::new_group(),
        sender_id: dev_a.device_id,
        hlc_ts: HlcTimestamp::new(12345, 1),
        epoch: 1,
        nonce: [7u8; 24],
        ciphertext: b"encrypted-payload".to_vec(),
        signature: vec![9u8; 64],
    };
    node_a.send_message(target_b, &env).await.unwrap();

    let received = tokio::time::timeout(std::time::Duration::from_secs(3), rx_b.recv())
        .await
        .expect("timeout")
        .expect("channel closed");
    match received {
        NetInbound::Message { envelope, .. } => {
            assert_eq!(envelope.ciphertext, b"encrypted-payload");
            assert_eq!(envelope.msg_id, env.msg_id);
        }
        other => panic!("unexpected inbound: {other:?}"),
    }

    node_a.shutdown();
    node_b.shutdown();
}

#[tokio::test]
async fn bincode_bounded_and_split_channel_routing() {
    let req = BlobFrame::RequestChunk {
        requester_id: DeviceId::from_ed25519_pub(&[3u8; 32]),
        blake3_hash: [4u8; 32],
        chunk_index: 9,
        file_key: [5u8; 32],
    };
    let mut wire = bincode::serialize(&req).unwrap();
    wire.extend_from_slice(&[0xDE, 0xAD]); // trailing bytes remain allowed
    let decoded: BlobFrame = bincode_decode_bounded(&wire).unwrap();
    match decoded {
        BlobFrame::RequestChunk { chunk_index, .. } => assert_eq!(chunk_index, 9),
        other => panic!("unexpected frame: {other:?}"),
    }

    // Oversized Vec length header must be rejected before allocation.
    let huge_len: Vec<u8> = (u64::MAX).to_le_bytes().to_vec();
    assert!(bincode_decode_bounded::<Vec<u8>>(&huge_len).is_err());

    let (tx_a, _rx_a) = mpsc::unbounded_channel();
    let (ctrl_tx, mut ctrl_rx) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
    let (blob_tx, mut blob_rx) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
    let mk_dev = |b: u8, name: &str| DeviceInfo {
        device_id: DeviceId::from_ed25519_pub(&[b; 32]),
        nickname: name.into(),
        ed25519_pub: [b; 32],
        x25519_pub: [b; 32],
        trust_level: TrustLevel::SelfCluster,
        is_self: true,
        os: PlatformOs::Linux,
        last_ip: None,
        port: 0,
        last_seen_at: 0,
        online: true,
    };
    let node_a = BlinkNetNode::start(0, mk_dev(6, "Split-A"), tx_a, false).unwrap();
    let node_b =
        BlinkNetNode::start_split(0, mk_dev(7, "Split-B"), ctrl_tx, blob_tx, false).unwrap();
    let target_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    node_a.send_blob(target_b, &req).await.unwrap();
    let got_blob = tokio::time::timeout(std::time::Duration::from_secs(3), blob_rx.recv())
        .await
        .expect("blob timeout")
        .expect("blob closed");
    assert!(matches!(got_blob, NetInbound::Blob { .. }));
    assert!(ctrl_rx.try_recv().is_err());

    let env = EncryptedMessageEnvelope {
        msg_id: MessageId::new(),
        conv_id: ConversationId::new_group(),
        sender_id: DeviceId::from_ed25519_pub(&[6u8; 32]),
        hlc_ts: HlcTimestamp::new(42, 1),
        epoch: 0,
        nonce: [1u8; 24],
        ciphertext: b"ctrl".to_vec(),
        signature: vec![2u8; 64],
    };
    node_a.send_message(target_b, &env).await.unwrap();
    let got_ctrl = tokio::time::timeout(std::time::Duration::from_secs(3), ctrl_rx.recv())
        .await
        .expect("ctrl timeout")
        .expect("ctrl closed");
    assert!(matches!(got_ctrl, NetInbound::Message { .. }));

    node_a.shutdown();
    node_b.shutdown();
}

#[tokio::test]
async fn raw_chunk_roundtrip_and_short_header_rejection() {
    let (tx_a, _rx_a) = mpsc::unbounded_channel();
    let (ctrl_tx, mut ctrl_rx) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
    let (blob_tx, mut blob_rx) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
    let mk_dev = |b: u8, name: &str| DeviceInfo {
        device_id: DeviceId::from_ed25519_pub(&[b; 32]),
        nickname: name.into(),
        ed25519_pub: [b; 32],
        x25519_pub: [b; 32],
        trust_level: TrustLevel::SelfCluster,
        is_self: true,
        os: PlatformOs::Linux,
        last_ip: None,
        port: 0,
        last_seen_at: 0,
        online: true,
    };
    let node_a = BlinkNetNode::start(0, mk_dev(10, "Raw-A"), tx_a, false).unwrap();
    let node_b =
        BlinkNetNode::start_split(0, mk_dev(11, "Raw-B"), ctrl_tx, blob_tx, false).unwrap();
    let target_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    // Malformed short BlobChunkRaw frame must be dropped before body read.
    let mut bad = Vec::new();
    bad.push(StreamKind::BlobChunkRaw as u8);
    bad.extend_from_slice(&(10u32).to_be_bytes());
    bad.extend_from_slice(&[0u8; 10]);
    node_a.send_parts_with_retry(target_b, 0, &[&bad]).await.unwrap();

    let hash = [0xAB; 32];
    let nonce = [0xCD; 24];
    let payload = vec![0x42; 128 * 1024 + 16];
    node_a
        .send_raw_chunk(target_b, &hash, 3, 12, &nonce, &payload)
        .await
        .unwrap();

    let got = tokio::time::timeout(std::time::Duration::from_secs(3), blob_rx.recv())
        .await
        .expect("raw chunk timeout")
        .expect("blob closed");
    match got {
        NetInbound::Blob {
            frame:
                BlobFrame::ChunkData {
                    blake3_hash,
                    chunk_index,
                    total_chunks,
                    nonce: got_nonce,
                    ciphertext,
                },
            ..
        } => {
            assert_eq!(blake3_hash, hash);
            assert_eq!(chunk_index, 3);
            assert_eq!(total_chunks, 12);
            assert_eq!(got_nonce, nonce);
            assert_eq!(ciphertext, payload);
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    assert!(ctrl_rx.try_recv().is_err());

    node_a.shutdown();
    node_b.shutdown();
}

#[tokio::test]
async fn simultaneous_dial_preserves_verified_heartbeat_peer() {
    let mk_dev = |b: u8, name: &str| DeviceInfo {
        device_id: DeviceId::from_ed25519_pub(&[b; 32]),
        nickname: name.into(),
        ed25519_pub: [b; 32],
        x25519_pub: [b; 32],
        trust_level: TrustLevel::SelfCluster,
        is_self: true,
        os: PlatformOs::Linux,
        last_ip: None,
        port: 0,
        last_seen_at: 0,
        online: true,
    };
    let dev_a = mk_dev(21, "Sim-A");
    let dev_b = mk_dev(22, "Sim-B");
    let (tx_a, mut rx_a) = mpsc::unbounded_channel();
    let (tx_b, mut rx_b) = mpsc::unbounded_channel();
    let node_a = BlinkNetNode::start(0, dev_a.clone(), tx_a, false).unwrap();
    let node_b = BlinkNetNode::start(0, dev_b.clone(), tx_b, false).unwrap();
    let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_a.local_addr().port());
    let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    let hb_a = ControlFrame::Heartbeat {
        device_id: dev_a.device_id,
        nickname: dev_a.nickname.clone(),
        ed25519_pub: dev_a.ed25519_pub,
        x25519_pub: dev_a.x25519_pub,
        os: PlatformOs::Linux,
        listen_port: addr_a.port(),
        signature: vec![1u8; 64],
    };
    let hb_b = ControlFrame::Heartbeat {
        device_id: dev_b.device_id,
        nickname: dev_b.nickname.clone(),
        ed25519_pub: dev_b.ed25519_pub,
        x25519_pub: dev_b.x25519_pub,
        os: PlatformOs::Linux,
        listen_port: addr_b.port(),
        signature: vec![2u8; 64],
    };

    // Trigger simultaneous outbound QUIC handshakes in both directions.
    let (res_a, res_b) = tokio::join!(
        node_a.send_control(addr_b, &hb_a),
        node_b.send_control(addr_a, &hb_b),
    );
    res_a.unwrap();
    res_b.unwrap();

    // Both sides must receive the peer's heartbeat and converge on a verified route.
    let got_on_a = tokio::time::timeout(std::time::Duration::from_secs(3), rx_a.recv())
        .await
        .expect("node_a timeout")
        .expect("node_a closed");
    let got_on_b = tokio::time::timeout(std::time::Duration::from_secs(3), rx_b.recv())
        .await
        .expect("node_b timeout")
        .expect("node_b closed");
    assert!(matches!(got_on_a, NetInbound::Control { .. }));
    assert!(matches!(got_on_b, NetInbound::Control { .. }));

    assert!(node_a.register_heartbeat(dev_b.device_id, addr_b));
    assert!(node_b.register_heartbeat(dev_a.device_id, addr_a));
    // Give any in-flight duplicate accept/close tasks a moment to settle.
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    assert_eq!(node_a.connected_peer(addr_b), Some(dev_b.device_id));
    assert_eq!(node_b.connected_peer(addr_a), Some(dev_a.device_id));

    node_a.shutdown();
    node_b.shutdown();
}

#[tokio::test]
async fn recover_transport_rebinds_socket_and_restores_connectivity() {
    let mk_dev = |b: u8, name: &str| DeviceInfo {
        device_id: DeviceId::from_ed25519_pub(&[b; 32]),
        nickname: name.into(),
        ed25519_pub: [b; 32],
        x25519_pub: [b; 32],
        trust_level: TrustLevel::SelfCluster,
        is_self: true,
        os: PlatformOs::Ios,
        last_ip: None,
        port: 0,
        last_seen_at: 0,
        online: true,
    };
    let dev_a = mk_dev(31, "Rebind-A");
    let dev_b = mk_dev(32, "Rebind-B");
    let (tx_a, mut rx_a) = mpsc::unbounded_channel();
    let (tx_b, mut rx_b) = mpsc::unbounded_channel();
    let node_a = BlinkNetNode::start(0, dev_a.clone(), tx_a, false).unwrap();
    let node_b = BlinkNetNode::start(0, dev_b.clone(), tx_b, false).unwrap();
    let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    let mk_hb = |dev: &DeviceInfo, port: u16| ControlFrame::Heartbeat {
        device_id: dev.device_id,
        nickname: dev.nickname.clone(),
        ed25519_pub: dev.ed25519_pub,
        x25519_pub: dev.x25519_pub,
        os: dev.os,
        listen_port: port,
        signature: vec![7u8; 64],
    };

    // Establish initial connection and verified route.
    let old_port_a = node_a.local_addr().port();
    node_a
        .send_control(addr_b, &mk_hb(&dev_a, old_port_a))
        .await
        .unwrap();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), rx_b.recv())
        .await
        .expect("initial b timeout")
        .expect("b closed");
    assert!(node_a.register_heartbeat(dev_b.device_id, addr_b));
    assert_eq!(node_a.connected_peer(addr_b), Some(dev_b.device_id));

    // Recover transport: evicts old connection and rebinds to a fresh UDP socket.
    let new_addr_a = node_a.recover_transport().unwrap();
    assert_eq!(node_a.local_addr(), new_addr_a);
    assert_ne!(new_addr_a.port(), 0);
    assert_eq!(node_a.connected_peer(addr_b), None);

    // Outbound traffic from node_a to node_b succeeds on the new socket.
    node_a
        .send_control(addr_b, &mk_hb(&dev_a, new_addr_a.port()))
        .await
        .unwrap();
    let got_b = tokio::time::timeout(std::time::Duration::from_secs(3), rx_b.recv())
        .await
        .expect("post-rebind b timeout")
        .expect("b closed");
    match got_b {
        NetInbound::Control {
            frame: ControlFrame::Heartbeat { listen_port, .. },
            ..
        } => assert_eq!(listen_port, new_addr_a.port()),
        other => panic!("unexpected inbound on b: {other:?}"),
    }

    // Inbound traffic from node_b to node_a's newly rebound port also succeeds.
    let target_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), new_addr_a.port());
    node_b
        .send_control(target_a, &mk_hb(&dev_b, addr_b.port()))
        .await
        .unwrap();
    let got_a = tokio::time::timeout(std::time::Duration::from_secs(3), rx_a.recv())
        .await
        .expect("post-rebind a timeout")
        .expect("a closed");
    assert!(matches!(got_a, NetInbound::Control { .. }));

    node_a.shutdown();
    node_b.shutdown();
}
