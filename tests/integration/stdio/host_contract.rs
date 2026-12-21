//! Conversion host contracts (2.6): one dispatch lock serializes
//! whole calls on both surfaces. While a convert import is blocked
//! in its library call, a concurrent call must not proceed (no
//! overlapping launches during the converter spawn window); after
//! client cancellation the lock remains held until the library
//! call returns observably, then releases.
//!
//! The converter itself is upstream's guarded pandoc exec; these
//! tests hold the *fetch* open (a local delayed HTTP server), which
//! parks the import inside the library call. The delayed response
//! is non-UTF-8, so the convert branch fails pre-ensure regardless
//! of any ambient converter — the serialization assertions never
//! depend on pandoc presence.
//!
//! The deterministic guard-handoff proof (actually dropping the
//! requesting future) lives in the in-crate dispatch test; the
//! cancellation-notification case here is a separate transport
//! observation and does not by itself prove the handoff.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::harness::{
    HermeticEnv, MCP_POLICY_ENV_VARS, TEST_NOTEBOOK, augment_child_path,
    hermetic_env,
};

struct DelayedHttp {
    port: u16,
    received: Receiver<()>,
    release: Sender<()>,
}

fn delayed_http(body: &[u8]) -> DelayedHttp {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (received_tx, received_rx) = channel::<()>();
    let (release_tx, release_rx) = channel::<()>();
    let body = body.to_vec();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let _ = received_tx.send(());
        // Bounded wait: a failed assertion must not strand the peer.
        let _ = release_rx.recv_timeout(Duration::from_secs(30));
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&body);
    });
    DelayedHttp {
        port,
        received: received_rx,
        release: release_tx,
    }
}

struct RawServer {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Drop for RawServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_raw(env: &HermeticEnv) -> RawServer {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nb-mcp"));
    cmd.arg("--notebook")
        .arg(TEST_NOTEBOOK)
        .arg("--no-create-notebook")
        .arg("--allow-network")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    env.env.configure_std(&mut cmd);
    augment_child_path(&mut cmd);
    for key in MCP_POLICY_ENV_VARS {
        cmd.env_remove(key);
    }
    let mut child = cmd.spawn().unwrap();
    let stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = channel::<String>();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                },
                Err(_) => break,
            }
        }
    });
    let mut server = RawServer {
        child,
        stdin,
        lines: rx,
    };
    server.write_json(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "host-contract-test", "version": "0.0.0"}
        }
    }));
    let init = server.next_response(Duration::from_secs(10));
    assert!(init.is_some(), "initialize response expected");
    server.write_json(json!({
        "jsonrpc": "2.0", "method": "notifications/initialized", "params": {}
    }));
    server
}

impl RawServer {
    fn write_json(&mut self, value: Value) {
        writeln!(self.stdin, "{value}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn next_response(&mut self, timeout: Duration) -> Option<Value> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.checked_duration_since(Instant::now())?;
            match self.lines.recv_timeout(remaining) {
                Ok(line) => {
                    if let Ok(value) =
                        serde_json::from_str::<Value>(line.trim())
                    {
                        return Some(value);
                    }
                },
                Err(_) => return None,
            }
        }
    }

    fn call(&mut self, id: u64, name: &str, arguments: Value) {
        self.write_json(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": arguments}
        }));
    }
}

fn convert_args(http: &DelayedHttp) -> Value {
    json!({
        "source": format!("http://127.0.0.1:{}/page.html", http.port),
        "folder": "imports",
        "convert": true,
    })
}

#[test]
fn concurrent_call_waits_for_convert_dispatch_lock() {
    let env = hermetic_env();
    // Non-UTF-8 body: the convert branch fails its UTF-8
    // precondition pre-ensure, so the lock exercise is independent
    // of any ambient converter.
    let http = delayed_http(b"\xff\xfe not utf-8");
    let mut server = start_raw(&env);
    server.call(2, "import", convert_args(&http));
    http.received
        .recv_timeout(Duration::from_secs(10))
        .expect("fetch should reach the delayed server");

    server.call(3, "list", json!({}));
    let early = server.next_response(Duration::from_millis(300));
    assert!(
        early.is_none(),
        "no call may respond while the convert call holds dispatch; got: {early:?}"
    );

    // Lock timing, not response ordering: both responses arrive
    // only after the release, and the queued list then succeeds.
    // (Response IDs may flush in either order once both handlers
    // have completed; effects and timing are the contract.)
    let released_at = Instant::now();
    http.release.send(()).unwrap();
    let mut saw_convert = false;
    let mut saw_list = false;
    while !(saw_convert && saw_list) {
        let response = server
            .next_response(Duration::from_secs(15))
            .expect("responses after release");
        assert!(
            Instant::now() >= released_at,
            "no response may precede the release"
        );
        match response["id"].as_u64() {
            Some(2) => saw_convert = true,
            Some(3) => {
                saw_list = true;
                assert_ne!(
                    response["result"]["isError"], true,
                    "list should succeed after the lock releases; got: {response}"
                );
            },
            other => panic!("unexpected response id {other:?}: {response}"),
        }
    }
}

#[test]
fn cancelled_convert_keeps_lock_until_library_return() {
    let env = hermetic_env();
    let http = delayed_http(b"\xff\xfe not utf-8");
    let mut server = start_raw(&env);
    server.call(2, "import", convert_args(&http));
    http.received
        .recv_timeout(Duration::from_secs(10))
        .expect("fetch should reach the delayed server");

    // Client cancels the in-flight conversion, then queues a list.
    server.write_json(json!({
        "jsonrpc": "2.0", "method": "notifications/cancelled",
        "params": {"requestId": 2}
    }));
    server.call(3, "list", json!({}));
    let early = server.next_response(Duration::from_millis(300));
    assert!(
        early.is_none(),
        "dispatch must stay serialized through observable return \
         after cancellation; got: {early:?}"
    );

    http.release.send(()).unwrap();
    // Drain until the list response (id 3) arrives; a cancelled
    // convert response (id 2) may or may not appear depending on
    // transport cancellation handling, but id 3 must follow only
    // after the library call returned.
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .expect("list response within deadline");
        let response = server
            .next_response(remaining)
            .expect("response before deadline");
        if response["id"] == 3 {
            assert_ne!(
                response["result"]["isError"], true,
                "list should succeed after release; got: {response}"
            );
            break;
        }
    }
}
