//! Hermetic stdio harness: native fixture (`NbTestEnv::new_hermetic`)
//! plus JSON-RPC helpers. The fixture initializes its notebook
//! natively (real git worktree with an initial commit), so the
//! native 0.5 read/write paths run exactly as in production with
//! zero `nb` spawns.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

use nb_api::testing::NbTestEnv;
use serde_json::{Value, json};

pub(crate) const TEST_NOTEBOOK: &str = "mcp-stdio-testbook";

/// MCP policy env vars scrubbed from spawned servers by default so
/// ambient environment cannot silently change case defaults.
pub(crate) const MCP_POLICY_ENV_VARS: &[&str] = &[
    "NB_MCP_ALLOW_COMMIT_SIGNING",
    "NB_MCP_ALLOW_NETWORK",
    "NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS",
    "NB_MCP_ALLOW_TOP_LEVEL_NOTES",
    "NB_MCP_INITIALIZE_LFS",
    "NB_MCP_NBRC_MODE",
    "NB_MCP_NOTEBOOK",
];

pub(crate) struct HermeticEnv {
    pub(crate) env: NbTestEnv,
}

impl HermeticEnv {
    pub(crate) fn notebook_dir(&self) -> PathBuf {
        self.env.nb_dir().join(self.env.notebook())
    }
}

pub(crate) struct McpProcess {
    pub(crate) child: Child,
    pub(crate) stdin: ChildStdin,
    pub(crate) stdout: BufReader<ChildStdout>,
    pub(crate) next_id: u64,
}
impl Drop for McpProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(crate) fn hermetic_env() -> HermeticEnv {
    let env = NbTestEnv::builder()
        .notebook(TEST_NOTEBOOK)
        .build_hermetic()
        .expect("hermetic fixture initialization");
    HermeticEnv { env }
}

/// Extend the fixture child PATH with the inherited PATH so
/// `git` resolves on Windows (fixture dirs list only Unix system
/// paths plus the nb install dir).
pub(crate) fn augment_child_path(cmd: &mut Command) {
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<PathBuf> =
        std::env::split_paths(&nb_api::testing::fixture_child_path())
            .collect();
    paths.extend(std::env::split_paths(&inherited));
    if let Ok(joined) = std::env::join_paths(paths) {
        cmd.env("PATH", joined);
    }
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

/// Install the stub `pandoc` (designated converter implementing
/// the fixed upstream argv contract) and return its directory.
#[cfg(unix)]
pub(crate) fn stub_pandoc_dir(env: &HermeticEnv) -> PathBuf {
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

pub(crate) fn start_server(env: &HermeticEnv) -> McpProcess {
    start_server_with_args(env, &[])
}

pub(crate) fn start_server_with_args(
    env: &HermeticEnv,
    extra_args: &[&str],
) -> McpProcess {
    start_server_inner(env, extra_args, &[], false)
}

/// Like `start_server_with_args` but with automatic notebook
/// creation enabled (creation-gated scenarios: LFS initialize).
pub(crate) fn start_server_allow_create(
    env: &HermeticEnv,
    extra_args: &[&str],
) -> McpProcess {
    start_server_inner(env, extra_args, &[], true)
}

/// Spawn with additional environment variables (policy env vars
/// such as `NB_MCP_ALLOW_NETWORK`).
pub(crate) fn start_server_with_env(
    env: &HermeticEnv,
    extra_args: &[&str],
    extra_env: &[(&str, &str)],
) -> McpProcess {
    start_server_inner(env, extra_args, extra_env, false)
}

fn start_server_inner(
    env: &HermeticEnv,
    extra_args: &[&str],
    extra_env: &[(&str, &str)],
    allow_create: bool,
) -> McpProcess {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nb-mcp"));
    cmd.arg("--notebook").arg(TEST_NOTEBOOK);
    if !allow_create {
        cmd.arg("--no-create-notebook");
    }
    cmd.args(extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    env.env.configure_std(&mut cmd);
    augment_child_path(&mut cmd);
    // Scrub ambient MCP policy input: the fixture scrubs notebook
    // and git inputs, not MCP policy env vars. Cases that exercise
    // a policy env var pass it explicitly via extra_env.
    for key in MCP_POLICY_ENV_VARS {
        cmd.env_remove(key);
    }
    for (key, value) in extra_env {
        cmd.env(key, value);
    }
    let mut child = cmd.spawn().unwrap();
    let stdin = child.stdin.take().unwrap();
    let stdout = BufReader::new(child.stdout.take().unwrap());
    let mut process = McpProcess {
        child,
        stdin,
        stdout,
        next_id: 1,
    };
    process.initialize();
    process
}

impl McpProcess {
    pub(crate) fn initialize(&mut self) {
        let response = self.request(
            "initialize",
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "nb-mcp-test", "version": "0.0.0"}
            }),
        );
        assert!(response.get("result").is_some(), "response: {response}");
        self.notification("notifications/initialized", json!({}));
    }

    pub(crate) fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        self.write_message(message);
        loop {
            let response = self.read_message();
            if response.get("id") == Some(&json!(id)) {
                return response;
            }
        }
    }

    pub(crate) fn notification(&mut self, method: &str, params: Value) {
        self.write_message(json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }));
    }

    pub(crate) fn write_message(&mut self, message: Value) {
        writeln!(self.stdin, "{}", serde_json::to_string(&message).unwrap())
            .unwrap();
        self.stdin.flush().unwrap();
    }

    pub(crate) fn read_message(&mut self) -> Value {
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).unwrap();
        assert!(read > 0, "server stdout closed");
        serde_json::from_str(line.trim()).unwrap()
    }

    pub(crate) fn call_nb(&mut self, command: &str, args: Value) -> Value {
        self.request(
            "tools/call",
            json!({
                "name": "nb",
                "arguments": {"command": command, "args": args}
            }),
        )
    }

    pub(crate) fn call_help(&mut self, query: &str) -> Value {
        self.request(
            "tools/call",
            json!({
                "name": "help",
                "arguments": {"query": query}
            }),
        )
    }

    pub(crate) fn call_first_class(
        &mut self,
        tool: &str,
        args: Value,
    ) -> Value {
        self.request(
            "tools/call",
            json!({
                "name": tool,
                "arguments": args
            }),
        )
    }

    pub(crate) fn list_tools(&mut self) -> Value {
        self.request("tools/list", json!({}))
    }
}

pub(crate) fn tool_text(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

pub(crate) fn tool_json(response: &Value) -> Value {
    let content = &response["result"]["content"][0];
    if let Some(value) = content.get("json") {
        return value.clone();
    }
    let text = content["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

pub(crate) fn is_tool_error(response: &Value) -> bool {
    response["result"]["isError"].as_bool().unwrap_or(false)
}

pub(crate) fn is_protocol_error(response: &Value) -> bool {
    response["error"].is_object()
}

pub(crate) fn is_rejection(response: &Value) -> bool {
    is_tool_error(response) || is_protocol_error(response)
}

pub(crate) fn assert_exact_text(
    surface: &str,
    response: &Value,
    expected: &str,
) {
    assert!(
        !is_rejection(response),
        "[{surface}] should succeed, got: {response}"
    );
    let output = tool_text(response);
    assert_eq!(
        output, expected,
        "[{surface}] should render exact text; got: {output:?}"
    );
}

pub(crate) fn help_description(
    server: &mut McpProcess,
    query: &str,
) -> String {
    let response = server.call_help(query);
    let help = tool_json(&response);
    help["description"].as_str().unwrap_or_default().to_string()
}
