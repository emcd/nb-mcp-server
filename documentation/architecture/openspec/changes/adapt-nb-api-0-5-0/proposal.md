STATUS: Tier-1 REVISE fixup in preparation (reviews/14); retargeted
onto nb-api 0.5.4 (released 2026-12-20; crates.io, tag v0.5.4, QA green
upstream). All hold gates discharged: api/21+api/24 binary admission
+ LFS, api/22 regex search, and api/23 direct-execve conversion all
shipped. Implementation waits on revised-proposal Tier-1 approval;
push only for QA/release after final approval plus explicit human
approval.

## Why

`nb-api 0.5.4` (released 2026-12-20 to crates.io) removes the
verbatim `String` surfaces this server still shells out through (`list_notes`,
`search_notes`, `list_tasks`, `list_folders`, `list_notebooks`), changes the
`import_note` signature, and replaces store selection with the three-mode
`nbrc_mode` policy. Staying on 0.4.6 leaves the server on retired APIs against
a backend that no longer guarantees them, and blocks `todos/mcp/63`
(title-based show alignment, gated on the native-read cutover) plus the
`nth`/nbrc follow-ups. The design is settled: the upstream audit
(`nb-mcp-audit.md`, byte-identical archived copy verified) gives
per-call-site deltas, and the four follow-up rulings (convert, URL/LFS
admission, regex search, signing DTO) are recorded. Implementation
waits on the upstream parity releases listed in STATUS.

## What Changes

- Migrate all five retired listing surfaces to their typed counterparts
  (same params): `list_notebooks` → `list_notebook_names` (sorted names
  only), `list_notes`/`search_notes`/`list_tasks`/`list_folders` → `*_typed`
  returning `Vec<ListEntry>`. Both surfaces (multiplexed + first-class)
  render a `ListEntry` listing of our own (notebooks annotated with
  the server-resolved default marker); empty scopes render our
  empty signals (`0 tasks.`, `[]`, etc. — owned by us, unchanged).
- `search` matches the `nb` query language by default: queries are
  regex (ERE approximated via the Rust regex crate upstream), invalid
  patterns fail typed and sanitized; case-insensitive per-file Any/All
  over parsed title+body; haystack/line divergences recorded upstream
  as deliberate. Shipped in 0.5.4 via `PatternSyntax` axes:
  notes search passes (Regex, true); line search passes (Literal,
  false), preserving its former semantics for accepted patterns;
  compiled-size overflow refuses `InvalidSearchPattern` under either
  syntax, literals included.
- `tasks` adopts the new detailed listing: `list_tasks_detailed` returns
  `TaskEntry` values carrying item text and open/closed state, rendered
  one line per entry with no per-entry re-read. (`TaskEntry.fingerprint`
  is a raw-bytes snapshot identity, never a document fingerprint, and is
  not rendered as one.)
- `list` stays one scope level (typed has no recursion); `todos`
  keeps native `recursive` via `list_todos(recursive=true)`; notes-level
  recursion (if ever needed) is an MCP-side scope walk, not this change.
- `import`: `convert` arg kept and threaded to `import_url`
  (guarded sandboxed pandoc exec upstream; `convert=false` retains
  0.5.1 fetch behavior under the new admission gate). Local files ignore `convert` exactly as
  `nb` does (parity). URL sources route
  to `import_url`
  behind a new server flag `--allow-network` (`access_network`, default
  false: zero network activity, refusals name the flag); fetched bytes
  route through the same local/unconverted admission path as file
  import (converted URLs commit converted content directly instead). The trusted-URL
  caveat (initial check does not authorize redirects; no untrusted URL
  selection without destination policy) is documented. Non-textual
  admission rides the upstream combined change: admitted only when
  LFS-backed for the path/type or explicitly allowed without LFS
  (10 MiB cap either way, symlink follow-and-admit); the server
  propagates `--initialize-lfs` and `--allow-nontextual-without-lfs`
  (both default false). Local imports (textual included) are bounded
  at 10 MiB upstream; over-cap sources refuse typed before creating
  anything.
- **BREAKING** `--no-commit-signing` replaced by opt-out
  `--allow-commit-signing` (plus `NB_MCP_ALLOW_COMMIT_SIGNING`), mapped
  to `disable_commit_signatures` (`false` defers to the untouched user
  git config; default `true` preserves library checkpoint suppression
  byte-identically (`--no-gpg-sign` argv; retired-flag repo-config
  mutations are not undone)). The `git_signing` module (server-side signing-config
  writes) is deleted in both modes; both dev-server configs drop the
  old flag. Unknown-flag forward-compat means stale fleet configs
  degrade gracefully meanwhile.
- Store selection exposes `--nbrc-mode` (`ignore|parse|evaluate`,
  default `parse`): rc consulted before `NB_DIR` under parse and
  evaluate (precedence fix non-negotiable); `Assign` wins. Fallback
  matrix: parse warns and uses the default store for undeterminable
  rc, missing rc falls through, unreadable/invalid rc hard-errors
  typed naming the rc path; evaluate shares the missing/unreadable
  contract before sourcing; ignore never reads rc and uses the
  nonempty explicit `NB_DIR` seed else default. Missing/invalid mode
  values (flag or env) reject startup, never silently selecting
  execution. No rc caching. README precedence section rewritten
  (env-wins note gone); rc sandbox note surfaced, not buried.
- `show` contract alignment for `todos/mcp/63` preserves the single
  `show_note` call (one gate/store resolution: exact path, then
  numeric with dead-slot fallthrough, then root-scope exact title;
  qualified selectors preserved end-to-end) and pins precedence,
  shadow/dead slots, and typed folder errors on both surfaces.
  No classify-then-read split.
- Floor raised to `nb-api 0.5.4`; test harness migrates to
  `new_hermetic` (stdio shim suites) / `new_nb_wrapper` (real-nb suite
  with `NB_API_TEST_NB`). The `nth` out-of-range silent noop is
  verified structural in 0.5 (no error by design) and stays documented
  as a known quirk.
- Release as `0.18.0` (breaking tool behavior).

## Capabilities

### New Capabilities

(none — no new tools; all changes are requirement deltas on existing
capabilities.)

### Modified Capabilities

- `tool-surface`: listing output shapes (scoped `ListEntry`
  renderings for notebooks/list/search/folders; `todos` stays JSON
  `TodoSummary`; `tasks` uses detailed `TaskEntry`), empty signals,
  **BREAKING** import contract (convert retained and wired, URL
  network-gated, LFS admission, commit-outcome envelope), single-call
  `show_note` precedence pinning for 63. Sync order: archive+sync
  `adapt-nb-api-0-4-0` first, then `add-todos-tool`, reconciling this
  replacement last against their combined Tool surface text and
  preserving direct-only tools, line envelopes, and todos parity
  (adds no tools).
- `notebook-resolution`: store selection via `--nbrc-mode`
  (`ignore|parse|evaluate`, default `parse`; rc consulted before
  `NB_DIR` under parse and evaluate, `NB_DIR`-as-starting-value,
  per-mode fallback matrix incl. ignore-seed and parse warn-fallback,
  missing/invalid mode values rejected, no rc caching, rc sandbox note).
- `server-cli`: `--no-commit-signing` replaced by opt-out
  `--allow-commit-signing`; new `--nbrc-mode`, `--allow-network`,
  `--initialize-lfs`, and `--allow-nontextual-without-lfs`;
  unknown-flag forward-compat preserved except recognized
  `--nbrc-mode`, whose missing/invalid values reject startup.
- `nb-api`: dependency floor `0.4.6` → `0.5.4`; typed listing
  surfaces; `import_note(&Path)` plus `import_url` behind
  `access_network` (convert wired via sandboxed pandoc exec); `Config` gains
  `disable_commit_signatures` (default true) and `access_network`
  (default false); `TaskEntry`/`list_tasks_detailed` adopted;
  non-textual admission with LFS backing and regex-default search
  shipped in 0.5.4; published-only dependency (no path dependency),
  native String wire with no `ByteString`/base64 for structured text,
  and folder `.index` + typed-error contracts preserved from
  predecessor deltas.

## Impact

- `src/mcp/dispatch.rs` (10 listing sites across both surfaces, 2
  import sites), `src/mcp/schemas.rs` (`ImportArgs`), `src/lib.rs`
  + `src/main.rs` + `src/mcp/git_signing.rs` + `src/mcp/server.rs`
  (signing removal), `src/nb.rs` re-exports, `tests/` (harness
  migration, regression updates for new output shapes, real-nb
  `live-nb` interplay), README + tool/help text (precedence,
  import, empty signals, `nth` quirk retained).
- Fleet: breaking tool changes (`convert`, URL import, signing flag)
  ship in `0.18.0`; Coordinator notified at release per standing rule.
