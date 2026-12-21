use super::{basic_auth_header, request, TempFixture};
use crate::WebDavServer;
use std::path::Path;

#[tokio::test]
async fn t6_hot_toggle_readwrite_mode_and_full_write_lifecycle() {
    let fx = TempFixture::new("t6");
    let server = WebDavServer::start(fx.config(false)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    assert!(!server.allow_write());
    let blocked = request(
        addr,
        "MKCOL",
        "/Movies/uploads",
        &[("Authorization", &auth)],
        &[],
    )
    .await;
    assert_eq!(blocked.status, 405);

    server.set_allow_write(true);
    assert!(server.allow_write());

    let opt = request(addr, "OPTIONS", "/", &[("Authorization", &auth)], &[]).await;
    assert_eq!(opt.status, 200);
    let allow = opt.headers.get("allow").cloned().unwrap_or_default();
    assert!(allow.contains("PUT") && allow.contains("DELETE") && allow.contains("MKCOL"));

    let mkcol = request(
        addr,
        "MKCOL",
        "/Movies/uploads",
        &[("Authorization", &auth)],
        &[],
    )
    .await;
    assert_eq!(mkcol.status, 201);
    assert!(fx.movies.join("uploads").is_dir());

    let put = request(
        addr,
        "PUT",
        "/Movies/uploads/note.txt",
        &[("Authorization", &auth)],
        b"hello webdav",
    )
    .await;
    assert!(matches!(put.status, 201 | 204));
    assert_eq!(
        std::fs::read(fx.movies.join("uploads/note.txt")).unwrap(),
        b"hello webdav"
    );

    let chunked_body = b"5\r\nchunk\r\n6\r\n-hello\r\n0\r\n\r\n";
    let put_chunked = request(
        addr,
        "PUT",
        "/Movies/uploads/chunked.txt",
        &[
            ("Authorization", &auth),
            ("Transfer-Encoding", "chunked"),
        ],
        chunked_body,
    )
    .await;
    assert!(matches!(put_chunked.status, 201 | 204));
    assert_eq!(
        std::fs::read(fx.movies.join("uploads/chunked.txt")).unwrap(),
        b"chunk-hello"
    );

    let cp = request(
        addr,
        "COPY",
        "/Movies/uploads/note.txt",
        &[
            ("Authorization", &auth),
            ("Destination", "http://localhost/Movies/uploads/copy.txt"),
        ],
        &[],
    )
    .await;
    assert!(matches!(cp.status, 201 | 204));
    assert!(fx.movies.join("uploads/copy.txt").exists());

    let mv = request(
        addr,
        "MOVE",
        "/Movies/uploads/copy.txt",
        &[
            ("Authorization", &auth),
            ("Destination", "http://localhost/Movies/uploads/moved.txt"),
        ],
        &[],
    )
    .await;
    assert!(matches!(mv.status, 201 | 204));
    assert!(!fx.movies.join("uploads/copy.txt").exists());
    assert!(fx.movies.join("uploads/moved.txt").exists());

    let del = request(
        addr,
        "DELETE",
        "/Movies/uploads/moved.txt",
        &[("Authorization", &auth)],
        &[],
    )
    .await;
    assert_eq!(del.status, 204);
    assert!(!fx.movies.join("uploads/moved.txt").exists());

    server.set_allow_write(false);
    let blocked_again = request(
        addr,
        "DELETE",
        "/Movies/uploads/note.txt",
        &[("Authorization", &auth)],
        &[],
    )
    .await;
    assert_eq!(blocked_again.status, 405);
    assert!(fx.movies.join("uploads/note.txt").exists());
}

#[tokio::test]
async fn t7_virtual_root_and_mount_points_stay_readonly_even_in_rw_mode() {
    let fx = TempFixture::new("t7");
    let server = WebDavServer::start(fx.config(true)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    for (method, path) in [
        ("PUT", "/root-file.txt"),
        ("MKCOL", "/new-mount"),
        ("DELETE", "/Movies"),
        ("DELETE", "/Movies/"),
        ("MOVE", "/Movies"),
    ] {
        let resp = request(
            addr,
            method,
            path,
            &[
                ("Authorization", &auth),
                ("Destination", "http://localhost/Movies2"),
            ],
            b"x",
        )
        .await;
        assert_eq!(resp.status, 403, "{method} {path} must be forbidden");
    }
    assert!(Path::new(&fx.movies).exists());
}

#[tokio::test]
async fn t8_move_and_copy_validate_destination_sandbox() {
    let fx = TempFixture::new("t8");
    let server = WebDavServer::start(fx.config(true)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    for bad_dest in [
        "http://localhost/Movies/../outside/pwn.txt",
        "http://localhost/root-pwn.txt",
    ] {
        let mv = request(
            addr,
            "MOVE",
            "/Movies/sample.txt",
            &[("Authorization", &auth), ("Destination", bad_dest)],
            &[],
        )
        .await;
        assert_eq!(mv.status, 403);
    }
    assert!(fx.movies.join("sample.txt").exists());
    assert!(!fx.outside.join("pwn.txt").exists());
}

#[tokio::test]
async fn t9_lock_and_unlock_work_in_readwrite_mode() {
    let fx = TempFixture::new("t9");
    let server = WebDavServer::start(fx.config(true)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    let lock = request(
        addr,
        "LOCK",
        "/Movies/sample.txt",
        &[("Authorization", &auth)],
        &[],
    )
    .await;
    assert_eq!(lock.status, 200);
    let token = lock.headers.get("lock-token").cloned().unwrap_or_default();
    assert!(token.contains("opaquelocktoken:"));
    let xml = String::from_utf8(lock.body).unwrap();
    assert!(xml.contains("opaquelocktoken:"));

    let unlock = request(
        addr,
        "UNLOCK",
        "/Movies/sample.txt",
        &[("Authorization", &auth), ("Lock-Token", &token)],
        &[],
    )
    .await;
    assert_eq!(unlock.status, 204);
}
