//! Cross-process contention regressions at the MCP boundary:
//! a busy (index.lock-held) first attempt must never authorize
//! overwriting a peer's intervening commit -- the caller's
//! fingerprint precondition survives every retry verbatim.

use std::{fs, process::Command, thread, time::Duration};

use serde_json::json;

use super::harness::*;

fn git_ok(env: &HermeticEnv, args: &[&str]) -> String {
    let mut cmd = Command::new("git");
    env.env.configure_std(&mut cmd);
    augment_child_path(&mut cmd);
    cmd.current_dir(env.notebook_dir()).args(args);
    let out = cmd.output().expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit_file(env: &HermeticEnv, rel: &str) {
    git_ok(env, &["add", rel]);
    git_ok(env, &["commit", "-m", "peer commit"]);
}

fn head_rev(env: &HermeticEnv) -> String {
    git_ok(env, &["rev-parse", "HEAD"])
}

fn add_probe_note(server: &mut McpProcess) -> (String, String, String) {
    let created = server.call_first_class("mkdir", json!({"path": "f"}));
    assert!(!is_tool_error(&created), "mkdir: {created}");
    let added = server.call_first_class(
        "add",
        json!({"folder": "f", "title": "Probe", "content": "body A\n"}),
    );
    assert!(!is_tool_error(&added), "add: {added}");
    let outcome = tool_json(&added);
    let op = &outcome["ops"][0];
    (
        op["selector"].as_str().unwrap().to_string(),
        op["path"].as_str().unwrap().to_string(),
        op["fingerprint"].as_str().unwrap().to_string(),
    )
}

/// Hold Git's index.lock, then release it from a thread after
/// ~2.6s (past the first attempt's bounded entry wait).
fn hold_index_lock_then_release(env: &HermeticEnv) {
    let lock = env.notebook_dir().join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(2600));
        let _ = fs::remove_file(lock);
    });
}

#[test]
fn busy_before_stale_preserves_typed_mismatch_and_peer_bytes() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let (selector, path, fp_a) = add_probe_note(&mut server);

    // Peer lands body B before our call starts.
    fs::write(env.notebook_dir().join(&path), "body B\n").unwrap();
    commit_file(&env, &path);
    let head_b = head_rev(&env);

    // Our attempt first hits the held lock (busy), then must
    // surface the typed stale-edit conflict -- never overwrite B.
    hold_index_lock_then_release(&env);
    let response = server.call_first_class(
        "replace_note_body",
        json!({
            "id": selector,
            "new_body": "body C stale\n",
            "fingerprint": fp_a,
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("Stale edit rejected"),
        "typed stale-edit conflict expected; got: {text}"
    );
    let on_disk = fs::read_to_string(env.notebook_dir().join(&path)).unwrap();
    assert_eq!(on_disk, "body B\n", "peer bytes must be preserved");
    assert_eq!(head_rev(&env), head_b, "HEAD must be unchanged");
}

#[test]
fn busy_then_unchanged_succeeds_on_retry() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let (selector, path, fp_a) = add_probe_note(&mut server);

    hold_index_lock_then_release(&env);
    let response = server.call_first_class(
        "replace_note_body",
        json!({
            "id": selector,
            "new_body": "body C fresh\n",
            "fingerprint": fp_a,
        }),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let outcome = tool_json(&response);
    assert_eq!(outcome["commit_created"], true);
    let on_disk = fs::read_to_string(env.notebook_dir().join(&path)).unwrap();
    assert_eq!(on_disk, "# Probe\n\nbody C fresh\n");
}
