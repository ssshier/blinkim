//! Layer 3: Loopback QUIC transport benchmarks.

use blink_core::{
    BlobFrame, ControlFrame, ConversationId, DeviceInfo, TrustLevel, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::DeviceIdentity;
use blink_net::{BlinkNetNode, NetInbound, BLOB_CHANNEL_CAPACITY, CONTROL_CHANNEL_CAPACITY};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Semaphore};

use crate::harness::{
    device_info_from_identity, make_deterministic_bytes, print_row, summarize, BenchResult, Cli,
};

async fn start_net_pair() -> (
    Arc<BlinkNetNode>,
    Arc<BlinkNetNode>,
    DeviceInfo,
    SocketAddr,
    mpsc::Receiver<NetInbound>,
    mpsc::Receiver<NetInbound>,
) {
    let id_a = DeviceIdentity::generate();
    let id_b = DeviceIdentity::generate();
    let info_a = device_info_from_identity(&id_a, "NetA", TrustLevel::Verified);
    let info_b = device_info_from_identity(&id_b, "NetB", TrustLevel::Verified);
    let (ctrl_tx_a, _ctrl_rx_a) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
    let (blob_tx_a, _blob_rx_a) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
    let (ctrl_tx_b, mut ctrl_rx_b) = mpsc::channel(CONTROL_CHANNEL_CAPACITY);
    let (blob_tx_b, blob_rx_b) = mpsc::channel(BLOB_CHANNEL_CAPACITY);
    let node_a = BlinkNetNode::start_split(0, info_a.clone(), ctrl_tx_a, blob_tx_a, false).unwrap();
    let node_b = BlinkNetNode::start_split(0, info_b.clone(), ctrl_tx_b, blob_tx_b, false).unwrap();
    let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), node_b.local_addr().port());

    let warm = ControlFrame::Typing {
        conv_id: ConversationId([0u8; 32]),
        sender_id: info_a.device_id,
        is_typing: false,
    };
    node_a.send_control(addr_b, &warm).await.unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(5), ctrl_rx_b.recv())
        .await
        .expect("quic warmup timeout");
    (node_a, node_b, info_a, addr_b, ctrl_rx_b, blob_rx_b)
}

pub fn bench_net(cli: &Cli, out: &mut Vec<BenchResult>) {
    let any_net = [
        "net/quic_raw_chunk_64mib",
        "net/quic_bincode_chunk_64mib",
        "net/quic_control_latency_under_64mib_load",
    ]
    .iter()
    .any(|n| cli.matches(n));
    if !any_net {
        return;
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();

    rt.block_on(async {
        let chunks: u32 = 64;
        let total_bytes = (chunks as usize) * DEFAULT_CHUNK_SIZE;
        let payload = Arc::new(make_deterministic_bytes(DEFAULT_CHUNK_SIZE + 16, 0x55));
        let hash = [0xAAu8; 32];
        let nonce = [0xBBu8; 24];

        for &(name, use_raw) in &[
            ("net/quic_raw_chunk_64mib", true),
            ("net/quic_bincode_chunk_64mib", false),
        ] {
            if !cli.matches(name) {
                continue;
            }
            let (node_a, node_b, _info_a, addr_b, _ctrl_rx_b, mut blob_rx_b) =
                start_net_pair().await;
            let warmup = 1usize;
            let iters = cli.iters(3, 8);
            let mut samples = Vec::with_capacity(iters);
            for run in 0..(warmup + iters) {
                let t0 = Instant::now();
                let recv_task = tokio::spawn(async move {
                    let mut got = 0u32;
                    while got < chunks {
                        match blob_rx_b.recv().await {
                            Some(NetInbound::Blob {
                                frame: BlobFrame::ChunkData { ciphertext, .. },
                                ..
                            }) => {
                                black_box(ciphertext.len());
                                got += 1;
                            }
                            Some(_) => {}
                            None => panic!("blob_rx closed early"),
                        }
                    }
                    blob_rx_b
                });
                let sem = Arc::new(Semaphore::new(16));
                let mut handles = Vec::with_capacity(chunks as usize);
                for idx in 0..chunks {
                    let permit = sem.clone().acquire_owned().await.unwrap();
                    let net = node_a.clone();
                    let data = payload.clone();
                    handles.push(tokio::spawn(async move {
                        let _permit = permit;
                        if use_raw {
                            net.send_raw_chunk(addr_b, &hash, idx, chunks, &nonce, &data)
                                .await
                                .unwrap();
                        } else {
                            let frame = BlobFrame::ChunkData {
                                blake3_hash: hash,
                                chunk_index: idx,
                                total_chunks: chunks,
                                nonce,
                                ciphertext: (*data).clone(),
                            };
                            net.send_blob(addr_b, &frame).await.unwrap();
                        }
                    }));
                }
                for h in handles {
                    h.await.unwrap();
                }
                blob_rx_b = recv_task.await.unwrap();
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if run >= warmup {
                    samples.push(ms);
                }
            }
            node_a.shutdown();
            node_b.shutdown();
            let res = summarize(
                name,
                warmup,
                &samples,
                Some(chunks as f64),
                Some(total_bytes as f64),
                BTreeMap::new(),
            );
            print_row(&res);
            out.push(res);
        }

        if cli.matches("net/quic_control_latency_under_64mib_load") {
            let (node_a, node_b, info_a, addr_b, mut ctrl_rx_b, mut blob_rx_b) =
                start_net_pair().await;
            let stop = Arc::new(AtomicBool::new(false));
            let received_chunks = Arc::new(AtomicUsize::new(0));
            let stop_r = stop.clone();
            let recv_cnt = received_chunks.clone();
            let drain_task = tokio::spawn(async move {
                while !stop_r.load(Ordering::Relaxed) {
                    match tokio::time::timeout(Duration::from_millis(50), blob_rx_b.recv()).await {
                        Ok(Some(NetInbound::Blob { .. })) => {
                            recv_cnt.fetch_add(1, Ordering::Relaxed);
                        }
                        Ok(Some(_)) => {}
                        Ok(None) => break,
                        Err(_) => {}
                    }
                }
            });

            let stop_s = stop.clone();
            let net_s = node_a.clone();
            let data_s = payload.clone();
            let flood_task = tokio::spawn(async move {
                let sem = Arc::new(Semaphore::new(16));
                let mut seq = 0u32;
                while !stop_s.load(Ordering::Relaxed) {
                    let permit = sem.clone().acquire_owned().await.unwrap();
                    let net = net_s.clone();
                    let data = data_s.clone();
                    let idx = seq % chunks;
                    seq = seq.wrapping_add(1);
                    tokio::spawn(async move {
                        let _permit = permit;
                        let _ = net
                            .send_raw_chunk(addr_b, &hash, idx, chunks, &nonce, &data)
                            .await;
                    });
                }
            });

            while received_chunks.load(Ordering::Relaxed) < 4 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }

            let probes = cli.iters(50, 150);
            let mut samples = Vec::with_capacity(probes);
            for i in 0..probes {
                let mut cid_bytes = [0u8; 32];
                cid_bytes[..8].copy_from_slice(&(i as u64 + 1).to_le_bytes());
                let target_cid = ConversationId(cid_bytes);
                let frame = ControlFrame::Typing {
                    conv_id: target_cid,
                    sender_id: info_a.device_id,
                    is_typing: i % 2 == 0,
                };
                let t0 = Instant::now();
                node_a.send_control(addr_b, &frame).await.unwrap();
                loop {
                    match tokio::time::timeout(Duration::from_secs(5), ctrl_rx_b.recv()).await {
                        Ok(Some(NetInbound::Control {
                            frame: ControlFrame::Typing { conv_id, .. },
                            ..
                        })) if conv_id == target_cid => break,
                        Ok(Some(_)) => {}
                        other => panic!("control probe recv failed: {other:?}"),
                    }
                }
                samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            }

            stop.store(true, Ordering::Relaxed);
            let _ = flood_task.await;
            let _ = drain_task.await;
            let bg_chunks = received_chunks.load(Ordering::Relaxed);
            node_a.shutdown();
            node_b.shutdown();
            let res = summarize(
                "net/quic_control_latency_under_64mib_load",
                0,
                &samples,
                Some(1.0),
                None,
                BTreeMap::from([("bg_chunks_rx".into(), bg_chunks.to_string())]),
            );
            print_row(&res);
            out.push(res);
        }
    });
}
