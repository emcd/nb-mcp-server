## Why

Vision-capable models can consume native MCP `ImageContent` directly, but
nb-mcp-server can only surface text: `show` typed-refuses non-textual notes
and structured reads stay text-only by contract, so an agent that stores or
references images in a notebook cannot see them. The `nb-api` backend
already provides the raw read primitive (`read_note_source_bytes`, gated
and confined), and peer MCP servers (Intuitor, live-dogfooded) prove the
dual-channel text+image pattern works across clients — the missing piece is
an opt-in, bounded image read surface on this server.

## What Changes

- Add a dedicated opt-in `show_image` tool (first-class, plus multiplexed
  `nb.show_image`): takes the standard `id` argument (selector alias) plus
  optional bare notebook, routes it deliberately as a notebook-relative
  exact path through the existing raw hatch (no numeric/title fallback),
  and returns a JSON metadata text block paired with a native MCP
  `ImageContent` block (PNG/JPEG/WebP/GIF) — or metadata plus the XML
  text block for SVG.
- Bound and validate every read MCP-side: fail-closed confined stat
  precheck plus post-read verification against a fixed 524288-byte
  inclusive limit on bytes admitted for encoding/return (typed refusal
  naming actual/max, never truncation; the hatch's own allocation during
  the read is explicitly residual-unbounded in v1), magic-byte
  verification against the extension-derived MIME type, and explicit Git
  LFS pointer detection with priority over other payload checks (typed
  refusal; a pointer is never emitted as an image).
- Include header-only dimensions (PNG/GIF/WebP/JPEG header parsing, zero
  pixel decompression, `null` when unknown or truncated) and the `b3:`
  digest of the raw bytes in the metadata block. No LFS-backing claim is
  reported on success — raw bytes cannot distinguish smudged from
  ordinary files; pointer observation appears only as a refusal.
- `show` on a supported image format now hints `show_image` in its typed
  refusal (actionable hints only — unsupported formats such as BMP/SVGZ
  keep the generic refusal in path and numeric cases alike, numeric
  hints derive the last suffix from the error's `actual_type` remainder
  within the single lookup, and numeric-id selectors direct callers to
  the listed/imported path); `show` itself stays text-only. Listings
  never inline images.
- No `nb-api` changes: paths-only addressing is a deliberate v1 choice
  even though imported binaries may carry numeric ids (the tagged
  `AddBytes` op appends `.index` entries), writes keep using the existing
  import admission pipeline, and a strict in-gate bounded read remains a
  possible future backend addition.

## Capabilities

### New Capabilities
<!-- Capabilities being introduced. Each becomes a new specs/<name>/spec.md -->
- (none)

### Modified Capabilities
<!-- Existing capabilities whose REQUIREMENTS are changing -->
- `tool-surface`: new `show_image` tool on both surfaces (first-class count
  24 → 25), the Image read requirement, and the `show` image-extension hint

## Impact

- Code: new dispatch handler and presentation in `src/mcp/` (tool
  registration, multiplexed routing, error hints); no `nb-api` API changes
  and no storage-format changes.
- Wire: successful raster reads return `TextContent` JSON +
  `ImageContent`; SVG reads return the metadata JSON plus an XML text
  block instead of an image block; clients without vision support
  still receive the grounded metadata text.
- Specs: `tool-surface` modified; strict validation must pass (25
  first-class tools listed).
- Cost/safety: opt-in only, capped payloads, no auto-inlining in listings
  or default text reads.
