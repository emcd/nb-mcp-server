## MODIFIED Requirements

### Requirement: Notebook resolution order
The system SHALL resolve the notebook name in this order:
1. Per-command notebook argument
2. Server configuration (`--notebook` or `NB_MCP_NOTEBOOK`)
3. Git-derived default from the master worktree path

The system SHALL NOT fall back to nb's default/current notebook.

The resolved notebook name selects a notebook NAME within the store chosen
by store selection below; it SHALL NEVER override the store itself.

#### Scenario: Explicit notebook argument
- **WHEN** a tool call includes a notebook argument
- **THEN** the system uses that notebook name
- **AND** no Git-derived fallback is used

#### Scenario: Git-derived default
- **WHEN** no notebook argument or server configuration is set
- **AND** the current working directory is within a Git repository
- **THEN** the system uses the basename of the master worktree path

### Requirement: Automatic notebook creation
When the resolved notebook does not exist, the system SHALL create it
before executing a write command, unless auto-creation is disabled.
Read-only commands SHALL NOT create a notebook: a missing notebook
fails typed `NotFound`. A write refused after the ensure step
(admission or collision failures after actual ensure/init) MAY leave
the newly created notebook in place; it SHALL NOT commit the refused change. Oversize, classification, and conversion failures occur pre-ensure and SHALL NOT create a notebook.

#### Scenario: Create missing notebook on write
- **WHEN** a write names a resolved notebook that does not exist
- **THEN** the system creates the notebook and continues the request

#### Scenario: Read of missing notebook creates nothing
- **WHEN** a read names a resolved notebook that does not exist
- **THEN** the command fails typed `NotFound` and no notebook directory is created

#### Scenario: Auto-creation disabled
- **WHEN** the notebook name is resolved
- **AND** the notebook does not exist
- **AND** auto-creation is disabled
- **THEN** the system returns an error instructing how to create or enable it

## ADDED Requirements

### Requirement: Store selection evaluates nbrc
The system SHALL select the notebook store under the configured
`nbrc_mode` (default `parse` picked): under `ignore` the rc is never
read (not even for existence) and the store is the nonempty explicit
`NB_DIR` seed else the default; under `parse` and `evaluate` the rc
(`~/.nbrc`, `$NBRC_PATH` override) is consulted before `NB_DIR` with
shell self-default semantics. Parse: `Assign` wins, undeterminable rc
warns and falls back to the default store, absent (no `NB_DIR`
mention) falls back quietly, missing rc falls through per precedence.
Evaluate shares the missing/unreadable contract before sourcing.
Unreadable or invalid-UTF-8 rc SHALL hard-error typed naming the rc
path.
The system SHALL NOT cache rc contents: edits take effect immediately.

#### Scenario: Rc assign wins
- **WHEN** the rc file assigns a store path
- **THEN** the server uses the assigned store even if `NB_DIR` is set

#### Scenario: Rc edits apply immediately
- **WHEN** the rc file changes between two tool calls
- **THEN** the second call resolves against the edited rc with no restart

#### Scenario: Missing rc falls through
- **WHEN** the rc file is missing (custom `NBRC_PATH` or default `~/.nbrc`)
- **THEN** resolution falls through per mode precedence (explicit `NB_DIR` seeding wins, else the default store)

#### Scenario: Unreadable rc hard-errors
- **WHEN** the rc file is unreadable or invalid UTF-8
- **THEN** resolution fails with a typed I/O error naming the rc path, in parse and evaluate modes

#### Scenario: Parse undeterminable rc warns and falls back
- **WHEN** parse mode cannot determine `NB_DIR` from the rc without execution (conditional, substitution, opaque dispatch)
- **THEN** resolution warns and uses the default store

#### Scenario: Ignore mode uses explicit seed only
- **WHEN** ignore mode runs with `NB_DIR` set nonempty
- **THEN** that seed is the store and the rc is never read; with an empty or unset seed the default store is used

### Requirement: Rc code execution sandbox note
The system SHALL document that rc evaluation executes caller-selected code
in-process and can launch external commands, and operators SHALL source rc
files accordingly.

#### Scenario: Sandbox guidance present
- **WHEN** an operator reads the store-location documentation
- **THEN** it states that rc files execute code and must come from trusted sources

### Requirement: LFS initialization on creation
The system SHALL, only when LFS initialization is opted in and git-lfs
is available, initialize LFS for a newly created notebook and write the
managed `.gitattributes` block for non-textual types. Opted-in creation
with absent git-lfs SHALL refuse typed, creating nothing.

#### Scenario: Opted-in creation initializes backing
- **WHEN** a notebook is created with LFS initialization enabled and git-lfs is available
- **THEN** the managed `.gitattributes` block is present and non-textual imports are backed

#### Scenario: Opted-in creation with absent git-lfs refuses
- **WHEN** LFS initialization is opted in but git-lfs is missing
- **THEN** creation refuses typed and creates nothing; without the opt-in, creation is unaffected

## REMOVED Requirements

### Requirement: Commit-signing updates
**Reason**: Signing is now library policy, not server propagation:
default `disable_commit_signatures=true` preserves explicit
suppression on library checkpoint commits (`--no-gpg-sign` argv),
while the opt-out defers to untouched user git configuration (git
signs exactly when the user's setup says so). The server no longer
propagates a signing policy into repositories; the flag, env var,
config field, and signing-configuration update path are deleted
outright.
**Migration**: Signing is opt-out policy: `--allow-commit-signing`
maps to `disable_commit_signatures=false` (defer to the untouched user
git configuration); the default preserves explicit suppression. The
server never writes signing configuration to repository git config in
either mode (repo-local LFS installation under its separate opt-in
excepted); signing settings previously mutated by the retired flag
are left untouched, not reverted.
