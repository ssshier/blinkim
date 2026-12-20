//! Layer 1: Crypto benchmarks (BLAKE3, chunk AEAD, message envelope + Ed25519).

use blink_core::DEFAULT_CHUNK_SIZE;
use blink_crypto::{aead_decrypt, aead_encrypt, hash_stream, DeviceIdentity, FileChunkCipher};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::io::Cursor;

use crate::harness::{make_deterministic_bytes, run_sync, BenchResult, Cli};

pub fn bench_crypto(cli: &Cli, out: &mut Vec<BenchResult>) {
    if ![
        "crypto/blake3_64mib",
        "crypto/chunk_encrypt_in_place_1mib",
        "crypto/chunk_encrypt_alloc_1mib",
        "crypto/chunk_decrypt_in_place_1mib",
        "crypto/chunk_decrypt_alloc_1mib",
        "crypto/msg_envelope_256b_aead_ed25519",
    ]
    .iter()
    .any(|n| cli.matches(n))
    {
        return;
    }

    if cli.matches("crypto/blake3_64mib") {
        let data = make_deterministic_bytes(64 * 1024 * 1024, 1);
        run_sync(
            cli,
            out,
            "crypto/blake3_64mib",
            1,
            cli.iters(5, 15),
            None,
            Some(data.len() as f64),
            BTreeMap::new(),
            || {
                let res = hash_stream(Cursor::new(black_box(&data)), DEFAULT_CHUNK_SIZE).unwrap();
                black_box(res);
            },
        );
    }

    let plain_1m = make_deterministic_bytes(DEFAULT_CHUNK_SIZE, 2);
    let cipher = FileChunkCipher::new([0x42u8; 32], [0x99u8; 32]);
    let mut scratch = Vec::with_capacity(DEFAULT_CHUNK_SIZE + 16);
    let mut idx = 0u32;

    run_sync(
        cli,
        out,
        "crypto/chunk_encrypt_in_place_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            scratch.clear();
            scratch.extend_from_slice(&plain_1m);
            let nonce = cipher.encrypt_chunk_in_place(idx, &mut scratch).unwrap();
            black_box(nonce);
            black_box(scratch.len());
            idx = idx.wrapping_add(1);
        },
    );

    run_sync(
        cli,
        out,
        "crypto/chunk_encrypt_alloc_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            let res = cipher.encrypt_chunk(idx, black_box(&plain_1m)).unwrap();
            black_box(res);
            idx = idx.wrapping_add(1);
        },
    );

    let (nonce_1m, ct_1m) = cipher.encrypt_chunk(7, &plain_1m).unwrap();
    run_sync(
        cli,
        out,
        "crypto/chunk_decrypt_in_place_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            scratch.clear();
            scratch.extend_from_slice(&ct_1m);
            cipher
                .decrypt_chunk_in_place(7, &nonce_1m, &mut scratch)
                .unwrap();
            black_box(scratch.len());
        },
    );

    run_sync(
        cli,
        out,
        "crypto/chunk_decrypt_alloc_1mib",
        5,
        cli.iters(50, 200),
        Some(1.0),
        Some(plain_1m.len() as f64),
        BTreeMap::new(),
        || {
            let res = cipher
                .decrypt_chunk(7, &nonce_1m, black_box(&ct_1m))
                .unwrap();
            black_box(res);
        },
    );

    if cli.matches("crypto/msg_envelope_256b_aead_ed25519") {
        let id = DeviceIdentity::generate();
        let pub_key = id.ed25519_public();
        let key = [0x17u8; 32];
        let aad = b"blinkim.bench.v2";
        let payload = make_deterministic_bytes(256, 3);
        let batch = 200usize;
        run_sync(
            cli,
            out,
            "crypto/msg_envelope_256b_aead_ed25519",
            3,
            cli.iters(25, 100),
            Some(batch as f64),
            Some((batch * 256) as f64),
            BTreeMap::from([("batch".into(), batch.to_string())]),
            || {
                for _ in 0..batch {
                    let (nonce, ct) = aead_encrypt(&key, aad, black_box(&payload)).unwrap();
                    let sig = id.sign(&ct);
                    DeviceIdentity::verify(&pub_key, &ct, &sig).unwrap();
                    let pt = aead_decrypt(&key, &nonce, aad, &ct).unwrap();
                    black_box(pt);
                }
            },
        );
    }
}
