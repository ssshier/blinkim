mod network_test;
mod discovery_pairing_test;
mod group_test;
mod messaging_chat_test;
mod self_cluster_test;
mod self_upgrade_test;
mod totp_test;
mod transfer_gc_test;

use crate::{BlinkClient, BlinkConfig, MemoryAdapters};
use blink_core::{BlinkEvent, TrustLevel, DEFAULT_AUTO_DOWNLOAD_LIMIT};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub(super) fn start_test_node(name: &str) -> (Arc<BlinkClient>, Arc<MemoryAdapters>) {
        let adapt = Arc::new(MemoryAdapters::default());
        let client = BlinkClient::start(
            BlinkConfig {
                data_dir: ":memory:".into(),
                device_name: name.into(),
                listen_port: 0,
                auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                enable_lan_discovery: false,
            },
            adapt.clone(),
        )
        .unwrap();
        (client, adapt)
    }

pub(super) fn connect_pair(a: &Arc<BlinkClient>, b: &Arc<BlinkClient>) {
        let addr_a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), a.local_addr().port());
        let addr_b = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), b.local_addr().port());
        let mut info_a = a.store.get_device(a.self_device_id()).unwrap().unwrap();
        let mut info_b = b.store.get_device(b.self_device_id()).unwrap().unwrap();
        for dev in [&mut info_a, &mut info_b] {
            dev.is_self = false;
            dev.trust_level = TrustLevel::Unverified;
        }
        a.add_manual_peer(info_b, addr_b).unwrap();
        b.add_manual_peer(info_a, addr_a).unwrap();
    }

pub(super) fn start_test_pair() -> (
        Arc<BlinkClient>,
        Arc<BlinkClient>,
        Arc<MemoryAdapters>,
        Arc<MemoryAdapters>,
    ) {
        let (client_a, adapt_a) = start_test_node("Alice-Desktop");
        let (client_b, adapt_b) = start_test_node("Bob-Phone");
        connect_pair(&client_a, &client_b);
        (client_a, client_b, adapt_a, adapt_b)
    }


pub(super) fn wait_for(client: &BlinkClient, mut ready: impl FnMut() -> bool) {
        client.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                while !ready() {
                    tokio::time::sleep(Duration::from_millis(15)).await;
                }
            })
            .await
            .expect("condition timed out");
        });
    }


pub(super) fn poll_event(
        rx: &mut broadcast::Receiver<BlinkEvent>,
        pred: &dyn Fn(&BlinkEvent) -> bool,
    ) -> bool {
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            match rx.try_recv() {
                Ok(ev) if pred(&ev) => return true,
                Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => continue,
                Err(broadcast::error::TryRecvError::Empty) => {
                    std::thread::sleep(Duration::from_millis(15));
                }
                Err(broadcast::error::TryRecvError::Closed) => return false,
            }
        }
        false
    }

