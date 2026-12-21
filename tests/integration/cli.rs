use std::process::Command;

use nb_api::testing::NbTestEnv;

#[test]
fn version_flag_prints_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_nb-mcp"))
        .arg("--version")
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        stdout.trim(),
        format!("nb-mcp {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_flag_prints_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_nb-mcp"))
        .arg("--help")
        .output()
        .unwrap();

    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("Usage: nb-mcp [OPTIONS]"));
    assert!(stderr.contains("--allow-commit-signing"));
    assert!(stderr.contains("--allow-network"));
    assert!(stderr.contains("--initialize-lfs"));
    assert!(stderr.contains("--allow-nontextual-without-lfs"));
    assert!(stderr.contains("--nbrc-mode"));
    assert!(stderr.contains("--allow-top-level-notes"));
    assert!(
        !stderr.contains("--no-commit-signing"),
        "retired signing flag must not be listed: {stderr}"
    );
}

fn hermetic_env() -> NbTestEnv {
    NbTestEnv::builder()
        .notebook("cli-policy-testbook")
        .build_hermetic()
        .expect("hermetic fixture initialization")
}

fn show_paths_command(env: &NbTestEnv) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nb-mcp"));
    cmd.arg("--show-paths")
        .arg("--notebook")
        .arg(env.notebook());
    env.configure_std(&mut cmd);
    augment_path(&mut cmd);
    // Scrub ambient MCP policy env; cases set overrides explicitly.
    for key in [
        "NB_MCP_ALLOW_COMMIT_SIGNING",
        "NB_MCP_ALLOW_NETWORK",
        "NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS",
        "NB_MCP_ALLOW_TOP_LEVEL_NOTES",
        "NB_MCP_INITIALIZE_LFS",
        "NB_MCP_NBRC_MODE",
        "NB_MCP_NOTEBOOK",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

/// Extend the fixture child PATH (which lists only Unix system
/// dirs plus the nb install dir) with the inherited PATH, so
/// `git` resolves on Windows runners where the fixture dirs
/// contain no git executable.
fn augment_path(cmd: &mut Command) {
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<std::path::PathBuf> =
        std::env::split_paths(&nb_api::testing::fixture_child_path())
            .collect();
    paths.extend(std::env::split_paths(&inherited));
    if let Ok(joined) = std::env::join_paths(paths) {
        cmd.env("PATH", joined);
    }
}

/// Canonical slash-normalized path key: resolves symlinks and
/// 8.3 short names (`/var` -> `/private/var`, `RUNNER~1` ->
/// long form) and strips Windows verbatim prefixes, so paths
/// printed by the binary compare equal across platforms.
fn canonical_key(path: &std::path::Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.display().to_string().replace('\\', "/");
    text.strip_prefix("//?/").unwrap_or(&text).to_string()
}

/// Slash-normalize captured output the same way (including any
/// verbatim `//?/` prefixes in printed paths).
fn slash_key(text: &str) -> String {
    text.replace('\\', "/").replace("//?/", "")
}

/// Undo Debug-escaping in error text (`"C:\\Users\\..."` ->
/// `C:\Users\...`) so verbatim path substrings match on Windows.
fn unescaped(text: &str) -> String {
    text.replace("\\\\", "\\")
}

#[test]
fn retired_no_commit_signing_flag_is_ignored() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .arg("--no-commit-signing")
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "stderr: {stderr}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let notebook_path = env.nb_dir().join(env.notebook());
    assert!(
        slash_key(&stdout).contains(&format!(
            "notebook_path: {}",
            canonical_key(&notebook_path)
        )),
        "stdout: {stdout}"
    );
}

#[test]
fn invalid_nbrc_mode_flag_value_rejects_startup() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .args(["--nbrc-mode", "bogus"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ignore, parse, evaluate"),
        "stderr should name expected values: {stderr}"
    );
}

#[test]
fn missing_nbrc_mode_flag_value_rejects_startup() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .arg("--nbrc-mode")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("--nbrc-mode requires a value"),
        "stderr: {stderr}"
    );
}

#[test]
fn invalid_nbrc_mode_env_value_rejects_startup() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .env("NB_MCP_NBRC_MODE", "bogus")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ignore, parse, evaluate"),
        "stderr should name expected values: {stderr}"
    );
}

#[test]
fn overwritten_bogus_cli_mode_still_rejects_startup() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .args(["--nbrc-mode", "bogus", "--nbrc-mode", "ignore"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ignore, parse, evaluate"),
        "stderr: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn non_utf8_env_mode_rejects_startup() {
    use std::os::unix::ffi::OsStringExt;
    let env = hermetic_env();
    let bogus = std::ffi::OsString::from_vec(b"bogus\xff".to_vec());
    let output = show_paths_command(&env)
        .env("NB_MCP_NBRC_MODE", bogus)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ignore, parse, evaluate"),
        "stderr: {stderr}"
    );
}

#[test]
fn bogus_env_mode_rejects_even_with_valid_cli_flag() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .env("NB_MCP_NBRC_MODE", "bogus")
        .args(["--nbrc-mode", "parse"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("ignore, parse, evaluate"),
        "stderr: {stderr}"
    );
}

#[test]
fn valid_nbrc_mode_env_value_is_accepted() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .env("NB_MCP_NBRC_MODE", "ignore")
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "stderr: {stderr}");
}

#[test]
fn rc_assign_wins_over_nb_dir_in_parse_mode() {
    let env = hermetic_env();
    let other = NbTestEnv::builder()
        .notebook("cli-policy-testbook")
        .build_hermetic()
        .expect("second hermetic store");
    let rc_path = env.home_dir().join(".nbrc");
    // Single-quoted assignment: the shell-based rc parser must see
    // Windows backslashes literally (unquoted escapes would be
    // consumed and mangle the path).
    std::fs::write(
        &rc_path,
        format!("NB_DIR='{}'\n", other.nb_dir().display()),
    )
    .unwrap();
    // configure_std points NB_DIR at `env`'s store; the rc assign
    // must win over that inherited NB_DIR under parse (default).
    let output = show_paths_command(&env)
        .env("NBRC_PATH", &rc_path)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "stderr: {stderr}");
    let expected = other.nb_dir().join(other.notebook());
    assert!(
        slash_key(&stdout)
            .contains(&format!("notebook_path: {}", canonical_key(&expected))),
        "rc assign should select the other store; got: {stdout}"
    );
}

#[test]
fn missing_rc_falls_through_to_nb_dir() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .env("NBRC_PATH", env.home_dir().join("absent.nbrc"))
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "stderr: {stderr}");
    let expected = env.nb_dir().join(env.notebook());
    assert!(
        slash_key(&stdout)
            .contains(&format!("notebook_path: {}", canonical_key(&expected))),
        "stdout: {stdout}"
    );
}

#[test]
fn unreadable_rc_hard_errors_naming_rc_path() {
    let env = hermetic_env();
    // A directory where an rc file is expected: read fails.
    let rc_dir = env.home_dir().join("rc-is-a-directory");
    std::fs::create_dir_all(&rc_dir).unwrap();
    let output = show_paths_command(&env)
        .env("NBRC_PATH", &rc_dir)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        unescaped(&stderr).contains(&rc_dir.display().to_string()),
        "error should name the rc path; stderr: {stderr}"
    );
}

#[test]
fn invalid_utf8_rc_hard_errors_naming_rc_path() {
    let env = hermetic_env();
    let rc_path = env.home_dir().join("invalid-utf8.nbrc");
    std::fs::write(&rc_path, [0xff, 0xfe, 0x00]).unwrap();
    let output = show_paths_command(&env)
        .env("NBRC_PATH", &rc_path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        unescaped(&stderr).contains(&rc_path.display().to_string()),
        "error should name the rc path; stderr: {stderr}"
    );
}

#[test]
fn show_paths_for_missing_notebook_fails_without_creating() {
    let env = hermetic_env();
    let output = show_paths_command(&env)
        .args(["--notebook", "cli-missing-notebook"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !env.nb_dir().join("cli-missing-notebook").exists(),
        "show-paths must not create a missing notebook"
    );
}
