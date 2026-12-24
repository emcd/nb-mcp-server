# Change: Owned clean signal for status

## Why
Since notebook status became native porcelain (`nb-api` 0.4.5,
adopted in nb-mcp-server 0.16.1), `status` on a healthy notebook
returns an empty success string. An empty diagnostic is a poor
signal for agent clients (one agent used `status` hunting for the
server version, which per-notebook status does not report). The
listing surfaces already own their empty signals (`[]`,
`0 tasks.`); status should own its healthy signal the same way.

## What Changes
- `status` renders `<notebook>: clean` (resolved notebook label;
  per-command override wins over the server-configured default)
  when worktree porcelain is empty, on both surfaces.
- Dirty porcelain and the upstream index-only reconciliation
  annotation pass through unchanged; missing notebooks keep the
  existing typed error and create nothing.
- Tool/help descriptions state the output shape (per-notebook
  worktree status only).
- The live tool-surface design entries promising "current
  notebook and stats/info" are updated to the status contract.

## Impact
- Affected specs: `tool-surface` (new status output contract).
- Affected code: `src/mcp/dispatch.rs`, `src/mcp/errors.rs`,
  `src/mcp/server.rs`, `src/mcp/help.rs`,
  `documentation/usage.md`, `CHANGELOG.md` (version 0.18.2).
- The separate reconciliation of the `nb-api` main spec to the
  shipped 0.6.0 boundary is deliberately out of scope here.
