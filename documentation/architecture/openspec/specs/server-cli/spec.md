# server-cli Specification

## Purpose
Define the command-line behavior used to inspect and launch the nb MCP server.
## Requirements
### Requirement: Version flag
The system SHALL provide a `--version` CLI flag that prints the nb-mcp version
and exits successfully without starting the server.

#### Scenario: Version output
- **WHEN** a user invokes `nb-mcp --version`
- **THEN** the version is printed to stdout
- **AND** the process exits with status code 0

### Requirement: Signing policy surface
The system SHALL expose signing as opt-out policy: `--allow-commit-signing`
flag and `NB_MCP_ALLOW_COMMIT_SIGNING` env var, mapped to `false` on the
`nb-api` `disable_commit_signatures` field (default `true` preserves
explicit suppression byte-identically). The retired
`--no-commit-signing` flag SHALL NOT exist; unknown args are ignored per
the forward-compatibility catch-all, so stale fleet configs keep working.
The server SHALL never write signing configuration to repository git
config in either mode; repo-local LFS installation under its own
opt-in is a separate, explicitly requested write.

#### Scenario: Signing help
- **WHEN** a user invokes `nb-mcp --help`
- **THEN** `--allow-commit-signing` is listed as opt-out and no
  disablement option is present

#### Scenario: Default preserves library suppression
- **WHEN** the server starts without `--allow-commit-signing`
- **THEN** library checkpoint commits keep the native `--no-gpg-sign` argv byte-identically; pre-existing repository signing config mutated by the retired flag is left untouched, not reverted

#### Scenario: Unknown signing flag ignored
- **WHEN** a user passes the retired signing-disable flag
- **THEN** startup ignores it per the forward-compatibility catch-all
  (unknown args never fail startup), so fleet configs carrying the
  retired flag keep working

### Requirement: Network policy surface
The system SHALL expose `--allow-network` flag and `NB_MCP_ALLOW_NETWORK`
env var mapped to `access_network` (default `false`). When disabled, URL
import SHALL refuse before any DNS, connection, or TLS activity.

#### Scenario: Network disabled by default
- **WHEN** a user invokes `nb-mcp --help`
- **THEN** `--allow-network` is listed as opt-in network access

### Requirement: LFS policy surface
The system SHALL expose `--initialize-lfs` and
`NB_MCP_INITIALIZE_LFS`, plus `--allow-nontextual-without-lfs` and
`NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS`, propagated to the upstream LFS
switches (both default false).

#### Scenario: LFS switches in help
- **WHEN** a user invokes `nb-mcp --help`
- **THEN** both LFS switches are listed as opt-in

### Requirement: Trusted-URL deployment contract
Supported deployments SHALL either restrict URL selection to trusted
sources or enforce destination policy on every actual connection —
including redirects and DNS results — outside the library. The
`--allow-network` switch is feature consent only and SHALL NOT be
presented as a destination policy.

#### Scenario: Network gate is not a policy
- **WHEN** a deployment enables network access for untrusted URL selection without per-connection destination enforcement
- **THEN** the deployment is unsupported and release documentation must say so

### Requirement: Conversion host coordination
The server SHALL serialize tool dispatch behind one lock held for the
whole call on both surfaces, so no subprocess launch (git, rc-shell
evaluation, or host launches) overlaps a converter spawn window.
Conversion calls SHALL run shielded through observable library return,
including cancellation of the requesting MCP call; the serialization
guarantee covers the spawn window only and does not prove retirement.
Exclusive reaping remains a process invariant until actual child
retirement, including after the library call returns and after its
future is dropped: the server SHALL NOT reap foreign children (no
wildcard `waitpid(-1)`, no SIGCHLD ignore/`SA_NOCLDWAIT`), SHALL NOT
retain forked workers holding inherited descriptors during conversion,
and SHALL NOT register incompatible `pthread_atfork` handlers.
Unsupported host configurations (foreign reaping, incompatible
atfork handlers, retaining fork workers) are documented as
unsupported for conversion rather than silently tolerated.

#### Scenario: Concurrent calls serialize around conversion
- **WHEN** a convert import and another tool call are issued concurrently
- **THEN** exactly one dispatch runs at a time and no launch overlaps the converter spawn window

#### Scenario: Cancelled conversion stays serialized through return
- **WHEN** a client cancels a conversion call in flight
- **THEN** dispatch remains serialized until the library call returns observably (including cancellation), with exclusive reaping continuing as a process invariant afterward regardless of detached reaper lifetime

### Requirement: Store selection surface
The system SHALL expose `--nbrc-mode` flag and `NB_MCP_NBRC_MODE` env
var with values `ignore|parse|evaluate` (default `parse` picked),
propagated to the `nb-api` `nbrc_mode` policy. A recognized mode flag
or env var with a missing or invalid value SHALL reject startup with
guidance and SHALL NOT silently select any mode, execution included.

#### Scenario: Mode selection
- **WHEN** a user passes `--nbrc-mode parse`
- **THEN** the server resolves stores under parse semantics for all
  subsequent calls

#### Scenario: Invalid mode value rejected
- **WHEN** the mode flag or env var carries an unrecognized value
- **THEN** startup fails typed naming the expected values, with no store resolved under a silently substituted mode

#### Scenario: Missing mode value rejected
- **WHEN** `--nbrc-mode` is passed without a value
- **THEN** startup fails typed instead of ignoring the flag or defaulting silently

### Requirement: Published nb-api dependency
The system SHALL depend on `nb-api` via a compatible crates.io published
version only, without a path dependency, so builds resolve the published
crate exactly as released. The manifest declares a compatible version
floor; `Cargo.lock` pins the exact resolution.

#### Scenario: Dependency declaration
- **WHEN** a consumer reads `nb-mcp-server/Cargo.toml`
- **THEN** the `nb-api` dependency specifies a compatible published
  version without a `path` field

#### Scenario: Build resolves published crate
- **WHEN** `cargo build` is run in `nb-mcp-server`
- **THEN** it resolves `nb-api` from crates.io and compiles successfully

#### Scenario: Tests pass with published crate
- **WHEN** `cargo test` is run in `nb-mcp-server`
- **THEN** it resolves `nb-api` from crates.io — including the
  dev-dependency with its `testing` feature — and all tests pass
