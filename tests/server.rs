//! The local HTTP surface: other sites and other host names are refused, and
//! nothing can be exported without a signature.

use assisted_specialist::{server, store::Store};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn start() -> u16 {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("server-data");
    let _ = std::fs::remove_dir_all(&data);
    let mut store = Store::open(&data, Path::new("fixtures/synthetic")).unwrap();
    while store.work_one().unwrap() {}
    let http = tiny_http::Server::http(("127.0.0.1", 0)).unwrap();
    let port = http.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || server::serve(http, Arc::new(Mutex::new(store)), port));
    port
}

fn send(port: u16, method: &str, path: &str, host: &str, extra: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n{extra}\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn http_surface_is_closed_by_default() {
    let port = start();
    let host = format!("127.0.0.1:{port}");
    let desk = "X-Review-Desk: 1\r\n";
    let status = |r: &str| r.split_whitespace().nth(1).unwrap().to_string();

    // A client that declares a body and never sends it must not freeze the desk.
    let mut stalled = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stalled,
        "POST /api/tasks/T-101/sign HTTP/1.1\r\nHost: {host}\r\n{desk}Content-Length: 3000\r\n\r\n{{"
    )
    .unwrap();

    let page = send(port, "GET", "/", &host, "", "");
    assert_eq!(status(&page), "200");
    assert!(page.contains("Content-Security-Policy"));

    let rebound = send(port, "GET", "/api/tasks", "evil.example", "", "");
    assert_eq!(status(&rebound), "403");

    let sign = r#"{"signer":"x","role":"y","accept":true}"#;
    let cross_site = send(
        port,
        "POST",
        "/api/tasks/T-101/approve-checked",
        &host,
        "",
        "{}",
    );
    assert_eq!(status(&cross_site), "403");
    let early = send(port, "POST", "/api/tasks/T-101/sign", &host, desk, sign);
    assert_eq!(status(&early), "409");
    let export = send(port, "GET", "/api/tasks/T-101/export", &host, "", "");
    assert_eq!(status(&export), "409");
    let huge = "x".repeat(5000);
    let large = send(port, "POST", "/api/tasks/T-101/sign", &host, desk, &huge);
    assert_eq!(status(&large), "413");
    let traversal = send(port, "GET", "/../Cargo.toml", &host, "", "");
    assert_eq!(status(&traversal), "404");
}
