#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub fn loopback_only(urls: &[String]) {
    for u in urls {
        let parsed = url::Url::parse(u).unwrap();
        let host = parsed.host_str().unwrap();
        assert!(
            host == "127.0.0.1" || host == "localhost" || host == "[::1]" || host == "::1",
            "a test config holds a non loopback relay {u}"
        );
    }
}

#[allow(dead_code)]
pub fn need(tool: &str) {
    let found = Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    assert!(found, "this test needs `{tool}` on PATH");
}

#[allow(dead_code)]
pub fn need_file(path: &str, what: &str) {
    assert!(
        std::path::Path::new(path).exists(),
        "this test needs {what} at {path}"
    );
}

pub struct LocalRelay {
    child: Child,
    pub url: String,
}

pub fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

pub fn line_containing(
    output: impl Read + Send + 'static,
    needle: &str,
    wait: Duration,
) -> Option<String> {
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let _ = send.send(line);
        }
    });
    let until = Instant::now() + wait;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        let line = lines.recv_timeout(left).ok()?;
        if line.contains(needle) {
            return Some(line);
        }
    }
}

impl LocalRelay {
    pub fn start(events_jsonl: Option<&std::path::Path>) -> LocalRelay {
        for _ in 0..3 {
            if let Some(relay) = LocalRelay::try_start(free_port(), events_jsonl) {
                return relay;
            }
        }
        panic!("local relay did not start");
    }

    pub fn try_start(port: u16, events_jsonl: Option<&std::path::Path>) -> Option<LocalRelay> {
        let mut cmd = Command::new("nak");
        cmd.args([
            "serve",
            "--hostname",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ]);
        if let Some(f) = events_jsonl {
            cmd.arg("--events").arg(f);
        }
        let mut child = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stderr = child.stderr.take().unwrap();
        let url = format!("ws://127.0.0.1:{port}");
        let relay = LocalRelay { child, url };
        line_containing(stderr, "relay running at", Duration::from_secs(10))?;
        Some(relay)
    }

    pub fn count(&self, kind: u16, author: &str) -> usize {
        let out = Command::new("nak")
            .args(["req", "-k", &kind.to_string(), "-a", author, &self.url])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| l.starts_with('{'))
            .count()
    }
}

impl Drop for LocalRelay {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
