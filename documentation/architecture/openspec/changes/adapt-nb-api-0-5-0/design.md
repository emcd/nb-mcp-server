## Context

`nb-mcp-server` 0.17.0 shells its five listing surfaces through `nb-api`
0.4.6 verbatim `String` methods. `nb-api 0.5.0` deletes those methods, ships
typed `Vec<ListEntry>` replacements with native scope semantics, reworks
`import_note`, and replaces store selection with `nbrc_mode`. The upstream
`nb-mcp-audit.md` (archived, verified byte-identical) gives per-call-site
deltas; all seven scoping questions are answered by nb-api-o. Sibling context:
`todos/mcp/63` (title-based show alignment) was gated on exactly this native
cutover, and the `live-nb` custom-CI gates from the 0.11.0 template sync stay
green throughout (hermetic 47 + live-nb 81).

## Goals / Non-Goals

**Goals:**
- Migrate every retired surface with zero fleet-contract regressions
  (empty signals, `WrongKind` translation, fingerprint guards intact).
- Settle the three breaking surfaces (`convert`, URL import,
  `--no-commit-signing`) in `0.18.0` with changelog + Coordinator notice.
- Land 63's precedence pinning on the single-call `show_note` path.
- Keep both CI lanes green (shared hermetic + custom live-nb).

**Non-Goals:**
- New MCP tools (no `delete_folder`, no `classify` tool — ideas notes stand).
- Recursive notes listing (typed `list` is one level; no MCP-side walk
  unless regressions demand it).
- Touching the template-owned CI/workflow layer.

## Decisions

- **ListEntry rendering stays text-per-line** (why: minimal envelope break —
  tools keep returning `String`, one `selector | path | kind | #id` line per
  entry, empty scope renders the owned empty signal). Alternative (structured
  JSON arrays) rejected: larger surface break for zero fleet ask.
- **`tasks` adopts `list_tasks_detailed`** (why: 0.5.1 `TaskEntry` carries
  text and state plus a raw-bytes snapshot fingerprint, closing the parity
  gap upstream without forking the uniform `ListEntry` shape). No per-entry
  re-read; the snapshot fingerprint is never rendered or accepted as a
  document fingerprint, preserving the re-read-before-mutation invariant.
- **Import joins the commit-outcome family** (why: `CommitOutcome` shape is
  identical to every other writer, so `outcome_result` rendering applies
  unchanged; `ops[0]` placement text names the mangled destination).
  `convert` threads to `import_url` only — local files ignore it
  (nb parity); URL callers get a refusal naming `--allow-network`
  when disabled, and conversion failures surface sanitized
  `ConvertFailed` categories. Conversion shipped in 0.5.2 as guarded
  sandboxed pandoc exec (exec-if-available, as refined upstream),
  lifting the operator hold; resolved for macOS/glibc in 0.5.3 via
  direct fork+execve launch (api/23 shipped; qualified Unix targets
  convert, unqualified targets refuse `spawn_failed` pre-fork);
  URL fetch shipped in 0.5.1 behind `access_network` (default-deny,
  same admission pipeline, bounded fetch, sanitized `FetchFailed`) —
  wired here via `--allow-network`; dispatch routes URL-shaped sources
  to `import_url`, everything else to `import_note`. Textual admission requires a
  Text-classified destination plus valid UTF-8; binary outcomes carry
  no fingerprint (omitted by the outcome renderer); collision refusal
  may leave a newly ensured notebook in place with no note committed.
  Local imports
  are bounded at 10 MiB upstream (textual included; over-cap refuses
  typed before creating anything) — recorded delta flagged for the
  0.18.0 changelog.
- **Non-textual admission + LFS ride one upstream combined change**
  (operator-accepted 2026-12-18): `initialize_lfs` creation-only
  opt-in (guarded exec-if-available, managed comment-marked
  `.gitattributes` block; opted-in creation with absent git-lfs
  refuses typed creating nothing, per shipped 0.5.4 semantics)
  and `allow_nontextual_without_lfs` explicit override; admission iff
  LFS-backed for path/type or allowed, ≤10 MiB, symlink
  follow-and-admit. MCP propagates switches only. Shipped in 0.5.4
  as one combined change, as accepted.
- **Search query language is regex by default** (operator ruling,
  upstream api/22): ERE approximated via the Rust regex crate,
  invalid pattern typed sanitized error, case-insensitive per-file
  Any/All over the parsed haystack; known syntax deltas
  (backrefs/lookahead, leftmost corners) enumerated normatively
  upstream. Shipped in 0.5.4: notes search passes (Regex, true)
  mirroring `nb search`; line search passes (Literal, false),
  preserving former line-search semantics for accepted patterns.
  Compile-size overflow refuses `InvalidSearchPattern` under either
  syntax, literals included. Compile failures
  (invalid regex or size overflow, either syntax) surface as typed
  `InvalidSearchPattern` before store access.
- **Server-wide dispatch serialization carries upstream host
  contracts** (why: conversion launch obligations — exclusive
  converter-child reaping, macOS launch coordination prohibiting any
  overlapping subprocess launch during converter spawn including
  concurrent git launches and EvaluateNbrc shell execution,
  `pthread_atfork` compatibility — cannot be met by an uncoordinated
  concurrent dispatcher; every NbClient call can spawn git and,
  under evaluate, caller shell code). Pin: one async dispatch lock
  held for the whole tool call on both surfaces, covering git
  launches and rc evaluation inside library calls; convert calls
  run shielded through observable library return (including
  requesting-call cancellation); grace bounds caller wait only and
  proves no retirement — exclusive reaping remains a process
  invariant until actual retirement, including after return, and
  serialization guarantees only non-overlap of the spawn window.
  Host retains upstream obligations: no retaining fork workers
  during conversion, fork-safe signal-neutral atfork handlers (or
  none). Windows guarantee rests on no overlapping
  inherit-sensitive windows across library calls (serialization),
  not on stdio piping alone.
- **Trusted-URL deployment contract** (why: `--allow-network` is
  consent to fetch, not a destination policy): supported
  deployments either restrict URL selection to trusted sources or
  enforce destination policy on every actual connection including
  redirects and DNS results, outside the library. Stated in tool
  help, README, and specs; default remains deny.
- **BREAKING** signing flag polarity flips to opt-out: retire
  `--no-commit-signing`; add `--allow-commit-signing` (+
  `NB_MCP_ALLOW_COMMIT_SIGNING`) mapping to
  `disable_commit_signatures=false`; default `true` preserves today's
  library checkpoint argv
  byte-identically (`--no-gpg-sign`); the retired flag also mutated
  existing repo configuration, which removal does not undo —
  previously flagged repos retain that config until owners change
  it. The
  `git_signing` module (server-side signing-config writes) is deleted in
  both modes — deferral means the library omits `--no-gpg-sign` and
  writes no signing configuration (repo-local LFS installation under
  its separate opt-in excepted). Old flag dropped from both dev-server configs;
  parser ignores unknown args meanwhile, so stale fleet configs
  degrade gracefully. (why: explicit boolean policy, no dangling
  no-op; default behavior unchanged, control restored to operators
  who want their usual signing.)
- Store selection exposes `--nbrc-mode` (`ignore|parse|evaluate`,
  default `parse` picked) plus `NB_MCP_NBRC_MODE`: precedence fix
  (rc consulted before `NB_DIR` under parse/evaluate) is
  non-negotiable; `NB_DIR`-wins gone under every mode. Fallback
  matrix: parse warn-and-default-store for undeterminable rc,
  missing rc absent→fallthrough, unreadable/invalid rc hard-errors
  typed naming path; evaluate shares missing/unreadable contract
  before sourcing; ignore never reads rc and uses nonempty explicit
  seed else default. Missing/invalid mode values (CLI or env) reject
  startup — never silently select execution. (why parse default:
  upstream library default, precedence parity without execution;
  dynamic rc files opt into evaluate explicitly. Knob is honest
  configurability; strict parsing prevents silent mode fallback.)
  README documents matrix, no-cache immediacy, sandbox note.
- **63 preserves the single `show_note` call** (why: classify-then-read
  splits one gate/store resolution into two, loses embedded notebook
  qualifiers, and opens a race window uncached rc evaluation makes
  observable; released `show_note` already resolves exact → numeric
  with dead fallthrough → root title under one gate). 63 is
  verify-plus-pin: precedence, qualified selectors, shadow/dead
  slots, typed folder errors on both surfaces; code changes only
  if a divergence surfaces. Edit paths already mirror precedence.

## Risks / Trade-offs

- [Breaking fleet clients rely on `convert`/URL import/signing flag] →
  0.18.0 minor bump, CHANGELOG entries naming each removal with the
  replacement path, Coordinator release notice.
- [Empty-signal regressions (doc-o's `0 tasks.` contract)] → keep literal
  signals in our layer; add regression tests asserting exact empty text
  per listing before touching renderers.
- [`ListEntry.numeric_id: None` for unindexed content] → renderers must
  handle absent ids (no id column, not `0`); regression with an unindexed
  file in the live-nb suite.
- [`TaskEntry.fingerprint` mistaken for a document fingerprint] →
  never rendered as one and never accepted by edit paths; docs call out
  the read-model-vs-actionable contract explicitly.
- [Trusted-URL caveat] → `--allow-network` is an operator-level
  consent switch (server config, not tool input); README/help state
  URLs must come from trusted sources and destination policy beyond
  the initial check is the deployer's.
- [Textual local imports over 10 MiB now refuse upstream] →
  deliberate upstream bound recorded in 0.18.0 changelog; MCP
  diagnostic names the cap. Flagged to operator as the one new
  admission bound beyond prior design.
- [Case-folding edge changes] → Unicode simple folding upstream;
  folding-edge queries (e.g. `İ` class) can differ from former
  `to_lowercase` behavior. Recorded in search deltas.
- [Dispatch serialization bounds throughput] → one concurrent tool
  call at a time; accepted for host-contract correctness (clients
  are overwhelmingly sequential; notebook gate already serializes
  writes).
- [Parse-default undeterminable rc warns and falls back] → a dynamic
  rc misread lands on the default store with a warning; operators
  needing exact shell semantics opt into evaluate explicitly.
- [rc executes caller code in-process under EvaluateNbrc] → surfaced as
  a security consideration (sandbox rc sources), not just a docs line.

## Migration Plan

1. Implement per tasks.md (renderers → import → signing removal → nbrc →
   63 pin-tests → harness migration → docs).
2. Validate: `cargo fmt --check`, both clippy flavors, nextest without/with
   `live-nb`, doctests, `cargo package`, linecheck.
3. Findings-first Tier-1 review (Reviewer General, hash-bound approvals);
   fixups held unsquashed until final approval.
4. QA green on the release commit, then `v0.18.0` tag + crates.io (explicit
   human approval at tag; tag push auto-triggers release).

## Open Questions

(none blocking — all upstream gates resolved: api/23 in 0.5.3;
api/21+api/24 and api/22 in 0.5.4 (2026-12-20).
`nth` verified structural in 0.5 source, quirk doc retained.
Conversion tests: fidelity round-trip where pandoc 2.15+ exists;
refusal-path asserted where exec is unavailable; macOS runs the
fidelity path from 0.5.3.)
