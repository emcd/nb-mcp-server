//! Opt-in image reads: paths-only qualification, payload validation,
//! header-only dimensions, and `show` hint derivation.
//!
//! Everything here is pure and hermetically testable. The backend raw
//! read (`read_note_source_bytes`) is uncapped and returns working-tree
//! bytes verbatim, so bounds, MIME verification, LFS-pointer detection,
//! and SVG recognition all live in this layer.

/// Inclusive raw-byte limit on payloads admitted for encoding/return.
pub(crate) const IMAGE_MAX_BYTES: usize = 524_288;

const RASTER_SUFFIXES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// Whether a lowercase suffix is a supported raster image suffix.
pub(crate) fn is_raster_suffix(suffix: &str) -> bool {
    RASTER_SUFFIXES.contains(&suffix)
}

/// Whether a lowercase suffix is supported by `show_image` at all
/// (raster formats plus SVG, which returns as text).
pub(crate) fn is_supported_image_suffix(suffix: &str) -> bool {
    is_raster_suffix(suffix) || suffix == "svg"
}

/// MIME type claimed by a raster suffix.
pub(crate) fn raster_mime_type(suffix: &str) -> Option<&'static str> {
    match suffix {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

/// Final component of a slash path, lowercased suffix after its last dot.
pub(crate) fn final_suffix(path: &str) -> Option<String> {
    let last = path.rsplit('/').next()?;
    let dot = last.rfind('.')?;
    if dot + 1 >= last.len() {
        return None;
    }
    Some(last[dot + 1..].to_lowercase())
}

/// Suffix that `show`'s refusal should consider for a `show_image` hint.
///
/// Path-shaped inputs derive the suffix from the final component. When
/// the input carries no dotted final component (numeric-id and title
/// shapes), the error's `actual_type` is everything after the first dot
/// of the relative path (e.g. `with.dots/img.v2.png`), so the LAST
/// suffix of that remainder is extracted — never the full remainder
/// treated as an extension, and never a second lookup.
pub(crate) fn show_hint_suffix(
    selector: &str,
    actual_type: &str,
) -> Option<String> {
    let bare = match selector.find(':') {
        Some(colon) if !selector[..colon].contains('/') => {
            &selector[colon + 1..]
        },
        _ => selector,
    };
    if let Some(suffix) = final_suffix(bare) {
        return Some(suffix);
    }
    let last = actual_type.rsplit('.').next()?;
    if last.is_empty() {
        return None;
    }
    Some(last.to_lowercase())
}

/// Qualify a `show_image` input as a normalized notebook-relative path.
///
/// Paths-only is deliberate for v1: qualified selector forms
/// (`notebook:path`) refuse outright with no split-and-match attempt,
/// absolute and escaping inputs refuse, and `.`/`..` components
/// normalize stack-wise (an internal `a/../b.png` lands on `b.png`;
/// popping an empty stack is an escape). Returns the normalized
/// `/`-joined relative path or a complete diagnostic message.
pub(crate) fn qualify_image_input(id: &str) -> Result<String, String> {
    let refusal = |reason: String, hint: &str| -> String {
        format!("Invalid args for show_image.\nReason: {reason}\nHint: {hint}")
    };
    if id.trim().is_empty() {
        return Err(refusal(
            "the image path is empty".to_string(),
            "pass a notebook-relative image path such as `assets/img.png`, \
             optionally with the `notebook` argument.",
        ));
    }
    // Both separators are component boundaries on every platform: a
    // backslash-only traversal must not smuggle components past the
    // stack handling on Windows (and vice versa).
    let is_sep = |c: char| c == '/' || c == '\\';
    if let Some(colon) = id.find(':')
        && !id[..colon].contains(is_sep)
    {
        return Err(refusal(
            format!(
                "`{id}` is a qualified selector; `show_image` takes a bare notebook-relative path"
            ),
            "pass the path portion as `id` and name the notebook with the `notebook` argument separately.",
        ));
    }
    if id.starts_with('/') || id.starts_with('\\') {
        return Err(refusal(
            format!(
                "`{id}` is absolute; `show_image` takes a notebook-relative path"
            ),
            "pass the path relative to the notebook root, such as `assets/img.png`.",
        ));
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in id.split(is_sep) {
        match part {
            "" | "." => {},
            ".." => {
                if parts.pop().is_none() {
                    return Err(refusal(
                        format!("`{id}` escapes the notebook root"),
                        "pass a path inside the notebook, such as `assets/img.png`.",
                    ));
                }
            },
            other if other.contains(':') => {
                return Err(refusal(
                    format!(
                        "`{id}` contains a rooted or qualified component `{other}`; `show_image` takes a bare notebook-relative path"
                    ),
                    "pass the path relative to the notebook root, such as `assets/img.png`.",
                ));
            },
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return Err(refusal(
            format!("`{id}` does not name a file inside the notebook"),
            "pass a notebook-relative image path such as `assets/img.png`.",
        ));
    }
    Ok(parts.join("/"))
}

use super::svg::{svg_dimensions_in_tag, svg_opening_tag_span};

/// Whether bytes are an un-smudged Git LFS pointer file.
pub(crate) fn is_lfs_pointer(bytes: &[u8]) -> bool {
    bytes.starts_with(b"version https://git-lfs.github.com/spec/v1")
}

/// Detected raster signature name, when the payload carries one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MagicKind {
    Png,
    Jpeg,
    WebP,
    Gif,
}

impl MagicKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            MagicKind::Png => "PNG",
            MagicKind::Jpeg => "JPEG",
            MagicKind::WebP => "WebP",
            MagicKind::Gif => "GIF",
        }
    }

    pub(crate) fn expected_for_suffix(suffix: &str) -> Option<MagicKind> {
        match suffix {
            "png" => Some(MagicKind::Png),
            "jpg" | "jpeg" => Some(MagicKind::Jpeg),
            "webp" => Some(MagicKind::WebP),
            "gif" => Some(MagicKind::Gif),
            _ => None,
        }
    }
}

/// Magic-byte signature detection (full signatures only; truncated
/// payloads detect as `None`).
pub(crate) fn magic_kind(bytes: &[u8]) -> Option<MagicKind> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(MagicKind::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(MagicKind::Jpeg)
    } else if bytes.len() >= 12
        && &bytes[0..4] == b"RIFF"
        && &bytes[8..12] == b"WEBP"
    {
        Some(MagicKind::WebP)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(MagicKind::Gif)
    } else {
        None
    }
}

fn be_u32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)
        .map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn be_u16(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 2)
        .map(|s| u32::from(u16::from_be_bytes([s[0], s[1]])))
}

fn le_u16(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 2)
        .map(|s| u32::from(u16::from_le_bytes([s[0], s[1]])))
}

fn le_24(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..at + 3).map(|s| {
        u32::from(s[0]) | (u32::from(s[1]) << 8) | (u32::from(s[2]) << 16)
    })
}

/// Header-only dimensions: pure header parsing, zero pixel
/// decompression. Unknown, unparseable, or truncated headers yield
/// `(None, None)`; a valid read never fails on dimensions alone.
pub(crate) fn raster_dimensions(
    bytes: &[u8],
    kind: MagicKind,
) -> (Option<u32>, Option<u32>) {
    let dims = match kind {
        MagicKind::Png => {
            // Complete IHDR chunk required: signature(8) + length(4) +
            // type(4) + data(13) + CRC(4) = 33 bytes, length field 13.
            if bytes.len() >= 33
                && bytes.get(12..16) == Some(b"IHDR")
                && be_u32(bytes, 8) == Some(13)
            {
                (be_u32(bytes, 16), be_u32(bytes, 20))
            } else {
                (None, None)
            }
        },
        MagicKind::Gif => {
            // Header (6) + logical screen descriptor (7) required.
            if bytes.len() >= 13 {
                (le_u16(bytes, 6), le_u16(bytes, 8))
            } else {
                (None, None)
            }
        },
        MagicKind::WebP => {
            // VP8X chunk: FourCC at 12, declared size 10 at 16, canvas
            // minus-one at 24 and 27; complete chunk required.
            if bytes.len() >= 30
                && bytes.get(12..16) == Some(b"VP8X")
                && le_24(bytes, 16) == Some(10)
                && bytes.get(19) == Some(&0)
            {
                (
                    le_24(bytes, 24).map(|v| v + 1),
                    le_24(bytes, 27).map(|v| v + 1),
                )
            } else {
                (None, None)
            }
        },
        MagicKind::Jpeg => jpeg_dimensions(bytes),
    };
    let present = |v: Option<u32>| v.filter(|&n| n > 0);
    // Both-or-null: an incomplete header never yields a half-pair.
    match (present(dims.0), present(dims.1)) {
        (Some(w), Some(h)) => (Some(w), Some(h)),
        _ => (None, None),
    }
}

fn jpeg_dimensions(bytes: &[u8]) -> (Option<u32>, Option<u32>) {
    let mut pos = 2usize; // skip SOI
    while pos + 4 <= bytes.len() {
        if bytes[pos] != 0xFF {
            return (None, None);
        }
        let mut marker = bytes[pos + 1];
        let mut at = pos + 1;
        while marker == 0xFF {
            at += 1;
            match bytes.get(at) {
                Some(&m) => marker = m,
                None => return (None, None),
            }
        }
        if marker == 0xD9 {
            return (None, None); // EOI: nothing past it is segment data
        }
        // Standalone markers carry no length field.
        if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
            pos = at + 1;
            continue;
        }
        if marker == 0xDA {
            return (None, None); // start of scan: no frame header seen
        }
        let seg_len = match be_u16(bytes, at + 1) {
            Some(v) => v as usize,
            None => return (None, None),
        };
        if seg_len < 2 {
            return (None, None);
        }
        let is_sof = (0xC0..=0xCF).contains(&marker)
            && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_sof {
            // The complete declared segment must be present before
            // any dimension is returned.
            if seg_len < 8 || at + 1 + seg_len > bytes.len() {
                return (None, None);
            }
            // precision at at+3, height at at+4, width at at+6
            return (be_u16(bytes, at + 6), be_u16(bytes, at + 4));
        }
        if at + 1 + seg_len > bytes.len() {
            return (None, None);
        }
        pos = at + 1 + seg_len;
    }
    (None, None)
}

/// `b3:` digest over the exact raw bytes.
pub(crate) fn fingerprint_hex(bytes: &[u8]) -> String {
    format!("b3:{}", blake3::hash(bytes).to_hex())
}

/// Admitted-length check shared by the stat precheck and the post-read
/// verification. `Err` carries the actual byte count for diagnostics.
pub(crate) fn check_admitted_len(actual: usize) -> Result<(), usize> {
    if actual <= IMAGE_MAX_BYTES {
        Ok(())
    } else {
        Err(actual)
    }
}

fn oversize_message(rel: &str, actual: u64) -> String {
    format!(
        "Image read refused: `{rel}` is {actual} bytes, exceeding the \
         {IMAGE_MAX_BYTES}-byte limit.\n\
         Hint: shrink or split the image locally, or retrieve it outside \
         MCP with the nb CLI."
    )
}

/// A payload that passed every admission check, ready to encode.
pub(crate) struct ProcessedImage {
    pub mime_type: &'static str,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub svg_text: Option<String>,
}

/// Post-read payload processing: admitted-length re-verification,
/// LFS-pointer priority, suffix qualification, magic/SVG validation,
/// and header dimensions. Errors are complete diagnostic strings;
/// callers emit them as the sole (text-only) failure block.
pub(crate) fn process_payload(
    rel: &str,
    suffix: &str,
    bytes: &[u8],
) -> Result<ProcessedImage, String> {
    if let Err(actual) = check_admitted_len(bytes.len()) {
        return Err(oversize_message(rel, actual as u64));
    }
    if is_lfs_pointer(bytes) {
        return Err(format!(
            "Image read refused: `{rel}` is an un-smudged Git LFS pointer, \
             not image data.\n\
             Hint: pull LFS objects on this host (`git lfs pull`) or retrieve \
             the original file outside MCP."
        ));
    }
    if is_raster_suffix(suffix) {
        let mime = raster_mime_type(suffix).unwrap_or_default();
        let expected = MagicKind::expected_for_suffix(suffix).unwrap();
        match magic_kind(bytes) {
            Some(detected) if detected == expected => {},
            Some(detected) => {
                return Err(format!(
                    "Image read refused: `{rel}` claims {mime} by extension \
                     but its payload signature is {}.",
                    detected.name()
                ));
            },
            None => {
                return Err(format!(
                    "Image read refused: `{rel}` claims {mime} by extension \
                     but its payload signature is unrecognized."
                ));
            },
        }
        let (width, height) = raster_dimensions(bytes, expected);
        return Ok(ProcessedImage {
            mime_type: mime,
            width,
            height,
            svg_text: None,
        });
    }
    if suffix == "svg" {
        let text = std::str::from_utf8(bytes).map_err(|_| {
            format!(
                "Image read refused: `{rel}` is not valid UTF-8, so it \
                 cannot be returned as SVG text.\n\
                 Hint: retrieve the original file outside MCP."
            )
        })?;
        // One recognized-tag scan feeds both recognition and
        // dimensions; the span boundaries are ASCII delimiters.
        let Some((start, tag_end)) = svg_opening_tag_span(text) else {
            return Err(format!(
                "Image read refused: `{rel}` has no `<svg>` root element.\n\
                 Hint: `show_image` returns SVG XML text only for SVG documents."
            ));
        };
        let (width, height) = svg_dimensions_in_tag(&text[start..tag_end]);
        return Ok(ProcessedImage {
            mime_type: "image/svg+xml",
            width,
            height,
            svg_text: Some(text.to_string()),
        });
    }
    // Unsupported suffix: raster-signature or compressed payloads are
    // unsupported formats; other UTF-8 payloads are text targets.
    if suffix == "svgz"
        || magic_kind(bytes).is_some()
        || bytes.starts_with(b"BM")
    {
        return Err(format!(
            "Invalid args for show_image.\n\
             Reason: suffix `.{suffix}` is not supported by `show_image` \
             (supported: png, jpg, jpeg, webp, gif, svg).\n\
             Hint: retrieve raw bytes outside MCP with the nb CLI and \
             handle locally."
        ));
    }
    if std::str::from_utf8(bytes).is_ok() {
        return Err(format!(
            "Invalid args for show_image.\n\
             Reason: `{rel}` is a text target; `show_image` reads images only.\n\
             Hint: use `show` for text notes."
        ));
    }
    Err(format!(
        "Invalid args for show_image.\n\
         Reason: suffix `.{suffix}` is not supported by `show_image` \
         (supported: png, jpg, jpeg, webp, gif, svg).\n\
         Hint: retrieve raw bytes outside MCP with the nb CLI and \
         handle locally."
    ))
}

/// Why a confined stat refused. Lengths are compared as `u64` — never
/// narrowed through `usize` before the check.
pub(crate) enum StatError {
    NotFound,
    SymlinkComponent,
    EscapesNotebook,
    NonRegular,
    Oversize(u64),
}

/// Confined stat with backend-style root-to-leaf symlink rejection:
/// every component under the canonical root is checked with
/// `symlink_metadata` before anything is followed or any length is
/// reported; canonical containment is re-verified as defense in depth
/// (covering Windows junctions and any residual prefix tricks) before
/// any size result. The final component's no-follow metadata is reused
/// for the regular-file and length checks — no second following call.
/// Both separators split components on every platform.
pub(crate) fn stat_confined(
    root_canon: &std::path::Path,
    rel: &str,
) -> Result<std::path::PathBuf, StatError> {
    let mut cur = root_canon.to_path_buf();
    let mut last_meta = None;
    for comp in rel.split(['/', '\\']) {
        if comp.is_empty() || comp == "." {
            continue;
        }
        cur.push(comp);
        match std::fs::symlink_metadata(&cur) {
            Ok(md) if md.file_type().is_symlink() => {
                return Err(StatError::SymlinkComponent);
            },
            Ok(md) => last_meta = Some(md),
            Err(_) => return Err(StatError::NotFound),
        }
    }
    let Some(meta) = last_meta else {
        return Err(StatError::NotFound);
    };
    let canon = cur.canonicalize().map_err(|_| StatError::NotFound)?;
    if !canon.starts_with(root_canon) {
        return Err(StatError::EscapesNotebook);
    }
    if !meta.is_file() {
        return Err(StatError::NonRegular);
    }
    if meta.len() > IMAGE_MAX_BYTES as u64 {
        return Err(StatError::Oversize(meta.len()));
    }
    Ok(cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        b.extend_from_slice(&[0, 0, 0, 13]);
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        // Remaining IHDR data (bit depth, color type, compression,
        // filter, interlace) plus CRC: a complete 33-byte header.
        b.extend_from_slice(&[8, 2, 0, 0, 0]);
        b.extend_from_slice(&[0, 0, 0, 0]);
        b
    }

    #[test]
    fn qualify_accepts_and_normalizes_paths() {
        assert_eq!(
            qualify_image_input("assets/img.png").unwrap(),
            "assets/img.png"
        );
        assert_eq!(
            qualify_image_input("./assets//img.png").unwrap(),
            "assets/img.png"
        );
        assert_eq!(
            qualify_image_input("assets/../img.png").unwrap(),
            "img.png"
        );
        // Backslash is a separator on every platform.
        assert_eq!(
            qualify_image_input("assets\\img.png").unwrap(),
            "assets/img.png"
        );
        assert_eq!(qualify_image_input("a\\b/c.png").unwrap(), "a/b/c.png");
    }

    #[test]
    fn qualify_rejects_qualified_absolute_and_escaping() {
        for bad in [
            "probe:assets/img.png",
            "/etc/img.png",
            "../img.png",
            "assets/../../img.png",
            "assets\\..\\..\\img.png",
            "assets/C:/img.png",
            "C:\\img.png",
            "",
            ".",
        ] {
            assert!(
                qualify_image_input(bad).is_err(),
                "expected refusal: {bad}"
            );
        }
        let qualified =
            qualify_image_input("probe:assets/img.png").unwrap_err();
        assert!(
            qualified.contains("bare notebook-relative path"),
            "qualified refusal must direct split form: {qualified}"
        );
    }

    #[test]
    fn hint_suffix_path_numeric_and_dotted_cases() {
        // Single-token actual_type (numeric selector).
        assert_eq!(
            show_hint_suffix("probe:assets/1", "png").as_deref(),
            Some("png")
        );
        // Dotted remainder: last suffix only.
        assert_eq!(
            show_hint_suffix("probe:assets/1", "with.dots/img.v2.png")
                .as_deref(),
            Some("png")
        );
        // Path-shaped multi-dot basename.
        assert_eq!(
            show_hint_suffix("probe:folder.with.dots/img.v2.png", "ignored")
                .as_deref(),
            Some("png")
        );
        // Unsupported suffixes surface for the caller's gate to reject.
        assert_eq!(
            show_hint_suffix("probe:assets/1", "bmp").as_deref(),
            Some("bmp")
        );
        assert_eq!(
            show_hint_suffix("probe:notes/1", "folder").as_deref(),
            Some("folder")
        );
    }

    #[test]
    fn magic_and_dimensions_headers() {
        let png = png_bytes(640, 480);
        assert_eq!(magic_kind(&png), Some(MagicKind::Png));
        assert_eq!(
            raster_dimensions(&png, MagicKind::Png),
            (Some(640), Some(480))
        );
        // Signature only: magic valid, dimensions null (truncated).
        assert_eq!(raster_dimensions(&png[..8], MagicKind::Png), (None, None));
        let gif = b"GIF89a\x40\x01\xc8\x00\x00\x00\x00".to_vec();
        assert_eq!(magic_kind(&gif), Some(MagicKind::Gif));
        assert_eq!(
            raster_dimensions(&gif, MagicKind::Gif),
            (Some(320), Some(200))
        );
        let mut webp = b"RIFF\x00\x00\x00\x00WEBPVP8X".to_vec();
        webp.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0]);
        webp.extend_from_slice(&[0xFF, 0x01, 0x00]); // width-1 = 511
        webp.extend_from_slice(&[0xDF, 0x00, 0x00]); // height-1 = 223
        assert_eq!(magic_kind(&webp), Some(MagicKind::WebP));
        assert_eq!(
            raster_dimensions(&webp, MagicKind::WebP),
            (Some(512), Some(224))
        );
        assert_eq!(magic_kind(b"not an image at all"), None);
    }

    #[test]
    fn jpeg_dimensions_skip_segments_to_sof() {
        // SOI, APP0 segment, then a complete SOF0 segment (declared
        // length 17: precision 8, height 200, width 320, 3 components).
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, b'a', b'b'];
        jpg.extend_from_slice(&[
            0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0xC8, 0x01, 0x40, 0x03, 1,
            0x22, 0, 2, 0x11, 1, 3, 0x11, 1,
        ]);
        assert_eq!(magic_kind(&jpg), Some(MagicKind::Jpeg));
        assert_eq!(
            raster_dimensions(&jpg, MagicKind::Jpeg),
            (Some(320), Some(200))
        );
        assert_eq!(
            raster_dimensions(&jpg[..5], MagicKind::Jpeg),
            (None, None)
        );
    }

    #[test]
    fn admitted_len_boundary() {
        assert!(check_admitted_len(524_288).is_ok());
        assert_eq!(check_admitted_len(524_289), Err(524_289));
    }

    #[test]
    fn process_payload_postcheck_is_deterministic() {
        let mut oversize = png_bytes(1, 1);
        oversize.resize(IMAGE_MAX_BYTES + 1, 0);
        let err = process_payload("assets/big.png", "png", &oversize)
            .err()
            .expect("over-limit payload refuses");
        assert!(err.contains("524289"), "postcheck names actual: {err}");
        // Pointer detection outranks suffix qualification.
        let pointer =
            b"version https://git-lfs.github.com/spec/v1\noid sha256:x\n";
        let err = process_payload("assets/lfs.bmp", "bmp", pointer)
            .err()
            .expect("pointer payload refuses");
        assert!(
            err.contains("Git LFS pointer"),
            "pointer priority over suffix: {err}"
        );
        // UTF-8 text payloads under unsupported suffixes hint `show`.
        let err =
            process_payload("notes/probe.rst", "rst", b"# Title\n\nbody\n")
                .err()
                .expect("text payload refuses");
        assert!(err.contains("use `show`"), "textual hint: {err}");
    }

    #[test]
    fn truncated_and_after_eoi_dimensions_are_null() {
        let png = png_bytes(3, 4);
        assert_eq!(
            raster_dimensions(&png[..20], MagicKind::Png),
            (None, None),
            "width-only truncated IHDR yields no pair"
        );
        let after_eoi = [
            0xFF, 0xD8, 0xFF, 0xD9, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0xC8,
            0x01, 0x40,
        ];
        assert_eq!(
            raster_dimensions(&after_eoi, MagicKind::Jpeg),
            (None, None),
            "bytes after EOI are not segment data"
        );
        let truncated_sof = [0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00];
        assert_eq!(
            raster_dimensions(&truncated_sof, MagicKind::Jpeg),
            (None, None)
        );
        // Declared SOF segment far beyond the payload: no dimensions.
        let huge_segment = [
            0xFF, 0xD8, 0xFF, 0xC0, 0xFF, 0xFF, 0x08, 0x00, 0x03, 0x00, 0x04,
        ];
        assert_eq!(
            raster_dimensions(&huge_segment, MagicKind::Jpeg),
            (None, None)
        );
        // 24-byte PNG (both fields present, chunk incomplete): null pair.
        let png24 = png_bytes(3, 4);
        assert_eq!(
            raster_dimensions(&png24[..24], MagicKind::Png),
            (None, None)
        );
        // 10-byte GIF header without the full screen descriptor: null.
        assert_eq!(
            raster_dimensions(b"GIF89a\x40\x01\xc8\x00", MagicKind::Gif),
            (None, None)
        );
    }

    #[test]
    fn lfs_pointer_and_fingerprint() {
        assert!(is_lfs_pointer(
            b"version https://git-lfs.github.com/spec/v1\noid sha256:abc\n"
        ));
        assert!(!is_lfs_pointer(b"\x89PNG\r\n\x1a\n"));
        let fp = fingerprint_hex(b"bytes");
        assert!(fp.starts_with("b3:") && fp.len() == 67, "fp shape: {fp}");
    }
}
