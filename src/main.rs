use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;

fn main() {
    let listener = TcpListener::bind("127.0.0.1:8080").expect("Gagal bind port 8080");
    println!("AetherQuest berjalan di http://localhost:8080");

    for mut stream in listener.incoming().flatten() {
        let mut req = [0u8; 1024];
        let n = stream.read(&mut req).unwrap_or(0);
        if n == 0 {
            continue;
        }
        let line = String::from_utf8_lossy(&req[..n]);
        let raw_path = line
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or("/");

        let clean = raw_path.split('?').next().unwrap_or("/");
        let rel = if clean == "/" { "public/index.html" } else { clean.trim_start_matches('/') };
        let path_str = if rel.starts_with("public/") {
            rel.to_string()
        } else {
            format!("public/{rel}")
        };

        let (status, mime, body) = if Path::new(&path_str).is_file() {
            let mime = if path_str.ends_with(".wasm") {
                "application/wasm"
            } else if path_str.ends_with(".js") {
                "application/javascript; charset=utf-8"
            } else {
                "text/html; charset=utf-8"
            };
            ("200 OK", mime, fs::read(&path_str).unwrap_or_default())
        } else {
            ("404 Not Found", "text/plain", b"Not Found".to_vec())
        };

        let header = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&body);
    }
}
