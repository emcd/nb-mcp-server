## Why

The synced `nb-api` capability spec is a mirror of the upstream crate's
surface, carried forward since the nb-api extraction from this repository.
It has drifted from the shipped boundary twice in succession: it still
requires the removed `classify` and `_typed` method names, forbids the plain
names shipped in nb-api 0.6.0, and says nothing about the 0.6.1 cross-process
lock — generating standing reconciliation debt (`todos/mcp/71`) on every
upstream adapt. The one consumer-owned rule it carries (published crates.io
dependency only, no path dependency) does not justify maintaining a duplicate
of upstream's normative spec.

## What Changes

- **BREAKING** (spec surface): remove the `nb-api` capability spec from the
  main specs entirely. Future nb-api adaptations are dispositioned by their
  own adapt changes and changelog breaking-change notes, as they already are
  in practice (e.g. the 0.6.0 adapt in 0.18.1), without a permanent local
  mirror to keep in sync.
- Salvage the published-dependency rule into the `server-cli` capability as
  a new requirement, so the consumer-owned boundary is preserved there.
- No code, tool schema, or behavior changes. Archived changes keep their
  historical synced copies untouched.
- This supersedes the reconcile direction recorded in `reviews/22` by
  explicit operator decision (2026-12-27): retire, not re-sync.

## Capabilities

### New Capabilities
<!-- Capabilities being introduced. Each becomes a new specs/<name>/spec.md -->
- (none)

### Modified Capabilities
<!-- Existing capabilities whose REQUIREMENTS are changing -->
- `nb-api`: capability removed entirely (delta records every requirement as REMOVED)
- `server-cli`: gains a published-dependency requirement (crates.io only, no path dependency on `nb-api`)

## Impact

- Specs: main spec count drops from seven to six; validation counts are
  pre-archive `--all` 7 items including this change (`--specs` 6) and
  post-archive `--all` 6, all strict-passing.
- Process: `todos/mcp/71` closes as done-via-retirement instead of
  reconciliation. Future floor bumps no longer carry a local mirror-sync
  step; the adapt proposal remains the disposition record.
- Downstream Rust consumers of the re-exported `NbClient` are unaffected:
  breaking-change notice stays changelog-driven, as in 0.18.1.
- No `src/` changes; the `Cargo.toml` dependency declaration already
  satisfies the salvaged requirement verbatim.
