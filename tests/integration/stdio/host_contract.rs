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
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::harness::{
    HermeticEnv, MCP_POLICY_ENV_VARS, TEST_NOTEBOOK, augment_child_path,
    hermetic_env, stub_pandoc_dir,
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
    start_raw_with_env(env, &[])
}

fn start_raw_with_env(
    env: &HermeticEnv,
    extra_env: &[(&str, &str)],
) -> RawServer {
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
    for (key, value) in extra_env {
        cmd.env(key, value);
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

/// Two-request delayed HTTP server: the first request is gated on
/// an explicit release; the second (the busy-retry re-fetch)
/// answers immediately. Event instants are recorded for ordering
/// assertions.
struct DelayedHttp2 {
    port: u16,
    received1: Receiver<()>,
    release1: std::sync::Arc<AtomicBool>,
    release2: std::sync::Arc<AtomicBool>,
    events: std::sync::Arc<std::sync::Mutex<Vec<(String, Instant)>>>,
}

fn delayed_http2(body: &[u8]) -> DelayedHttp2 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (received_tx, received_rx) = channel::<()>();
    let release1 = std::sync::Arc::new(AtomicBool::new(false));
    let release2 = std::sync::Arc::new(AtomicBool::new(false));
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let body = body.to_vec();
    let thread_events = std::sync::Arc::clone(&events);
    let release_thread = std::sync::Arc::clone(&release1);
    let release2_thread = std::sync::Arc::clone(&release2);
    thread::spawn(move || {
        for idx in 0..4 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);
            let body = body.clone();
            let events = std::sync::Arc::clone(&thread_events);
            let received_tx = received_tx.clone();
            let release_flag = std::sync::Arc::clone(&release_thread);
            let release2_flag = std::sync::Arc::clone(&release2_thread);
            thread::spawn(move || {
                if idx == 0 {
                    let _ = received_tx.send(());
                    let deadline = Instant::now() + Duration::from_secs(30);
                    while !release_flag.load(Ordering::SeqCst)
                        && Instant::now() < deadline
                    {
                        thread::sleep(Duration::from_millis(5));
                    }
                    events.lock().unwrap().push((
                        "fetch1-responded".to_string(),
                        Instant::now(),
                    ));
                } else if idx == 1 {
                    events
                        .lock()
                        .unwrap()
                        .push(("fetch2-received".to_string(), Instant::now()));
                    let deadline = Instant::now() + Duration::from_secs(30);
                    while !release2_flag.load(Ordering::SeqCst)
                        && Instant::now() < deadline
                    {
                        thread::sleep(Duration::from_millis(5));
                    }
                }
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let w1 = stream.write_all(header.as_bytes());
                let w2 = stream.write_all(&body);
                let _ = stream.flush();
                events.lock().unwrap().push((
                    format!("write{idx}-{w1:?}-{w2:?}"),
                    Instant::now(),
                ));
            });
        }
    });
    DelayedHttp2 {
        port,
        received1: received_rx,
        release1,
        release2,
        events,
    }
}

#[test]
fn convert_retry_holds_dispatch_lock_across_backoff() {
    // Attempt 1 conversion succeeds but its commit entry waits on
    // an externally held Git index.lock (busy failure after the
    // ~2s entry bound). The shielded guard must be retained
    // across the backoff into attempt 2, so a competing call
    // queued BEFORE attempt 1 releases cannot dispatch between
    // attempts. Fetch 2 is blocked explicitly; `notebooks` (which
    // itself never waits on the Git index lock) is the contender.
    let env = hermetic_env();
    let stub_dir = stub_pandoc_dir(&env);
    let path_env = format!(
        "{}:{}",
        stub_dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let http = delayed_http2(
        b"<html><body><h1>Converted Heading</h1><p>body text</p></body></html>",
    );
    let lock_path = env.notebook_dir().join(".git/index.lock");
    std::fs::write(&lock_path, "").unwrap();
    let mut server = start_raw_with_env(&env, &[("PATH", path_env.as_str())]);
    server.call(
        2,
        "import",
        json!({
            "source": format!("http://127.0.0.1:{}/page.html", http.port),
            "folder": "imports",
            "convert": true,
        }),
    );
    http.received1
        .recv_timeout(Duration::from_secs(10))
        .expect("first fetch should reach the delayed server");
    // Queue the contender while fetch 1 is still parked: it can
    // only run after every convert attempt finishes releasing
    // the guard, never in a backoff gap between attempts.
    server.call(3, "notebooks", json!({}));
    http.release1.store(true, Ordering::SeqCst);

    // Wait until attempt 2's fetch arrives (blocked on release2).
    let fetch2_deadline = Instant::now() + Duration::from_secs(15);
    let fetch2_at = loop {
        let found = http
            .events
            .lock()
            .unwrap()
            .iter()
            .find(|(label, _)| label == "fetch2-received")
            .map(|(_, at)| *at);
        if let Some(at) = found {
            break at;
        }
        assert!(
            Instant::now() < fetch2_deadline,
            "retry fetch never arrived; events: {:?}",
            http.events.lock().unwrap()
        );
        thread::sleep(Duration::from_millis(10));
    };

    // While fetch 2 is parked, no contender response may arrive.
    let early = server.next_response(Duration::from_millis(800));
    assert!(
        early.is_none(),
        "notebooks dispatched while convert retry held the guard; got: {early:?}"
    );

    // Release the synthetic lock at fetch 2, then unblock fetch 2:
    // attempt 2's entry wait now passes and the commit lands.
    std::fs::remove_file(&lock_path).unwrap();
    http.release2.store(true, Ordering::SeqCst);

    let mut convert_resp = None;
    let mut notebooks_resp = None;
    let mut notebooks_at: Option<Instant> = None;
    let deadline = Instant::now() + Duration::from_secs(25);
    while convert_resp.is_none() || notebooks_at.is_none() {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .expect("responses within deadline");
        let response = server
            .next_response(remaining)
            .expect("response before deadline");
        match response["id"].as_u64() {
            Some(2) => convert_resp = Some(response),
            Some(3) => {
                notebooks_at = Some(Instant::now());
                notebooks_resp = Some(response);
            },
            other => panic!("unexpected response id {other:?}"),
        }
    }
    let convert_resp = convert_resp.unwrap();
    assert_eq!(
        convert_resp["result"]["isError"].as_bool(),
        Some(false),
        "convert retry should eventually succeed; got: {convert_resp}; events: {:?}",
        http.events.lock().unwrap()
    );
    let notebooks_resp = notebooks_resp.unwrap();
    assert_eq!(
        notebooks_resp["result"]["isError"].as_bool(),
        Some(false),
        "notebooks should succeed after the guard releases; got: {notebooks_resp}"
    );
    let notebooks_at = notebooks_at.unwrap();
    assert!(
        notebooks_at > fetch2_at,
        "notebooks ran before the retry attempt even launched          (guard lapsed across backoff): notebooks {notebooks_at:?}, fetch2 {fetch2_at:?}"
    );
}
