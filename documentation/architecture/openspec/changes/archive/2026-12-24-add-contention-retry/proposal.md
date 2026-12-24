# Change: Bounded retry for cross-process write contention

## Why
Concurrent writer processes (e.g. a fleet of per-session MCP
servers sharing one notebook) race past nb-api's point-in-time
`index.lock` entry wait and collide at staging with raw git
errors, dirty-baseline rejections, or indeterminate commits.
The durable cross-process transaction lock is upstream work;
meanwhile the MCP dispatch layer can absorb transient
contention with bounded retries and clean diagnostics.

## What Changes
- Dispatch retries `DirtyBaseline`, `IndexLockTimeout`, and
  staging `git add` index.lock collisions up to three times
  with jittered backoff, on both surfaces. Genuine conflicts
  (fingerprint/anchor/count mismatches, validation) and
  unknown-outcome errors (`IndeterminateCommit`,
  `RecoveryRequired`) are never retried.
- `replace_note_body` retries preserve the caller's
  fingerprint on every attempt; peer commits landing during
  contention surface as typed fingerprint conflicts.
- Staging index.lock collisions render as a typed busy
  diagnostic (no raw git text, no claimed wait duration), and
  the dirty-baseline hint mentions concurrent-writer clearing.

## Impact
- Affected specs: `text-first-wire` (typed error handling:
  retry policy replaces the previous no-auto-retry scenario).
- Affected code: `src/mcp/errors.rs`, `src/mcp/dispatch.rs`,
  `src/mcp/router.rs`, `src/mcp/retry.rs`, `CHANGELOG.md`
  (version 0.18.2).
