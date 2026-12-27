#![allow(dead_code)]

use std::process::{Child, Command, Stdio};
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

impl LocalRelay {
    pub fn start_with(offset: u16, events_jsonl: Option<&std::path::Path>) -> LocalRelay {
        let port = 20700 + offset + (std::process::id() % 300) as u16;
        let url = format!("ws://127.0.0.1:{port}");
        let mut cmd = Command::new("nak");
        cmd.args([
            "serve",
            "--hostname",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "-qq",
        ]);
        if let Some(f) = events_jsonl {
            cmd.arg("--events").arg(f);
        }
        let child = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(Instant::now() < until, "local relay did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
        LocalRelay { child, url }
    }
}

impl Drop for LocalRelay {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
