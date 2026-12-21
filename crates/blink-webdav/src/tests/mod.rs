mod write_tests;

use crate::{generate_password, sanitize_alias, SharedFolder, WebDavConfig, WebDavServer};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub(super) struct TempFixture {
    pub(super) base: PathBuf,
    pub(super) movies: PathBuf,
    pub(super) outside: PathBuf,
}

impl TempFixture {
    pub(super) fn new(name: &str) -> Self {
        let uniq = format!(
            "blink-webdav-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let base = std::env::temp_dir().join(uniq);
        let movies = base.join("movies");
        let outside = base.join("outside");
        std::fs::create_dir_all(&movies).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(movies.join("sample.txt"), b"0123456789abcdefghij").unwrap();
        std::fs::write(
            movies.join("中文 字幕.srt"),
            b"1\n00:00:01,000 --> 00:00:02,000\nHello\n",
        )
        .unwrap();
        std::fs::write(outside.join("secret.txt"), b"TOP_SECRET_DATA").unwrap();
        Self {
            base,
            movies,
            outside,
        }
    }

    pub(super) fn config(&self, allow_write: bool) -> WebDavConfig {
        WebDavConfig {
            bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            username: "blink".to_string(),
            password: "secret-pass".to_string(),
            allow_write,
            shares: vec![SharedFolder {
                alias: "Movies".to_string(),
                root_path: self.movies.clone(),
            }],
        }
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

pub(super) struct HttpResp {
    pub(super) status: u16,
    pub(super) headers: HashMap<String, String>,
    pub(super) body: Vec<u8>,
}

pub(super) fn basic_auth_header(user: &str, pass: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let input = format!("{user}:{pass}");
    let bytes = input.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] } else { 0 };
        let triple = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if i + 1 < bytes.len() {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < bytes.len() {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    format!("Basic {out}")
}

async fn send_raw(addr: SocketAddr, raw_req: &[u8]) -> HttpResp {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(raw_req).await.unwrap();
    stream.shutdown().await.unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.unwrap();
    let split = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("valid HTTP response");
    let head = String::from_utf8_lossy(&buf[..split]);
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap();
    let status: u16 = status_line.split_whitespace().nth(1).unwrap().parse().unwrap();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let body = buf[split + 4..].to_vec();
    HttpResp {
        status,
        headers,
        body,
    }
}

pub(super) async fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) -> HttpResp {
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    let mut has_cl_or_te = false;
    for (k, v) in extra_headers {
        if k.eq_ignore_ascii_case("content-length") || k.eq_ignore_ascii_case("transfer-encoding") {
            has_cl_or_te = true;
        }
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if !body.is_empty() && !has_cl_or_te {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    let mut bytes = req.into_bytes();
    bytes.extend_from_slice(body);
    send_raw(addr, &bytes).await
}

#[test]
fn password_and_alias_helpers_work() {
    let pwd = generate_password(12);
    assert_eq!(pwd.len(), 12);
    assert!(pwd.chars().all(|c| c.is_ascii_alphanumeric()));
    assert_eq!(sanitize_alias(" /Movies/ "), "Movies");
    assert_eq!(sanitize_alias(".."), "Shared");
    assert_eq!(sanitize_alias("   "), "Shared");
}

#[tokio::test]
async fn t1_requires_valid_basic_auth() {
    let fx = TempFixture::new("t1");
    let server = WebDavServer::start(fx.config(false)).await.unwrap();
    let addr = server.bound_addr();

    let unauth = request(addr, "PROPFIND", "/", &[("Depth", "1")], &[]).await;
    assert_eq!(unauth.status, 401);
    assert_eq!(
        unauth.headers.get("www-authenticate").map(String::as_str),
        Some("Basic realm=\"BlinkIM\"")
    );

    let wrong = basic_auth_header("blink", "wrong-pass");
    let bad = request(
        addr,
        "GET",
        "/Movies/sample.txt",
        &[("Authorization", &wrong)],
        &[],
    )
    .await;
    assert_eq!(bad.status, 401);
}

#[tokio::test]
async fn t2_readonly_mode_blocks_all_write_methods() {
    let fx = TempFixture::new("t2");
    let server = WebDavServer::start(fx.config(false)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    let opt = request(addr, "OPTIONS", "/", &[("Authorization", &auth)], &[]).await;
    assert_eq!(opt.status, 200);
    let allow = opt.headers.get("allow").cloned().unwrap_or_default();
    assert!(allow.contains("PROPFIND"));
    assert!(allow.contains("GET"));
    assert!(!allow.contains("PUT"));
    assert!(!allow.contains("DELETE"));

    for (method, path) in [
        ("PUT", "/Movies/new.txt"),
        ("DELETE", "/Movies/sample.txt"),
        ("MKCOL", "/Movies/sub"),
        ("MOVE", "/Movies/sample.txt"),
        ("COPY", "/Movies/sample.txt"),
        ("PROPPATCH", "/Movies/sample.txt"),
    ] {
        let resp = request(
            addr,
            method,
            path,
            &[
                ("Authorization", &auth),
                ("Destination", "http://localhost/Movies/other.txt"),
            ],
            b"payload",
        )
        .await;
        assert_eq!(resp.status, 405, "{method} should be blocked in read-only mode");
    }
    assert!(fx.movies.join("sample.txt").exists());
    assert!(!fx.movies.join("new.txt").exists());
}

#[tokio::test]
async fn t3_blocks_path_traversal_and_escaping_symlinks() {
    let fx = TempFixture::new("t3");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(
            fx.outside.join("secret.txt"),
            fx.movies.join("escape-link.txt"),
        )
        .unwrap();
    }
    let server = WebDavServer::start(fx.config(false)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    for bad_path in [
        "/Movies/../outside/secret.txt",
        "/Movies/%2e%2e/outside/secret.txt",
        "/Movies/%2E%2E%2foutside%2fsecret.txt",
    ] {
        let resp = request(addr, "GET", bad_path, &[("Authorization", &auth)], &[]).await;
        assert_eq!(resp.status, 403, "expected 403 for {bad_path}");
    }

    #[cfg(unix)]
    {
        let sym = request(
            addr,
            "GET",
            "/Movies/escape-link.txt",
            &[("Authorization", &auth)],
            &[],
        )
        .await;
        assert_eq!(sym.status, 403);
    }
}

#[tokio::test]
async fn t4_propfind_depth_0_and_1_with_cjk_encoding() {
    let fx = TempFixture::new("t4");
    let server = WebDavServer::start(fx.config(false)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    let root_d1 = request(
        addr,
        "PROPFIND",
        "/",
        &[("Authorization", &auth), ("Depth", "1")],
        &[],
    )
    .await;
    assert_eq!(root_d1.status, 207);
    let xml = String::from_utf8(root_d1.body).unwrap();
    assert!(xml.contains("<D:href>/</D:href>"));
    assert!(xml.contains("<D:href>/Movies/</D:href>"));

    let movies_d1 = request(
        addr,
        "PROPFIND",
        "/Movies/",
        &[("Authorization", &auth), ("Depth", "1")],
        &[],
    )
    .await;
    assert_eq!(movies_d1.status, 207);
    let xml2 = String::from_utf8(movies_d1.body).unwrap();
    assert!(xml2.contains("/Movies/sample.txt"));
    assert!(xml2.contains("%E4%B8%AD%E6%96%87%20%E5%AD%97%E5%B9%95.srt"));

    let movies_d0 = request(
        addr,
        "PROPFIND",
        "/Movies/",
        &[("Authorization", &auth), ("Depth", "0")],
        &[],
    )
    .await;
    assert_eq!(movies_d0.status, 207);
    let xml0 = String::from_utf8(movies_d0.body).unwrap();
    assert!(!xml0.contains("sample.txt"));
}

#[tokio::test]
async fn t5_get_head_and_range_streaming() {
    let fx = TempFixture::new("t5");
    let server = WebDavServer::start(fx.config(false)).await.unwrap();
    let addr = server.bound_addr();
    let auth = basic_auth_header("blink", "secret-pass");

    let head = request(
        addr,
        "HEAD",
        "/Movies/sample.txt",
        &[("Authorization", &auth)],
        &[],
    )
    .await;
    assert_eq!(head.status, 200);
    assert_eq!(
        head.headers.get("accept-ranges").map(String::as_str),
        Some("bytes")
    );
    assert_eq!(
        head.headers.get("content-length").map(String::as_str),
        Some("20")
    );
    assert!(head.body.is_empty());

    let r1 = request(
        addr,
        "GET",
        "/Movies/sample.txt",
        &[("Authorization", &auth), ("Range", "bytes=0-9")],
        &[],
    )
    .await;
    assert_eq!(r1.status, 206);
    assert_eq!(
        r1.headers.get("content-range").map(String::as_str),
        Some("bytes 0-9/20")
    );
    assert_eq!(r1.body, b"0123456789");

    let r2 = request(
        addr,
        "GET",
        "/Movies/sample.txt",
        &[("Authorization", &auth), ("Range", "bytes=10-")],
        &[],
    )
    .await;
    assert_eq!(r2.status, 206);
    assert_eq!(
        r2.headers.get("content-range").map(String::as_str),
        Some("bytes 10-19/20")
    );
    assert_eq!(r2.body, b"abcdefghij");

    let r3 = request(
        addr,
        "GET",
        "/Movies/sample.txt",
        &[("Authorization", &auth), ("Range", "bytes=-5")],
        &[],
    )
    .await;
    assert_eq!(r3.status, 206);
    assert_eq!(
        r3.headers.get("content-range").map(String::as_str),
        Some("bytes 15-19/20")
    );
    assert_eq!(r3.body, b"fghij");

    let r_bad = request(
        addr,
        "GET",
        "/Movies/sample.txt",
        &[("Authorization", &auth), ("Range", "bytes=999-1000")],
        &[],
    )
    .await;
    assert_eq!(r_bad.status, 416);
}
