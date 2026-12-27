//! SVG payload recognition for `show_image`: a byte-based prolog
//! scan locating the complete `<svg ...>` opening tag, plus
//! header-only dimension extraction from that tag. No rendering,
//! no external resolution, no full-document validation.

/// Locate the complete SVG opening tag: byte span of `<svg ...>`
/// after scanning only the prolog (BOM, whitespace, processing
/// instructions, comments, and at most one doctype whose internal
/// subset and quoted sections are respected). All probing happens on
/// raw bytes — ASCII delimiter positions are always char boundaries,
/// so multibyte content can never panic a slice. Returns `None` when
/// no `<svg` root (local name `svg`) with a complete opening tag
/// (terminator outside quotes required) starts the document. This
/// recognizes the root only — it performs NO full-document
/// well-formedness validation, so mismatched or missing closing tags
/// pass the scan and are returned inert by callers. No external
/// resolution ever occurs.
fn find_bytes(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

pub(crate) fn svg_opening_tag_span(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut pos = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let mut seen_doctype = false;
    loop {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let rest = &bytes[pos..];
        if rest.starts_with(b"<?") {
            pos = find_bytes(bytes, b"?>", pos + 2)? + 2;
        } else if rest.starts_with(b"<!--") {
            pos = find_bytes(bytes, b"-->", pos + 4)? + 3;
        } else if rest.starts_with(b"<!DOCTYPE")
            || rest.starts_with(b"<!doctype")
        {
            if seen_doctype {
                return None;
            }
            seen_doctype = true;
            // Scan the doctype only: quotes and an internal subset in
            // brackets are respected; comments and processing
            // instructions inside the subset are skipped whole (their
            // brackets, quotes, and delimiters carry no meaning). The
            // tag ends at the first `>` outside quotes at depth zero.
            let mut i = pos + "<!DOCTYPE".len();
            let mut quote: Option<u8> = None;
            let mut depth = 0usize;
            let mut closed = None;
            while i < bytes.len() {
                if quote.is_none() && bytes[i..].starts_with(b"<!--") {
                    match find_bytes(bytes, b"-->", i + 4) {
                        Some(end) => {
                            i = end + 3;
                            continue;
                        },
                        None => break,
                    }
                }
                if quote.is_none() && bytes[i..].starts_with(b"<?") {
                    match find_bytes(bytes, b"?>", i + 2) {
                        Some(end) => {
                            i = end + 2;
                            continue;
                        },
                        None => break,
                    }
                }
                let b = bytes[i];
                match quote {
                    Some(q) => {
                        if b == q {
                            quote = None;
                        }
                    },
                    None => match b {
                        b'"' | b'\'' => quote = Some(b),
                        b'[' => depth += 1,
                        b']' => depth = depth.saturating_sub(1),
                        b'>' if depth == 0 => {
                            closed = Some(i + 1);
                            break;
                        },
                        _ => {},
                    },
                }
                i += 1;
            }
            pos = closed?;
        } else {
            break;
        }
    }
    if !bytes[pos..].starts_with(b"<svg") {
        return None;
    }
    let next = *bytes.get(pos + 4)?;
    if !(next.is_ascii_whitespace() || next == b'>' || next == b'/') {
        return None;
    }
    // Complete opening tag: first `>` outside quotes is required.
    let mut quote: Option<u8> = None;
    let mut i = pos + "<svg".len();
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            },
            None => match b {
                b'"' | b'\'' => quote = Some(b),
                b'>' => return Some((pos, i + 1)),
                _ => {},
            },
        }
        i += 1;
    }
    None
}

/// Whether the document's root element is `<svg>` per the prolog scan.
#[cfg(test)]
pub(crate) fn svg_root_recognized(text: &str) -> bool {
    svg_opening_tag_span(text).is_some()
}

fn svg_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    // Minimal quoted-attribute scan of the root tag text.
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim_start();
        let key = key.split_whitespace().last().unwrap_or("");
        let value_area = rest[eq + 1..].trim_start();
        let quote = value_area.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let inner = &value_area[quote.len_utf8()..];
        let end = inner.find(quote)?;
        if key == name {
            return Some(&inner[..end]);
        }
        rest = &inner[end + quote.len_utf8()..];
    }
    None
}

fn svg_int(value: &str) -> Option<u32> {
    // Strict: the whole trimmed value must be decimal digits. Values
    // like `100%`, `1.5`, or `12garbage` are unknowns, never prefixes.
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    trimmed.parse().ok()
}

/// SVG dimensions from root-tag width/height attributes, falling back
/// per-axis to the viewBox width/height. Anything unparseable is `None`.
#[cfg(test)]
pub(crate) fn svg_dimensions(text: &str) -> (Option<u32>, Option<u32>) {
    // Dimensions come from the actual root opening tag only — never
    // from `<svg>`-looking text inside comments or the prolog.
    let Some((start, tag_end)) = svg_opening_tag_span(text) else {
        return (None, None);
    };
    svg_dimensions_in_tag(&text[start..tag_end])
}

pub(crate) fn svg_dimensions_in_tag(tag: &str) -> (Option<u32>, Option<u32>) {
    let width = svg_attr(tag, "width").and_then(svg_int);
    let height = svg_attr(tag, "height").and_then(svg_int);
    if width.is_some() && height.is_some() {
        return (width, height);
    }
    let view = svg_attr(tag, "viewBox").and_then(|v| {
        let nums: Vec<&str> = v
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .collect();
        if nums.len() == 4 {
            let w: f64 = nums[2].parse().ok()?;
            let h: f64 = nums[3].parse().ok()?;
            let to_u32 = |x: f64| {
                (x > 0.0 && x.fract() == 0.0 && x <= f64::from(u32::MAX))
                    .then_some(x as u32)
            };
            Some((to_u32(w), to_u32(h)))
        } else {
            None
        }
    });
    match view {
        Some((vw, vh)) => (width.or(vw), height.or(vh)),
        None => (width, height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_root_scan_recognizes_only_root() {
        assert!(svg_root_recognized(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"/>"
        ));
        assert!(svg_root_recognized(
            "<?xml version=\"1.0\"?><!-- c --><svg viewBox=\"0 0 10 20\"/>"
        ));
        // Pinned: mismatched nesting passes root recognition (no
        // full-document validation) and is returned inert by callers.
        assert!(svg_root_recognized("<svg><g></svg>"));
        assert!(!svg_root_recognized("<html><svg/></html>"));
        assert!(!svg_root_recognized("not xml at all"));
        assert!(!svg_root_recognized("<svgx/>"));
    }

    #[test]
    fn svg_prolog_scan_cases() {
        assert!(svg_root_recognized(
            "<!DOCTYPE svg><svg width=\"1\" height=\"2\"/>"
        ));
        assert_eq!(
            svg_dimensions("<!DOCTYPE svg><svg width=\"1\" height=\"2\"/>"),
            (Some(1), Some(2))
        );
        // Brackets inside a later comment must not satisfy the doctype.
        assert!(!svg_root_recognized(
            "<!DOCTYPE html><html><!-- [ ]><svg/> --></html>"
        ));
        // Brackets inside comments WITHIN the doctype subset are inert:
        // the real root after the doctype decides.
        assert!(!svg_root_recognized(
            "<!DOCTYPE html [<!-- [ -->]><html><!-- ]><svg/> --></html>"
        ));
        assert!(svg_root_recognized("<!DOCTYPE svg [<!-- [ -->]><svg/>"));
        // Unfinished opening tags are not roots.
        assert!(!svg_root_recognized("<svg"));
        assert!(!svg_root_recognized("<svg width=\"42\""));
        // Multibyte content in the subset must never panic a slice:
        // delimiters are probed on raw bytes only.
        assert!(svg_root_recognized(
            "<!DOCTYPE svg [<!ENTITY café \"x\">]><svg/>"
        ));
        // At most one doctype.
        assert!(!svg_root_recognized("<!DOCTYPE svg><!DOCTYPE svg><svg/>"));
        // Dimensions come from the real root, not a commented fake.
        assert_eq!(
            svg_dimensions(
                "<!-- <svg width=\"99\" height=\"88\"/> --><svg width=\"1\" height=\"2\"/>"
            ),
            (Some(1), Some(2))
        );
        // Strict integers only: no digit-prefix inference.
        assert_eq!(
            svg_dimensions("<svg width=\"100%\" height=\"1.5\"></svg>"),
            (None, None)
        );
        assert_eq!(
            svg_dimensions("<svg width=\"12garbage\" height=\"2\"></svg>"),
            (None, Some(2))
        );
    }

    #[test]
    fn svg_dimensions_attrs_then_viewbox() {
        assert_eq!(
            svg_dimensions("<svg width=\"320\" height=\"200\"></svg>"),
            (Some(320), Some(200))
        );
        assert_eq!(
            svg_dimensions("<svg viewBox=\"0 0 640 480\"></svg>"),
            (Some(640), Some(480))
        );
        assert_eq!(svg_dimensions("<svg></svg>"), (None, None));
    }
}
