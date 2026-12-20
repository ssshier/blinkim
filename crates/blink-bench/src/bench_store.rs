//! Layer 2: Encrypted SQLite + FTS5 + Blob GC benchmarks.

use blink_core::{
    current_wall_ms, ConversationId, ConversationSummary, ConversationType, DeliveryState,
    HlcClock, MessageBody, MessageId, MessageView, MsgType, DEFAULT_AUTO_DOWNLOAD_LIMIT,
};
use blink_crypto::DeviceIdentity;
use blink_sdk::{BlinkClient, BlinkConfig, MemoryAdapters};
use blink_store::BlinkStore;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use crate::bench_store_fixture::populate_10k_store;
use crate::harness::{print_row, run_sync, summarize, BenchResult, Cli, TempDir};

pub fn bench_store(cli: &Cli, out: &mut Vec<BenchResult>) {
    let any_store = [
        "store/insert_encrypted_10k",
        "store/cold_open_10k_nonblocking",
        "store/cold_open_10k_fts_ready",
        "store/list_conversations_100",
        "store/list_messages_page_100_with_reactions",
        "store/fts_search_10k_normal",
        "store/fts_search_10k_punctuation",
        "store/find_blobs_batch_100",
        "store/find_blob_single_x100",
        "store/concurrent_rw_search_4t",
        "store/gc_1k_orphans",
    ]
    .iter()
    .any(|n| cli.matches(n));
    if !any_store {
        return;
    }

    let key = [0x33u8; 32];
    let dir = TempDir::new("store");

    if cli.matches("store/insert_encrypted_10k") {
        let iters = cli.iters(1, 3);
        let mut samples = Vec::with_capacity(iters);
        let mut last_db_bytes = 0u64;
        let mut last_wal_bytes = 0u64;
        for it in 0..iters {
            let db = dir.path().join(format!("ins-{it}.db"));
            let store = BlinkStore::open_with_key(&db, key).unwrap();
            let self_id = DeviceIdentity::generate();
            let cid = ConversationId::self_cluster(self_id.device_id().as_bytes());
            let clock = HlcClock::new();
            store
                .upsert_conversation(&ConversationSummary {
                    conv_id: cid,
                    conv_type: ConversationType::SelfCluster,
                    title: "Self".into(),
                    current_epoch: 1,
                    pinned: true,
                    muted: false,
                    unread_count: 0,
                    last_msg_hlc: clock.now(),
                    last_preview: None,
                    updated_at: current_wall_ms(),
                })
                .unwrap();
            let t0 = Instant::now();
            for i in 0..10_000usize {
                let msg = MessageView {
                    msg_id: MessageId::new(),
                    conv_id: cid,
                    sender_id: self_id.device_id(),
                    hlc_ts: clock.now(),
                    epoch: 1,
                    msg_type: MsgType::Text,
                    reply_to_id: None,
                    body: MessageBody::Text {
                        text: format!("Benchmark encrypted message payload #{i:05}"),
                        mentions: Vec::new(),
                    },
                    state: DeliveryState::Sent,
                    edited_at: None,
                    deleted_at: None,
                    reactions: BTreeMap::new(),
                };
                store.insert_message(&msg, false).unwrap();
            }
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            drop(store);
            last_db_bytes = std::fs::metadata(&db).map(|m| m.len()).unwrap_or(0);
            let wal = PathBuf::from(format!("{}-wal", db.display()));
            last_wal_bytes = std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
            let _ = std::fs::remove_file(&db);
            let _ = std::fs::remove_file(&wal);
        }
        let total = last_db_bytes + last_wal_bytes;
        let extra = BTreeMap::from([
            ("db_kib".into(), format!("{:.1}", last_db_bytes as f64 / 1024.0)),
            ("wal_kib".into(), format!("{:.1}", last_wal_bytes as f64 / 1024.0)),
            ("bytes_per_msg".into(), format!("{:.1}", total as f64 / 10_000.0)),
        ]);
        let res = summarize(
            "store/insert_encrypted_10k",
            0,
            &samples,
            Some(10_000.0),
            None,
            extra,
        );
        print_row(&res);
        out.push(res);
    }

    let need_shared = [
        "store/cold_open_10k_nonblocking",
        "store/cold_open_10k_fts_ready",
        "store/list_conversations_100",
        "store/list_messages_page_100_with_reactions",
        "store/fts_search_10k_normal",
        "store/fts_search_10k_punctuation",
        "store/find_blobs_batch_100",
        "store/find_blob_single_x100",
        "store/concurrent_rw_search_4t",
    ]
    .iter()
    .any(|n| cli.matches(n));

    if need_shared {
        let shared_db = dir.path().join("shared-10k.db");
        let (primary_conv, self_dev_id, blob_hashes) = populate_10k_store(&shared_db, key);

        if cli.matches("store/cold_open_10k_nonblocking")
            || cli.matches("store/cold_open_10k_fts_ready")
        {
            let iters = cli.iters(5, 12);
            let mut open_samples = Vec::with_capacity(iters);
            let mut fts_samples = Vec::with_capacity(iters);
            let mut immediate_ready_cnt = 0usize;
            for _ in 0..iters {
                let t0 = Instant::now();
                let st = BlinkStore::open_with_key(&shared_db, key).unwrap();
                let open_ms = t0.elapsed().as_secs_f64() * 1000.0;
                if st.is_fts_ready() {
                    immediate_ready_cnt += 1;
                }
                st.wait_fts_ready();
                let fts_ms = t0.elapsed().as_secs_f64() * 1000.0;
                open_samples.push(open_ms);
                fts_samples.push(fts_ms);
                drop(st);
            }
            if cli.matches("store/cold_open_10k_nonblocking") {
                let extra = BTreeMap::from([(
                    "async_deferred".into(),
                    format!("{}/{iters}", iters - immediate_ready_cnt),
                )]);
                let res = summarize(
                    "store/cold_open_10k_nonblocking",
                    0,
                    &open_samples,
                    Some(1.0),
                    None,
                    extra,
                );
                print_row(&res);
                out.push(res);
            }
            if cli.matches("store/cold_open_10k_fts_ready") {
                let res = summarize(
                    "store/cold_open_10k_fts_ready",
                    0,
                    &fts_samples,
                    Some(1.0),
                    None,
                    BTreeMap::new(),
                );
                print_row(&res);
                out.push(res);
            }
        }

        let store = Arc::new(BlinkStore::open_with_key(&shared_db, key).unwrap());
        store.wait_fts_ready();

        run_sync(
            cli,
            out,
            "store/list_conversations_100",
            5,
            cli.iters(40, 150),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let list = store.list_conversations().unwrap();
                assert_eq!(list.len(), 100);
                black_box(list);
            },
        );

        run_sync(
            cli,
            out,
            "store/list_messages_page_100_with_reactions",
            5,
            cli.iters(40, 150),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let page = store.list_messages(primary_conv, None, 100).unwrap();
                assert_eq!(page.len(), 100);
                black_box(page);
            },
        );

        run_sync(
            cli,
            out,
            "store/fts_search_10k_normal",
            5,
            cli.iters(40, 150),
            Some(1.0),
            None,
            BTreeMap::new(),
            || {
                let hits = store.search_messages("throughput", 50).unwrap();
                assert!(!hits.is_empty());
                black_box(hits);
            },
        );

        run_sync(
            cli,
            out,
            "store/fts_search_10k_punctuation",
            5,
            cli.iters(40, 150),
            Some(1.0),
            None,
            BTreeMap::new(),
            || {
                let hits = store.search_messages("C++20/SQLite-FTS5", 50).unwrap();
                assert!(!hits.is_empty());
                black_box(hits);
            },
        );

        let query_hashes = &blob_hashes[..100];
        run_sync(
            cli,
            out,
            "store/find_blobs_batch_100",
            5,
            cli.iters(50, 200),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let map = store.find_blobs_batch(query_hashes).unwrap();
                assert_eq!(map.len(), 100);
                black_box(map);
            },
        );

        run_sync(
            cli,
            out,
            "store/find_blob_single_x100",
            5,
            cli.iters(50, 200),
            Some(100.0),
            None,
            BTreeMap::new(),
            || {
                let mut found = 0usize;
                for h in query_hashes {
                    if store.find_blob(h).unwrap().is_some() {
                        found += 1;
                    }
                }
                assert_eq!(found, 100);
                black_box(found);
            },
        );

        if cli.matches("store/concurrent_rw_search_4t") {
            let iters = cli.iters(3, 8);
            let ops_per_thread = cli.iters(40, 100);
            let mut samples = Vec::with_capacity(iters);
            let clock = Arc::new(HlcClock::new());
            for _ in 0..iters {
                let t0 = Instant::now();
                std::thread::scope(|scope| {
                    let st = store.clone();
                    let clk = clock.clone();
                    scope.spawn(move || {
                        for i in 0..ops_per_thread {
                            let msg = MessageView {
                                msg_id: MessageId::new(),
                                conv_id: primary_conv,
                                sender_id: self_dev_id,
                                hlc_ts: clk.now(),
                                epoch: 1,
                                msg_type: MsgType::Text,
                                reply_to_id: None,
                                body: MessageBody::Text {
                                    text: format!("concurrent write #{i} alpha-needle"),
                                    mentions: Vec::new(),
                                },
                                state: DeliveryState::Sent,
                                edited_at: None,
                                deleted_at: None,
                                reactions: BTreeMap::new(),
                            };
                            st.insert_message(&msg, false).unwrap();
                        }
                    });
                    for _ in 0..2 {
                        let st = store.clone();
                        scope.spawn(move || {
                            for _ in 0..ops_per_thread {
                                black_box(st.list_messages(primary_conv, None, 50).unwrap());
                            }
                        });
                    }
                    let st = store.clone();
                    scope.spawn(move || {
                        for _ in 0..ops_per_thread {
                            black_box(st.search_messages("alpha-needle", 20).unwrap());
                        }
                    });
                });
                samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            let total_ops = (ops_per_thread * 4) as f64;
            let res = summarize(
                "store/concurrent_rw_search_4t",
                0,
                &samples,
                Some(total_ops),
                None,
                BTreeMap::from([("ops_per_thread".into(), ops_per_thread.to_string())]),
            );
            print_row(&res);
            out.push(res);
        }
    }

    if cli.matches("store/gc_1k_orphans") {
        let iters = cli.iters(2, 5);
        let mut samples = Vec::with_capacity(iters);
        for it in 0..iters {
            let data_dir = dir.path().join(format!("gc-{it}"));
            let client = BlinkClient::start(
                BlinkConfig {
                    data_dir: data_dir.to_string_lossy().to_string(),
                    device_name: "GC-Bench".into(),
                    listen_port: 0,
                    auto_download_limit: DEFAULT_AUTO_DOWNLOAD_LIMIT,
                    enable_lan_discovery: false,
                },
                Arc::new(MemoryAdapters::default()),
            )
            .unwrap();
            let blobs_dir = client.blobs_dir();
            std::fs::create_dir_all(&blobs_dir).unwrap();
            let db_path = data_dir.join("blinkim.db");
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            let tx = conn.unchecked_transaction().unwrap();
            for i in 0..1_000u64 {
                let mut h = [0u8; 32];
                h[..8].copy_from_slice(&i.to_le_bytes());
                h[8] = 0xEE;
                let fp = blobs_dir.join(hex::encode(h));
                std::fs::write(&fp, [0x7u8; 1024]).unwrap();
                tx.execute(
                    "INSERT INTO blobs (blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks, last_accessed_at, is_managed)
                     VALUES (?1, ?2, 1024, 'application/octet-stream', ?3, 1, 1, 1, 1)",
                    rusqlite::params![h.as_slice(), format!("o-{i}.bin"), fp.to_string_lossy().to_string()],
                )
                .unwrap();
            }
            tx.commit().unwrap();
            drop(conn);

            let t0 = Instant::now();
            let report = client.run_blob_gc(0, 0).unwrap();
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(report.removed_orphan_blobs, 1_000);
            client.shutdown();
            let _ = std::fs::remove_dir_all(&data_dir);
        }
        let res = summarize(
            "store/gc_1k_orphans",
            0,
            &samples,
            Some(1_000.0),
            None,
            BTreeMap::from([("orphans".into(), "1000".into())]),
        );
        print_row(&res);
        out.push(res);
    }
}
