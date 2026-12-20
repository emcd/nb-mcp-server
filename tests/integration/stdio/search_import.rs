//! Search regex semantics (2.5) and the import contract (3.x):
//! file/URL/binary admission, refusal kinds, conversion routing,
//! and both-surface parity.

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    process::Command,
    thread,
};

use serde_json::{Value, json};

use super::harness::*;

fn plant_note(env: &HermeticEnv, rel: &str, content: &str) {
    let path = env.notebook_dir().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn source_file(env: &HermeticEnv, name: &str, bytes: &[u8]) -> PathBuf {
    let path = env.env.working_dir().join(name);
    fs::write(&path, bytes).unwrap();
    path
}

/// Serve one HTTP response on a background thread; returns the port.
fn serve_once(body: String) -> u16 {
    serve_count(body, 1)
}

/// Serve the same HTTP response `count` times (sequential accepts).
fn serve_count(body: String, count: usize) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for _ in 0..count {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    port
}

const STUB_PANDOC_SCRIPT: &str = r#"#!/bin/bash
expected="--sandbox --from html --to markdown --wrap=preserve"
if [ "$*" != "$expected" ]; then
  echo "unexpected argv: $*" >&2
  exit 3
fi
content=$(cat)
content=${content//<h1>/# }
content=${content//<\/h1>/$'\n\n'}
content=${content//<p>/}
content=${content//<\/p>/$'\n'}
content=${content//<html>/}
content=${content//<\/html>/}
content=${content//<body>/}
content=${content//<\/body>/}
printf '%s' "$content"
"#;

const STUB_CONVERTED: &str = "# Converted Heading\n\nbody text\n";
const CONVERT_FIXTURE_HTML: &str =
    "<html><body><h1>Converted Heading</h1><p>body text</p></body></html>";

/// Install the stub `pandoc` (designated converter implementing
/// the fixed upstream argv contract) and return its directory.
#[cfg(unix)]
fn stub_pandoc_dir(env: &HermeticEnv) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = env.env.working_dir().join("stub-bin");
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("pandoc");
    fs::write(&script, STUB_PANDOC_SCRIPT).unwrap();
    let mut perms = fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script, perms).unwrap();
    dir
}

fn path_prepending(dir: &std::path::Path) -> String {
    let inherited = std::env::var("PATH").unwrap_or_default();
    format!("{}:{inherited}", dir.display())
}

fn outcome_path(response: &Value) -> String {
    tool_json(response)["ops"][0]["path"]
        .as_str()
        .unwrap()
        .to_string()
}

// ---- 2.5 search regex semantics ----

#[test]
fn search_regex_query_matches_via_regex_semantics() {
    let env = hermetic_env();
    plant_note(&env, "probe.md", "# Probe\n\nthe abc123 token\n");
    let mut server = start_server(&env);
    // `a.c` only matches through regex semantics (literal text
    // "a.c" does not appear in the note).
    let response =
        server.call_first_class("search", json!({"queries": ["a.c"]}));
    assert!(!is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("probe.md"),
        "regex query should match; got: {text}"
    );
    // Multiplexed surface agrees.
    let multiplexed = server.call_nb("nb.search", json!({"queries": ["a.c"]}));
    assert_eq!(tool_text(&multiplexed), text);
}

#[test]
fn search_literal_substring_still_matches() {
    let env = hermetic_env();
    plant_note(&env, "probe.md", "# Probe\n\nthe abc123 token\n");
    let mut server = start_server(&env);
    let response =
        server.call_first_class("search", json!({"queries": ["abc123"]}));
    assert!(!is_tool_error(&response), "response: {response}");
    assert!(tool_text(&response).contains("probe.md"));
}

#[test]
fn search_invalid_regex_fails_typed_without_results() {
    let env = hermetic_env();
    plant_note(&env, "probe.md", "# Probe\n\nbody\n");
    let mut server = start_server(&env);
    let response =
        server.call_first_class("search", json!({"queries": ["["]}));
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("Invalid search pattern"),
        "invalid pattern diagnostic; got: {text}"
    );
    assert!(
        !text.contains("probe.md"),
        "no partial results on invalid pattern; got: {text}"
    );
}

#[test]
fn search_oversized_pattern_refuses_typed() {
    let env = hermetic_env();
    plant_note(&env, "probe.md", "# Probe\n\naaaa\n");
    let mut server = start_server(&env);
    // A literal far beyond the compiled-size budget (10 MiB
    // compiled program) refuses typed under regex interpretation.
    let huge = "a".repeat(4_000_000);
    let response =
        server.call_first_class("search", json!({"queries": [huge]}));
    assert!(is_tool_error(&response), "response: {response}");
    assert!(
        tool_text(&response).contains("Invalid search pattern"),
        "oversized pattern should refuse InvalidSearchPattern; got: {}",
        tool_text(&response)
    );
}

#[test]
fn search_note_lines_oversized_literal_refuses_typed() {
    let env = hermetic_env();
    plant_note(&env, "probe.md", "# Probe\n\naaaa\n");
    let mut server = start_server(&env);
    // Compiled-size overflow refuses InvalidSearchPattern under
    // Literal syntax too (line endpoint, not just notes search).
    let huge = "a".repeat(4_000_000);
    let response = server.call_first_class(
        "search_note_lines",
        json!({
            "id": format!("{}:probe.md", TEST_NOTEBOOK),
            "pattern": huge,
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    assert!(
        tool_text(&response).contains("Invalid search pattern"),
        "oversized literal line pattern should refuse typed; got: {}",
        tool_text(&response)
    );
}

#[test]
fn search_note_lines_renders_literal_semantics() {
    let env = hermetic_env();
    plant_note(
        &env,
        "probe.md",
        "# Probe\n\nfirst a.c line\nsecond abc line\n",
    );
    let mut server = start_server(&env);
    // Line search is (Literal, false): `a.c` matches only the
    // literal dotted text, never `abc`.
    let response = server.call_first_class(
        "search_note_lines",
        json!({"id": format!("{}:probe.md", TEST_NOTEBOOK), "pattern": "a.c"}),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let hits = tool_json(&response);
    let hit_texts: Vec<&str> = hits["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect();
    assert_eq!(hit_texts, vec!["first a.c line"]);
}

// ---- 3.x import contract ----

#[test]
fn file_import_succeeds_with_commit_outcome() {
    let env = hermetic_env();
    let source =
        source_file(&env, "import-me.md", b"# Imported\n\nhello import\n");
    let mut server = start_server(&env);
    let response = server.call_first_class(
        "import",
        json!({"source": source.to_string_lossy(), "folder": "imports"}),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let outcome = tool_json(&response);
    assert_eq!(outcome["commit_created"], true);
    let op = &outcome["ops"][0];
    let path = op["path"].as_str().unwrap();
    assert!(
        path.starts_with("imports/import_me"),
        "mangled destination; got: {path}"
    );
    assert!(
        op["selector"]
            .as_str()
            .is_some_and(|s| s.starts_with(&format!("{TEST_NOTEBOOK}:"))),
        "selector qualified with notebook; got: {op}"
    );
    assert!(op["numeric_id"].as_u64().is_some());
    assert!(
        op["fingerprint"]
            .as_str()
            .is_some_and(|f| f.starts_with("b3:")),
        "textual import carries a fingerprint; got: {op}"
    );
}

#[test]
fn convert_on_local_file_is_ignored_verbatim() {
    let env = hermetic_env();
    let source = source_file(&env, "raw.html", b"<p>verbatim html</p>\n");
    let mut server = start_server(&env);
    let response = server.call_first_class(
        "import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "imports",
            "convert": true,
        }),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let path = outcome_path(&response);
    let shown = server.call_first_class(
        "show",
        json!({"id": format!("{}:{path}", TEST_NOTEBOOK)}),
    );
    assert!(!is_tool_error(&shown), "show response: {shown}");
    let body = tool_json(&shown)["body"].as_str().unwrap().to_string();
    assert!(
        body.contains("<p>verbatim html</p>"),
        "local convert must import verbatim (nb parity); got: {body:?}"
    );
}

#[test]
fn import_collision_fails_hard_and_preserves_existing() {
    let env = hermetic_env();
    let source = source_file(&env, "same.md", b"# First\n\noriginal\n");
    let mut server = start_server(&env);
    let args = json!({
        "source": source.to_string_lossy(),
        "folder": "imports",
    });
    let first = server.call_first_class("import", args.clone());
    assert!(!is_tool_error(&first), "first import: {first}");
    let second = server.call_first_class("import", args);
    assert!(is_tool_error(&second), "second import: {second}");
    let text = tool_text(&second);
    assert!(
        text.contains("collision"),
        "collision diagnostic; got: {text}"
    );
    // Existing note is unchanged.
    let shown = server.call_first_class(
        "show",
        json!({"id": format!("{}:imports/same.md", TEST_NOTEBOOK)}),
    );
    let body = tool_json(&shown)["body"].as_str().unwrap().to_string();
    assert!(
        body.contains("original"),
        "existing note preserved: {body:?}"
    );
}

#[test]
fn import_directory_refuses_typed() {
    let env = hermetic_env();
    let dir_source = env.env.working_dir().join("a-directory");
    fs::create_dir_all(&dir_source).unwrap();
    let mut server = start_server(&env);
    let response = server.call_first_class(
        "import",
        json!({
            "source": dir_source.to_string_lossy(),
            "folder": "imports",
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    assert!(
        tool_text(&response).contains("directories refused"),
        "directory refusal guidance; got: {}",
        tool_text(&response)
    );
}

#[test]
fn binary_import_refused_without_backing_or_allow() {
    let env = hermetic_env();
    let source = source_file(
        &env,
        "payload.png",
        b"\x89PNG\r\n\x1a\n\x00\x01\x02binary",
    );
    let mut server = start_server(&env);
    let response = server.call_first_class(
        "import",
        json!({"source": source.to_string_lossy(), "folder": "imports"}),
    );
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("LFS"),
        "backing refusal should name remediation; got: {text}"
    );
}

#[test]
fn binary_import_allowed_without_lfs_omits_fingerprint() {
    let env = hermetic_env();
    let source = source_file(
        &env,
        "payload.png",
        b"\x89PNG\r\n\x1a\n\x00\x01\x02binary",
    );
    let mut server =
        start_server_with_args(&env, &["--allow-nontextual-without-lfs"]);
    let response = server.call_first_class(
        "import",
        json!({"source": source.to_string_lossy(), "folder": "imports"}),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let op = tool_json(&response)["ops"][0].clone();
    assert!(op["path"].as_str().unwrap().ends_with("payload.png"));
    assert!(op["numeric_id"].as_u64().is_some());
    assert!(
        op.as_object().unwrap().get("fingerprint").is_none(),
        "binary outcomes omit the fingerprint field; got: {op}"
    );
}

#[test]
fn binary_import_into_lfs_initialized_notebook_is_backed() {
    if Command::new("git")
        .args(["lfs", "version"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
    } else {
        return; // git-lfs unavailable: covered-backing path is untestable here
    }
    let env = hermetic_env();
    let source = source_file(
        &env,
        "covered.png",
        b"\x89PNG\r\n\x1a\n\x00\x01\x02binary",
    );
    let mut server = start_server_allow_create(&env, &["--initialize-lfs"]);
    let response = server.call_first_class(
        "import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "imports",
            "notebook": "lfs-fresh-notebook",
        }),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let fresh = env.env.nb_dir().join("lfs-fresh-notebook");
    let attrs = fs::read_to_string(fresh.join(".gitattributes")).unwrap();
    assert!(
        attrs.contains("*.png"),
        "managed .gitattributes should cover png; got: {attrs}"
    );
}

#[test]
fn binary_import_uncovered_destination_refuses_with_initialize_lfs() {
    if Command::new("git")
        .args(["lfs", "version"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
    } else {
        return;
    }
    let env = hermetic_env();
    let source =
        source_file(&env, "payload.xyzq", b"\x00\x01\x02\x03binary-bytes");
    let mut server = start_server_allow_create(&env, &["--initialize-lfs"]);
    let response = server.call_first_class(
        "import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "imports",
            "notebook": "lfs-fresh-uncovered",
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    assert!(
        tool_text(&response).contains("LFS"),
        "uncovered refusal names LFS remediation; got: {}",
        tool_text(&response)
    );
    assert!(
        !env.env.nb_dir().join("lfs-fresh-uncovered").exists(),
        "uncovered refusal is pre-ensure: no notebook created"
    );
}

#[cfg(unix)]
#[test]
fn symlink_import_follows_target_under_link_name() {
    let env = hermetic_env();
    let target =
        source_file(&env, "real-content.md", b"# Linked\n\nvia symlink\n");
    let link = env.env.working_dir().join("alias-name.md");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let mut server = start_server(&env);
    let response = server.call_first_class(
        "import",
        json!({"source": link.to_string_lossy(), "folder": "imports"}),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let path = outcome_path(&response);
    assert!(
        path.ends_with("alias_name.md"),
        "link basename names the destination; got: {path}"
    );
}

#[test]
fn oversized_textual_import_refuses_before_creation() {
    let env = hermetic_env();
    let big = vec![b'a'; 10 * 1024 * 1024 + 1];
    let source = source_file(&env, "huge.md", &big);
    // Creation enabled: the refusal must come from the pre-ensure
    // oversize check, not from disabled auto-creation.
    let mut server = start_server_allow_create(&env, &[]);
    let response = server.call_first_class(
        "import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "imports",
            "notebook": "oversize-fresh-notebook",
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("10 MiB"),
        "oversize refusal names the cap; got: {text}"
    );
    assert!(
        !env.env.nb_dir().join("oversize-fresh-notebook").exists(),
        "oversize is enforced pre-ensure: no notebook created"
    );
}

#[test]
fn url_import_refused_when_network_disabled_on_both_surfaces() {
    // Bound loopback listener proves the refusal happens before
    // any connection attempt (deterministic no-launch fixture);
    // the harness scrubs ambient NB_MCP_ALLOW_NETWORK.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let env = hermetic_env();
    let mut server = start_server(&env);
    let args = json!({
        "source": format!("http://127.0.0.1:{port}/page.md"),
        "folder": "imports",
    });
    let first_class = server.call_first_class("import", args.clone());
    assert!(is_tool_error(&first_class), "response: {first_class}");
    assert!(tool_text(&first_class).contains("--allow-network"));
    let multiplexed = server.call_nb("nb.import", args);
    assert!(is_tool_error(&multiplexed), "response: {multiplexed}");
    assert!(tool_text(&multiplexed).contains("--allow-network"));
    listener.set_nonblocking(true).unwrap();
    match listener.accept() {
        Ok(_) => panic!("network-disabled import must not connect"),
        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {},
        Err(err) => panic!("unexpected listener error: {err}"),
    }
}

#[test]
fn url_import_unconverted_succeeds_when_network_enabled() {
    let env = hermetic_env();
    let port = serve_once("# Fetched\n\nremote body\n".to_string());
    let mut server = start_server_with_args(&env, &["--allow-network"]);
    let response = server.call_first_class(
        "import",
        json!({
            "source": format!("http://127.0.0.1:{port}/fetched-page.md"),
            "folder": "imports",
        }),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let path = outcome_path(&response);
    let shown = server.call_first_class(
        "show",
        json!({"id": format!("{}:{path}", TEST_NOTEBOOK)}),
    );
    let body = tool_json(&shown)["body"].as_str().unwrap().to_string();
    assert!(
        body.contains("remote body"),
        "fetched body landed: {body:?}"
    );
}

#[test]
fn url_import_env_var_enables_network_without_flag() {
    let env = hermetic_env();
    let port = serve_once("# Via Env\n\nenv body\n".to_string());
    let mut server =
        start_server_with_env(&env, &[], &[("NB_MCP_ALLOW_NETWORK", "true")]);
    let response = server.call_first_class(
        "import",
        json!({
            "source": format!("http://127.0.0.1:{port}/env-page.md"),
            "folder": "imports",
        }),
    );
    assert!(!is_tool_error(&response), "response: {response}");
}

#[cfg(unix)]
#[test]
fn url_import_convert_commits_converter_bytes() {
    // Designated stub converter: pin the exact converted bytes
    // committed for a URL source, including under a
    // binary-classified filename override (direct committed-content
    // path: no destination classification or binary admission).
    let env = hermetic_env();
    let stub_dir = stub_pandoc_dir(&env);
    let path_env = path_prepending(&stub_dir);
    let port = serve_once(CONVERT_FIXTURE_HTML.to_string());
    let mut server = start_server_with_env(
        &env,
        &["--allow-network"],
        &[("PATH", &path_env)],
    );
    let response = server.call_first_class(
        "import",
        json!({
            "source": format!("http://127.0.0.1:{port}/page.html"),
            "folder": "imports",
            "filename": "converted.png",
            "convert": true,
        }),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let path = outcome_path(&response);
    assert!(path.ends_with("converted.png"), "got: {path}");
    let landed = fs::read(env.notebook_dir().join(&path)).unwrap();
    assert_eq!(
        String::from_utf8(landed).unwrap(),
        STUB_CONVERTED,
        "converted bytes must land verbatim"
    );
}

#[test]
fn url_import_convert_refuses_sanitized_without_converter() {
    // Distinct unavailable fixture: child PATH contains no pandoc
    // (conversion resolves and fails before any git/commit work).
    let env = hermetic_env();
    let empty_bin = env.env.working_dir().join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let port = serve_once(CONVERT_FIXTURE_HTML.to_string());
    let empty_path = empty_bin.to_string_lossy().into_owned();
    let mut server = start_server_with_env(
        &env,
        &["--allow-network"],
        &[("PATH", empty_path.as_str())],
    );
    let response = server.call_first_class(
        "import",
        json!({
            "source": format!("http://127.0.0.1:{port}/page.html"),
            "folder": "imports",
            "convert": true,
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("Conversion failed") && text.contains("pandoc_missing"),
        "sanitized missing-converter diagnostic; got: {text}"
    );
    assert!(
        text.contains("2.15"),
        "remediation names sandbox-capable pandoc; got: {text}"
    );
    assert!(
        !text.contains("LFS-backed")
            && !text.contains("non-textual import requires"),
        "converted path must not classify destinations; got: {text}"
    );
    assert!(
        !env.notebook_dir().join("imports/page.html").exists(),
        "failed conversion commits nothing"
    );
}

#[cfg(unix)]
#[test]
fn url_import_convert_designated_real_pandoc() {
    // Designated supported-converter run: only executes when the
    // operator/CI designates a pandoc via NB_MCP_TEST_PANDOC — an
    // absolute path to the executable (or a directory containing a
    // concrete `pandoc`). The designation is validated (absolute,
    // named pandoc, present, version >= 2.15 for sandbox support)
    // and bound: the child PATH is prefixed with a directory whose
    // `pandoc` symlink resolves to exactly that executable, so the
    // server cannot silently qualify a different ambient binary.
    let Ok(designated) = std::env::var("NB_MCP_TEST_PANDOC") else {
        return;
    };
    let designated_path = PathBuf::from(&designated);
    assert!(
        designated_path.is_absolute(),
        "NB_MCP_TEST_PANDOC must be an absolute path: {designated}"
    );
    let candidate = if designated_path.is_dir() {
        designated_path.join("pandoc")
    } else {
        designated_path
    };
    assert_eq!(
        candidate.file_name().and_then(|n| n.to_str()),
        Some("pandoc"),
        "designated converter must be named pandoc: {}",
        candidate.display()
    );
    assert!(
        candidate.is_file(),
        "designated pandoc is not a file: {}",
        candidate.display()
    );
    let version_out = Command::new(&candidate)
        .arg("--version")
        .output()
        .expect("run designated pandoc --version");
    assert!(
        version_out.status.success(),
        "designated pandoc --version failed: {}",
        String::from_utf8_lossy(&version_out.stderr)
    );
    let version_text = String::from_utf8_lossy(&version_out.stdout);
    let version_token = version_text
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_string();
    let mut parts = version_token.split('.');
    let major: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let minor: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    assert!(
        (major, minor) >= (2, 15),
        "designated pandoc must be sandbox-capable (>= 2.15), got: {version_text}"
    );

    let env = hermetic_env();
    let bind_dir = env.env.working_dir().join("designated-bin");
    fs::create_dir_all(&bind_dir).unwrap();
    std::os::unix::fs::symlink(&candidate, bind_dir.join("pandoc")).unwrap();
    let path_env = path_prepending(&bind_dir);
    let port = serve_once(CONVERT_FIXTURE_HTML.to_string());
    let mut server = start_server_with_env(
        &env,
        &["--allow-network"],
        &[("PATH", &path_env)],
    );
    let response = server.call_first_class(
        "import",
        json!({
            "source": format!("http://127.0.0.1:{port}/page.html"),
            "folder": "imports",
            "filename": "converted.png",
            "convert": true,
        }),
    );
    assert!(
        !is_tool_error(&response),
        "designated pandoc conversion should succeed; got: {response}"
    );
    let path = outcome_path(&response);
    assert!(path.ends_with("converted.png"), "got: {path}");
    let landed = fs::read_to_string(env.notebook_dir().join(&path)).unwrap();
    assert_eq!(
        landed, STUB_CONVERTED,
        "whole real-pandoc output for the fixture must match exactly"
    );
}

#[cfg(unix)]
#[test]
fn import_parity_covers_convert_binary_and_collision() {
    // Task 3.5 parity beyond plain files: converted URL import,
    // binary admission, and hard collision behave identically on
    // the multiplexed and first-class surfaces.
    let env = hermetic_env();
    let stub_dir = stub_pandoc_dir(&env);
    let path_env = path_prepending(&stub_dir);
    let port = serve_count(CONVERT_FIXTURE_HTML.to_string(), 2);
    let mut server = start_server_with_env(
        &env,
        &["--allow-network", "--allow-nontextual-without-lfs"],
        &[("PATH", &path_env)],
    );

    // Binary admission (allowed): fingerprint omitted on both.
    let bin_source = source_file(
        &env,
        "parity.png",
        b"\x89PNG\r\n\x1a\n\x00\x01\x02binary",
    );
    let fc_bin = server.call_first_class(
        "import",
        json!({
            "source": bin_source.to_string_lossy(),
            "folder": "bin-first",
        }),
    );
    assert!(!is_tool_error(&fc_bin), "first-class binary: {fc_bin}");
    let mux_bin = server.call_nb(
        "nb.import",
        json!({
            "source": bin_source.to_string_lossy(),
            "folder": "bin-mux",
        }),
    );
    assert!(!is_tool_error(&mux_bin), "multiplexed binary: {mux_bin}");
    for response in [&fc_bin, &mux_bin] {
        let op = tool_json(response)["ops"][0].clone();
        assert!(op["path"].as_str().unwrap().ends_with("parity.png"));
        assert!(op["numeric_id"].as_u64().is_some());
        assert!(
            op.as_object().unwrap().get("fingerprint").is_none(),
            "binary parity outcome omits fingerprint: {op}"
        );
    }

    // Collision: re-importing to a taken destination fails hard on
    // both surfaces, existing bytes unchanged.
    let fc_hit = server.call_first_class(
        "import",
        json!({
            "source": bin_source.to_string_lossy(),
            "folder": "bin-first",
        }),
    );
    assert!(is_tool_error(&fc_hit), "first-class collision: {fc_hit}");
    assert!(tool_text(&fc_hit).contains("collision"));
    let mux_hit = server.call_nb(
        "nb.import",
        json!({
            "source": bin_source.to_string_lossy(),
            "folder": "bin-mux",
        }),
    );
    assert!(is_tool_error(&mux_hit), "multiplexed collision: {mux_hit}");
    assert!(tool_text(&mux_hit).contains("collision"));

    // Converted URL import: identical converter bytes land on both.
    let fc_conv = server.call_first_class(
        "import",
        json!({
            "source": format!("http://127.0.0.1:{port}/page.html"),
            "folder": "conv-first",
            "convert": true,
        }),
    );
    assert!(!is_tool_error(&fc_conv), "first-class convert: {fc_conv}");
    let mux_conv = server.call_nb(
        "nb.import",
        json!({
            "source": format!("http://127.0.0.1:{port}/page.html"),
            "folder": "conv-mux",
            "convert": true,
        }),
    );
    assert!(!is_tool_error(&mux_conv), "multiplexed convert: {mux_conv}");
    for response in [&fc_conv, &mux_conv] {
        let path = outcome_path(response);
        let landed =
            fs::read_to_string(env.notebook_dir().join(&path)).unwrap();
        assert_eq!(landed, STUB_CONVERTED);
    }
}

#[test]
fn import_parity_across_surfaces() {
    let env = hermetic_env();
    let source = source_file(&env, "parity.md", b"# Parity\n\nsame bytes\n");
    let mut server = start_server(&env);
    let first_class = server.call_first_class(
        "import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "via-first-class",
        }),
    );
    assert!(!is_tool_error(&first_class), "response: {first_class}");
    let multiplexed = server.call_nb(
        "nb.import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "via-multiplexed",
        }),
    );
    assert!(!is_tool_error(&multiplexed), "response: {multiplexed}");
    let a = tool_json(&first_class);
    let b = tool_json(&multiplexed);
    assert_eq!(a["commit_created"], true);
    assert_eq!(b["commit_created"], true);
    assert!(outcome_path(&first_class).ends_with("parity.md"));
    assert!(outcome_path(&multiplexed).ends_with("parity.md"));
    assert!(a["ops"][0]["fingerprint"].as_str().is_some());
    assert!(b["ops"][0]["fingerprint"].as_str().is_some());
}
