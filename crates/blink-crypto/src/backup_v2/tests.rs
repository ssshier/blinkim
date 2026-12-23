use crate::backup::{seal_backup_with_iterations, BlinkBackupPayload, BACKUP_FORMAT_VERSION};
use crate::backup_v2::{
    inspect_backup_reader, AppBackupManifest, BackupRecordTag, BackupV2Reader, BackupV2Writer,
    BACKUP_V2_FORMAT_VERSION, BACKUP_V2_HEADER_LEN,
};
use crate::DeviceIdentity;
use blink_core::{PlatformOs, TotpAlgorithm, TotpEntryPayload};
use std::io::Cursor;

const TEST_ITERS: u32 = 10_000;

fn base_manifest(id: &DeviceIdentity) -> AppBackupManifest {
    AppBackupManifest {
        version: BACKUP_V2_FORMAT_VERSION,
        exported_at_ms: 1_798_022_108_000,
        source_device_id: Some(id.device_id()),
        source_nickname: Some("MacBook-Pro".into()),
        source_os: Some(PlatformOs::MacOs),
        includes_identity: true,
        includes_blobs: true,
        device_count: 3,
        conversation_count: 4,
        message_count: 120,
        totp_count: 5,
        clipboard_count: 10,
        blob_count: 2,
        blob_total_bytes: 2_400_000,
        chunk_size: 0,
        total_chunks: 0,
        payload_blake3: [0u8; 32],
    }
}

fn write_multi_chunk_archive(
    passphrase: &str,
    chunk_size: usize,
    records: &[(BackupRecordTag, Vec<u8>)],
) -> (Vec<u8>, DeviceIdentity) {
    let id = DeviceIdentity::generate();
    let cursor = Cursor::new(Vec::new());
    let mut writer =
        BackupV2Writer::with_options(cursor, passphrase, TEST_ITERS, chunk_size).unwrap();
    for (tag, payload) in records {
        writer.write_record(*tag, payload).unwrap();
    }
    let (cursor, summary) = writer.finish(base_manifest(&id)).unwrap();
    let bytes = cursor.into_inner();
    assert_eq!(summary.archive_size_bytes, bytes.len() as u64);
    (bytes, id)
}

#[test]
fn t1_multi_chunk_roundtrip_hides_plaintext_and_rejects_wrong_passphrase() {
    let secret_marker = b"SUPER_SECRET_BLINKIM_MESSAGE_PAYLOAD";
    let mut big_blob = vec![0xABu8; 2 * 1024 * 1024 + 137];
    big_blob[100..100 + secret_marker.len()].copy_from_slice(secret_marker);

    let records = vec![
        (BackupRecordTag::Identity, b"{\"ed25519\":\"secret\"}".to_vec()),
        (BackupRecordTag::CoreTables, b"{\"devices\":3}".to_vec()),
        (BackupRecordTag::MessageBatch, secret_marker.to_vec()),
        (BackupRecordTag::BlobFileSlice, big_blob.clone()),
    ];

    let (archive, id) = write_multi_chunk_archive("strong-passphrase-123", 1024 * 1024, &records);

    // No plaintext leakage anywhere in archive.
    assert!(!archive
        .windows(secret_marker.len())
        .any(|w| w == secret_marker));
    assert!(!archive
        .windows(b"MacBook-Pro".len())
        .any(|w| w == b"MacBook-Pro"));

    // O(1) manifest inspection succeeds and matches metadata.
    let mut inspect_cur = Cursor::new(archive.as_slice());
    let summary = inspect_backup_reader(&mut inspect_cur, "strong-passphrase-123").unwrap();
    assert_eq!(summary.format_version, BACKUP_V2_FORMAT_VERSION);
    assert_eq!(summary.source_device_id, Some(id.device_id()));
    assert_eq!(summary.source_nickname.as_deref(), Some("MacBook-Pro"));
    assert_eq!(summary.message_count, 120);
    assert!(summary.includes_identity);
    assert!(summary.includes_blobs);

    // Full streaming decode recovers every record verbatim across >= 3 chunks.
    let mut reader =
        BackupV2Reader::open(Cursor::new(archive.as_slice()), "strong-passphrase-123").unwrap();
    assert!(reader.manifest().total_chunks >= 3);
    let mut decoded = Vec::new();
    while let Some(rec) = reader.read_next_record().unwrap() {
        decoded.push(rec);
    }
    assert_eq!(decoded, records);
    // Repeated calls after completion stay cleanly at None.
    assert!(reader.read_next_record().unwrap().is_none());

    // Wrong passphrase fails both inspect and open.
    assert!(inspect_backup_reader(&mut Cursor::new(archive.as_slice()), "wrong-pass").is_err());
    assert!(BackupV2Reader::open(Cursor::new(archive.as_slice()), "wrong-pass").is_err());
}

#[test]
fn t1b_exact_chunk_boundary_roundtrip() {
    // 5-byte frame header + 54-byte payload + 5-byte EOS = 64 bytes (exact multiple of 32).
    let records = vec![(BackupRecordTag::CoreTables, vec![0x5Au8; 54])];
    let (archive, _) = write_multi_chunk_archive("boundary-pass", 32, &records);

    let mut reader = BackupV2Reader::open(Cursor::new(archive.as_slice()), "boundary-pass").unwrap();
    let mut decoded = Vec::new();
    while let Some(rec) = reader.read_next_record().unwrap() {
        decoded.push(rec);
    }
    assert_eq!(decoded, records);
}

#[test]
fn t2_rejects_header_manifest_chunk_tamper_swap_truncation_and_trailing_bytes() {
    let records = vec![
        (BackupRecordTag::CoreTables, vec![1u8; 40]),
        (BackupRecordTag::MessageBatch, vec![2u8; 40]),
        (BackupRecordTag::BlobMetaBatch, vec![3u8; 40]),
    ];
    let chunk_size = 32;
    let (archive, _) = write_multi_chunk_archive("tamper-test-pass", chunk_size, &records);

    // 1. Header tamper (AAD mismatch).
    let mut bad_hdr = archive.clone();
    bad_hdr[20] ^= 0x01;
    assert!(inspect_backup_reader(&mut Cursor::new(&bad_hdr), "tamper-test-pass").is_err());

    // 2. Manifest footer tamper.
    let mut bad_manifest = archive.clone();
    let last = bad_manifest.len() - 1;
    bad_manifest[last] ^= 0x80;
    assert!(inspect_backup_reader(&mut Cursor::new(&bad_manifest), "tamper-test-pass").is_err());

    // 3. Chunk ciphertext tamper (manifest inspect passes, streaming read must fail).
    let mut bad_chunk = archive.clone();
    bad_chunk[BACKUP_V2_HEADER_LEN + 9 + 24 + 2] ^= 0x40;
    let mut reader = BackupV2Reader::open(Cursor::new(&bad_chunk), "tamper-test-pass").unwrap();
    assert!(reader.read_next_record().is_err());

    // 4. Chunk swap (chunk 0 <-> chunk 1). Each full chunk has size 9 + 24 + chunk_size + 16.
    let full_chunk_wire_len = 9 + 24 + chunk_size + 16;
    let mut swapped = archive.clone();
    let c0 = BACKUP_V2_HEADER_LEN;
    let c1 = c0 + full_chunk_wire_len;
    let chunk0 = swapped[c0..c1].to_vec();
    let chunk1 = swapped[c1..c1 + full_chunk_wire_len].to_vec();
    swapped[c0..c1].copy_from_slice(&chunk1);
    swapped[c1..c1 + full_chunk_wire_len].copy_from_slice(&chunk0);
    let mut reader = BackupV2Reader::open(Cursor::new(&swapped), "tamper-test-pass").unwrap();
    assert!(reader.read_next_record().is_err());

    // 5. Truncation.
    let truncated = &archive[..archive.len() - 10];
    assert!(inspect_backup_reader(&mut Cursor::new(truncated), "tamper-test-pass").is_err());

    // 6. Trailing bytes appended after footer.
    let mut trailing = archive.clone();
    trailing.push(0x00);
    assert!(inspect_backup_reader(&mut Cursor::new(&trailing), "tamper-test-pass").is_err());
}

#[test]
fn t3_inspect_supports_legacy_blinkbk1_archives() {
    let id = DeviceIdentity::generate();
    let v1_payload = BlinkBackupPayload {
        version: BACKUP_FORMAT_VERSION,
        exported_at_ms: 1_700_000_000_000,
        source_device_id: Some(id.device_id()),
        source_nickname: Some("Old-Phone".into()),
        identity: Some(id.export_secret()),
        totp_entries: vec![TotpEntryPayload {
            issuer: "GitHub".into(),
            account: "alice@example.com".into(),
            secret: b"12345678901234567890".to_vec(),
            algorithm: TotpAlgorithm::Sha1,
            digits: 6,
            period: 30,
            note: String::new(),
            pinned: false,
            sort_order: 0,
            created_at_ms: 1_700_000_000_000,
        }],
    };
    let v1_bytes =
        seal_backup_with_iterations(&v1_payload, "legacy-passphrase", TEST_ITERS).unwrap();

    let mut cur = Cursor::new(v1_bytes.as_slice());
    let summary = inspect_backup_reader(&mut cur, "legacy-passphrase").unwrap();
    assert_eq!(summary.format_version, 1);
    assert_eq!(summary.source_device_id, Some(id.device_id()));
    assert_eq!(summary.source_nickname.as_deref(), Some("Old-Phone"));
    assert!(summary.includes_identity);
    assert!(!summary.includes_blobs);
    assert_eq!(summary.totp_count, 1);
    assert_eq!(summary.message_count, 0);
    assert_eq!(summary.archive_size_bytes, v1_bytes.len() as u64);
}
