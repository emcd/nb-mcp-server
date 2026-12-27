## Context

The `nb-api` capability spec entered this repository with the proposal that
extracted the nb-api crate (`be353e5`) and was forward-synced by the 0.4.0
and 0.5.0 adapt archives. Its 66 lines comprise five requirements: four
about the upstream crate (the public method surface, a
standalone-dependency rule (`nb-api` shall not depend on `rmcp`), the
`Config` field list, and error/enum types) plus one about this consumer
(the published-dependency workflow: crates.io version only, no path
dependency).

Since the 0.5.0 sync, two upstream releases shipped here without updating
the mirror. The 0.6.0 adapt (0.18.1) inverted the surface the spec mandates
(plain names replace `_typed`; `classify` removed and verified unused), and
0.6.1 (0.18.3) added the cross-process lock the spec never mentions. Tier-1
noticed the drift during the status-clean-signal review (`reviews/22`) and
directed reconciliation as a separate change, now tracked as
`todos/mcp/71`. The operator has since decided retirement over
reconciliation (2026-12-27).

## Goals / Non-Goals

**Goals:**

- Remove the duplicated upstream mirror from the main specs so future
  adapts carry no local sync step.
- Preserve the one consumer-owned normative rule (published-only
  dependency) by relocating it to `server-cli`.
- Keep the decision auditable: this change, its Tier-1 packet, and the
  archived history record why the mirror existed and why it ended.

**Non-Goals:**

- Rewriting archives or their point-in-time synced specs.
- Changing any code, tool schema, or the `Cargo.toml` declaration (already
  compliant).
- Re-litigating upstream's own spec ownership; nb-api's repository remains
  the normative home for its API surface.

## Decisions

### D1: Retire the capability instead of reconciling it to 0.6.1

Alternatives considered:

- **Reconcile to the 0.6.0/0.6.1 boundary** (the `reviews/22` direction):
  rewrite the method list, `NoteTarget` signatures, and gate-entry/lock
  semantics. Rejected: the result is a second maintenance copy of
  upstream's spec that has already demonstrated it will drift on the next
  two releases; the disposition work it supposedly supports (flagging
  removals during adapts) demonstrably happened in the adapt proposals and
  changelog without it.
- **Retire without salvage:** rejected because the published-only rule is
  genuinely this repository's packaging policy and cheap to preserve.

### D2: Salvage target is `server-cli`, as a single added requirement

The published-dependency rule governs how this server is assembled and
released, which is `server-cli` territory. The salvaged requirement keeps
all three original scenarios: declaration (the manifest declares a
compatible published-version floor, no `path` field; `Cargo.lock` pins the
exact resolution), build resolution from crates.io, and tests-pass — the
last kept because the test build exercises the distinct dev-dependency
with its `testing` feature, which the product build does not.

### D3: Removal mechanics via REMOVED delta, archives untouched

The delta spec records all five `nb-api` requirements (four upstream
mirrors plus the relocated published-dependency rule) as REMOVED with
reasons. Sync removes the main-spec capability; archived changes retain
their historical copies as the record of what was believed at the time.
Git history likewise retains every prior version.

## Risks / Trade-offs

- [Risk] Reviewers or downstream readers lose the one-stop local record of
  the adapted upstream surface → Mitigation: adapt proposals and changelog
  breaking-change entries remain the per-release record (0.18.0/0.18.1
  precedent); the manifest floor in `Cargo.toml` plus the exact
  `Cargo.lock` resolution name the upstream version, whose own specs are
  normative.
- [Risk] Retirement reads as undoing the `reviews/22` Tier-1 direction →
  Mitigation: the packet for this change names the supersession and the
  operator decision explicitly for Tier-1 re-review.
## Migration Plan

1. Tier-1 proposal review of this change (packet in `reviews/`).
2. On approval: sync deltas (capability removed; `server-cli` gains the
   requirement) and run `openspec validate --all --strict` — pre-archive
   `--all` counts 7 items including this change while `--specs` counts 6;
   post-archive `--all` counts 6 — then archive the change in the usual
   order.
3. Close `todos/mcp/71` as done-via-retirement.
4. Rollback before sync: delete the change directory. After sync: restore
   the capability from pre-sync Git history (the REMOVED delta carries no
   requirement bodies to restore from); no code state depends on the spec
   either way.
