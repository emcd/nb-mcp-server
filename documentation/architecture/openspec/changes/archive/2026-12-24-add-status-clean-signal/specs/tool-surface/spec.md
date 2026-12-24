## ADDED Requirements

### Requirement: Status output contract
The system SHALL render notebook worktree status identically on
both surfaces. When the notebook worktree is dirty, porcelain
status lines SHALL pass through unchanged, including the
upstream index-only reconciliation annotation. When the
worktree is healthy (empty porcelain), the result SHALL be the
owned clean signal `<notebook>: clean` naming the resolved
notebook (per-command notebook override wins over the
server-configured default). A missing notebook SHALL fail with
the existing typed not-found behavior and SHALL create nothing.
`status` SHALL report per-notebook worktree state only.

#### Scenario: Clean signal with server default label
- **WHEN** a client calls `status` without a notebook argument on a healthy notebook
- **THEN** both surfaces return `<default-notebook>: clean`

#### Scenario: Clean signal with explicit override label
- **WHEN** a client calls `status` with an explicit healthy notebook argument
- **THEN** both surfaces return `<override-notebook>: clean`

#### Scenario: Dirty pass-through
- **WHEN** the notebook worktree has modified or untracked paths
- **THEN** the porcelain lines pass through unchanged on both surfaces

#### Scenario: Index-only annotation pass-through
- **WHEN** only `.index` reconciliation is pending
- **THEN** the upstream annotation passes through unchanged

#### Scenario: Missing notebook creates nothing
- **WHEN** a client calls `status` for a notebook that does not exist
- **THEN** the call fails typed not-found and no notebook directory is created
