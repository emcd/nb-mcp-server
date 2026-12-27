## Context

Notes in an nb notebook are text-first on the wire: `show` returns text
envelopes and typed-refuses non-textual targets (`UnsupportedShowTarget`
for the known non-text extension set, `NonUtf8` for textual-but-invalid
UTF-8). Images nevertheless live in notebooks as ordinary committed files
via the existing import admission (≤10 MiB, LFS-backed or explicit opt-out),
and vision-capable models could use them if the server returned native MCP
`ImageContent` blocks — a pattern Intuitor ships and live-dogfoods through
Antigravity CLI (PNG/WebP inline blocks surface cleanly to the vision
model, paired with JSON metadata text).

The backend primitive already exists in nb-api 0.6.1:
`read_note_source_bytes` returns working-tree bytes verbatim inside the
gated (cross-process-locked) section with canonical confinement, no UTF-8
validation, no classification refusal — and no size cap, no MIME inference
(`mime_hint` is always `None`; classification is crate-internal). Path-shaped
selectors resolve for any existing file (exact-existing-entry step).
Imported binaries may also carry numeric ids — the tagged `AddBytes` op
appends `.index` entries, confirmed empirically (an isolated PNG import
returned numeric id 1 and `show` resolved it) — but v1 deliberately does
not rely on them (see D2). Reads return smudged LFS payloads only when the host's
git-lfs filters are pulled; otherwise an LFS file reads back as ~130-byte
pointer text.

## Goals / Non-Goals

**Goals:**

- Opt-in image reads for vision-capable models without weakening the
  text-first contract of `show` or listings.
- Bounded, validated payloads: no uncapped whole-file reads into the MCP
  transport, no mislabeled or pointer payloads emitted as images.
- Zero nb-api changes for v1; backend follow-ups only if a hard guarantee
  is later required.

**Non-Goals:**

- Image generation, screenshot capture, resizing/thumbnailing, OCR, or
  alt-text extraction (Intuitor generates images; this server stores and
  serves user attachments).
- SVG rasterization (SVG is served as its XML text block).
- Numeric-id addressing for attachments, a configurable byte cap, or a
  strict in-gate bounded read in nb-api (named future options).
- Writing or referencing conventions beyond today's import admission and
  Markdown image syntax in note bodies.

## Decisions

### D1: Dedicated `show_image` tool, not a `show` flag

Models select tools by name+schema fit; a dedicated verb keeps `show`'s
text schema and fingerprint contract intact (Intuitor's
`get_snapshot`/`capture_screenshot` split is the same lesson). Both
surfaces gain the tool (first-class `show_image`, multiplexed
`nb.show_image`) with identical handlers, per the standing parity rule.
`show`'s `UnsupportedShowTarget` presentation gains a `show_image` hint
for supported image formats only (png/jpeg/webp/gif/svg). Suffix
derivation: from the final path component when the input carries a path;
for numeric-id inputs the error carries only the requested selector and
`actual_type` (everything after the first dot of the relative path —
e.g. `with.dots/img.v2.png` for `folder.with.dots/img.v2.png`), so the
LAST suffix of that remainder is extracted, never treating the full
remainder as the extension, within the single existing `show` lookup
(no second resolution lookup). Unsupported formats (bmp, svgz, tiff, …)
keep today's generic wording (no dead-end hint) in both path and numeric
cases, and a supported numeric-id `show` refusal directs callers to the
listed/imported path.

### D2: Addressing is paths-only, deliberately

Wire argument mirrors sibling tools: `id` (alias `selector`) plus optional
bare `notebook`. Routing is paths-only by deliberate v1 choice — even
though imported binaries may carry numeric ids (see Context), this tool
does not promise them. Exact routing: the input is qualified MCP-side as a
notebook-relative exact path (relative, normalized, confined; absolute,
escaping, symlink, and nonregular targets refuse typed, fail-closed),
then read via `NoteTarget::path` through the hatch. There is no
numeric/title fallback resolution: a numeric-shaped input is treated as
the literal relative path it names and fails `NotFound` when no such file
exists. Qualification/conflict behavior: a path-shaped input always
denotes that exact file — selector shadowing (a title or id that would
resolve elsewhere) never redirects the read. Qualified inputs
(`notebook:path` selector form) are rejected typed outright — the
simplest paths-only rule: no splitting or matching against the optional
`notebook` argument is attempted, and callers pass the bare relative path
plus `notebook` separately. The metadata `path` is the
normalized notebook-relative path. Unresolvable or missing inputs fail
typed `NotFound` and create nothing.

### D3: Bounds are MCP-side: fail-closed stat precheck + post-read verify

The raw hatch is uncapped (`std::fs::read` of the whole file), and the
stat and the hatch read are separate gate intervals, so a replacement or
growing file can make the allocation during the read arbitrarily large.
The fixed limit accepted for v1 is therefore scoped precisely: at most
524288 raw bytes are ever admitted for encoding or return (inclusive;
Intuitor's proven 512 KiB default). This is a return-value bound, not a
memory bound — the allocation residual during the hatch read is explicit
and unbounded in v1; a hard memory bound requires a future in-gate
bounded reader in nb-api.

Mechanics, all fail-closed: stat and hatch use the same resolved notebook
and the same confined exact path (absolute, escaping (`..` after
normalization), any symlink component, and nonregular targets refuse
typed before any read — symlink components are rejected root-to-leaf
before anything is followed or any length is reported, both `/` and
`\` split components on every platform (Windows prefixes and rooted
components refuse), canonical containment is re-verified before any
size result as defense in depth (covering junctions), lengths compare
as `u64` without narrowing, and the final no-follow metadata is reused
instead of a second following call; missing notebook or path refuses
typed `NotFound` without creating anything and without disclosing
foreign sizes). Existence and length checks precede suffix
qualification: a missing literal path is `NotFound` even when its
suffix would be unsupported. The
precheck must establish a regular-file length at or under the limit or
the call refuses without reading. Every actual read is then postchecked
(byte length at or under the limit) before any encoding. Refusals name
actual/maximum where a length was lawfully established, never truncate,
and emit no partial content. The limit is a constant in v1;
configurability is deferred.

### D4: MIME by extension, verified by magic bytes; SVG is text

Check order after the read and postcheck is pinned: (1) LFS pointer
detection first (`version https://git-lfs.github.com/spec/v1` header →
typed pointer refusal, never emitted as an image, and priority over any
magic-signature error); (2) suffix qualification — final-component
suffix, case-insensitive, in the supported set exactly {png, jpg, jpeg,
webp, gif, svg} (svgz and every other suffix, including bmp, refuse
typed; no dead-end hints); (3) magic verification for raster types
(PNG/JPEG/WebP RIFF/GIF signatures) — mismatch or unrecognized signature
refuses typed naming the claimed type and the unrecognized/mismatched
signature; extension alone is never trusted. Payloads too short to
verify refuse as unrecognized signature.

SVG is the explicit exception to the generic text refusal: it returns
metadata plus its XML as a text block (see D5). The SVG contract is
narrow by design: strict UTF-8 plus a single prolog scan (optional
declaration, comments, or one doctype — internal-subset comments and
processing instructions skipped whole, quotes respected — then a
complete `<svg ...>` opening tag, terminator outside quotes required)
— and nothing more. There is NO full-document well-formedness
validation: mismatched or missing closing tags pass the root scan and
are returned inert (pinned case: `<svg><g></svg>` is accepted as text;
no rendering and no external resolution ever occur — DTDs are never
resolved and external references are never fetched). Non-UTF-8 input
or input with no `svg` root refuses typed.

### D5: Dual-channel response; `b3:` digest; header-only dimensions

Block order is pinned: first a JSON `TextContent` metadata block, then
the payload block — native `ImageContent` for raster (rmcp emits
camelCase `mimeType`/`data`), or the XML `TextContent` for SVG. On any
failure, no metadata block and no partial payload are emitted — only the
typed diagnostic. Metadata is snake_case per this server's convention:
normalized notebook-relative `path`, `mime_type`, `byte_length`,
`fingerprint` (`b3:` digest over the exact raw bytes, matching nb's
convention; `sha256` omitted in v1 — LFS OID correlation is not a v1
need), and `width`/`height` from pure header parsing (PNG IHDR, GIF
logical screen descriptor, WebP VP8X canvas, JPEG SOF scan; SVG from
width/height attributes or the viewBox) with zero pixel decompression
and `null` on unknown, unparseable, or truncated headers (truncated
dimensions never fail an otherwise magic-valid raster read). There is
no LFS-backing field: raw bytes cannot distinguish a smudged LFS payload
from an ordinary identical file, so backing is never inferred from
extension or content; pointer observation exists only as the refusal in
D4. No new dependency for dimension parsing in v1; hand-rolled header
reads with strict minimum-length guards.

## Risks / Trade-offs

- [Risk] Vision tokens and base64 payloads bloat context → Mitigation:
  opt-in tool only, 524288-byte admitted-bytes limit, never in listings
  or default reads.
- [Risk] The hatch allocation during the read is unbounded (stat and
  read are separate gate intervals; a replaced/growing file can consume
  arbitrarily more than the limit in memory) → Mitigation: fail-closed
  precheck confines the admitted return value; the residual is accepted
  explicitly for v1 local notebooks, and a hard memory bound is a named
  future in-gate bounded reader in nb-api.
- [Risk] Header parsing bugs on exotic encoders → Mitigation: dimensions
  are advisory (`null` on failure), magic verification is independent,
  and no pixel data is ever decoded.
- [Risk] Clients vary in inline-image surfacing → Mitigation: the JSON
  text block always carries grounded metadata, so non-vision clients
  degrade to a typed, useful result; Intuitor's Antigravity dogfooding
  proves the main path.

## Migration Plan

1. Tier-1 proposal review of this change.
2. On approval: implement handler, registration, multiplexed routing, and
   the `show` hint; add hermetic stdio regressions on both surfaces
   (stub-free temp-notebook fixtures: crafted PNG/JPEG/WebP/GIF/SVG
   bytes, exact-limit and limit+1 sizes, a deterministic postcheck
   oversize unit case, LFS-pointer priority over magic, magic mismatch
   and unknown signature, truncated-header null dimensions, SVG
   non-UTF-8/non-SVG-root refusals with pinned `<svg><g></svg>`
   acceptance, absolute/escaping/symlink/
   nonregular confinement refusals, missing notebook without creation,
   selector shadowing, and dotted-folder/multi-dot-basename hints).
3. Validate strict spec validation, fmt/clippy (both feature lanes),
   full test suites, and `restart_server` smoke including one live
   image read against a scratch notebook.
4. Sync the delta, archive, and record refs in the review thread; push
   and release only on operator approval.
