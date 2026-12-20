use blink_core::PlatformOs;
use super::sessions::summarize_files;
use super::*;
use blink_core::QuickDropFileMeta;

fn make_dev(id: u8, name: &str, trust: TrustLevel, online: bool) -> DeviceInfo {
    DeviceInfo {
        device_id: DeviceId::from_slice(&[id; 32]).unwrap(),
        nickname: name.into(),
        ed25519_pub: [id; 32],
        x25519_pub: [id; 32],
        os: PlatformOs::MacOs,
        trust_level: trust,
        is_self: false,
        last_ip: Some("192.168.1.10".into()),
        port: 4433,
        last_seen_at: 0,
        online,
    }
}

#[test]
fn online_peers_pins_self_cluster_and_excludes_self_and_offline() {
    let self_id = DeviceId::from_slice(&[1; 32]).unwrap();
    let devs = vec![
        make_dev(1, "Me", TrustLevel::SelfCluster, true),
        make_dev(2, "Guest", TrustLevel::Unverified, true),
        make_dev(3, "OfflineSelf", TrustLevel::SelfCluster, false),
        make_dev(4, "Friend", TrustLevel::Verified, true),
        make_dev(5, "MyPhone", TrustLevel::SelfCluster, true),
    ];
    let sorted = sorted_online_quick_drop_peers(&devs, self_id);
    let names: Vec<&str> = sorted.iter().map(|d| d.nickname.as_str()).collect();
    assert_eq!(names, vec!["MyPhone", "Friend", "Guest"]);
}

#[test]
fn summarize_files_formats_single_and_multi() {
    let make_file = |name: &str| QuickDropFileMeta {
        transfer_id: [0; 32],
        relative_path: name.into(),
        size_bytes: 128,
        mime_type: "text/plain".into(),
        total_chunks: 1,
        file_key: [0; 32],
        blake3_verified: true,
    };
    let mut sess = QuickDropSessionView {
        session_id: [0; 16],
        peer_id: DeviceId::from_slice(&[2; 32]).unwrap(),
        peer_name: "Phone".into(),
        peer_trust: TrustLevel::SelfCluster,
        direction: QuickDropDirection::Sending,
        status: QuickDropStatus::Transferring,
        files: vec![make_file("report.pdf")],
        total_bytes: 128,
        transferred_bytes: 0,
        completed_files: 0,
        save_dir: None,
        saved_paths: vec![],
        error: None,
        created_at_ms: 0,
        updated_at_ms: 0,
    };
    assert_eq!(summarize_files(&sess, "1 个文件"), "report.pdf");
    sess.files.push(make_file("photo.jpg"));
    assert_eq!(summarize_files(&sess, "2 个文件"), "report.pdf  ·  2 个文件");
}
