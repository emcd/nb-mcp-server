## 1. Review

- [ ] 1.1 Tier-1 proposal review of this change (packet in `reviews/`),
  including the MCP-side bounds and the no-nb-api-change posture

## 2. Implementation

- [ ] 2.1 Register `show_image` first-class and multiplexed with typed
  schemas; route both surfaces to one handler
- [ ] 2.2 Implement paths-only routing and the bounded read: `id`
  (selector alias) + optional notebook qualified as a confined
  notebook-relative exact path (reject absolute/escaping/symlink/
  nonregular, fail-closed), stat precheck and post-read verification
  against the 524288-byte admitted-bytes limit, LFS-pointer priority,
  magic-byte verification, SVG strict-UTF-8/root-scan text path,
  header-only dimensions (`null` on unknown/truncated), `b3:` digest
  over raw bytes, pinned dual-channel block order, no success-path
  LFS-backing claim
- [ ] 2.3 Add the `show_image` hint to `show` refusals for supported
  formats only (suffix from the final path component, or the last
  suffix of the `actual_type` remainder for numeric inputs with a
  single lookup; numeric-id refusals direct callers to the
  listed/imported path); unsupported formats keep today's generic
  refusal
- [ ] 2.4 Hermetic regressions on both surfaces: raster success per
  format magic, exact-limit admission and limit+1 refusal, deterministic
  postcheck oversize unit case, LFS-pointer priority over magic,
  magic mismatch and unknown signature, truncated-header null
  dimensions, SVG metadata+XML with pinned `<svg><g></svg>` acceptance
  and non-UTF-8/non-SVG-root refusals, absolute/escaping/symlink/
  nonregular confinement refusals, missing notebook without creation,
  selector shadowing (exact path wins), qualified-input rejection,
  numeric-selector no-fallback, dotted-folder and multi-dot hints in
  path and numeric cases (last-suffix extraction, single lookup),
  unsupported-format dead-end absence in both cases,
  cross-surface parity, and no image/partial content on any failure
- [ ] 2.5 Update help texts, tool schemas/descriptions, server
  instructions, and `documentation/usage.md` for `show_image`

## 3. Validation and release

- [ ] 3.1 `cargo fmt --check`, clippy both lanes `-D warnings`, full
  test suites both feature sets, doctests, linecheck exit 0
- [ ] 3.2 `restart_server` smoke including one live image read against a
  scratch notebook
- [ ] 3.3 Sync the delta (first-class count 25), strict-validate,
  archive in the usual order, record refs in the review thread
- [ ] 3.4 Push and release only on operator approval
