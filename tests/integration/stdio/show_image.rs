//! Opt-in image reads: dual-channel success, bounds, LFS pointer and
//! magic validation, SVG text handling, paths-only confinement, and
//! `show` hint behavior on both surfaces.

use std::fs;

use base64::Engine as _;
use serde_json::{Value, json};

use super::harness::*;

fn plant_bytes(env: &HermeticEnv, rel: &str, bytes: &[u8]) {
    let path = env.notebook_dir().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn png_bytes(width: u32, height: u32, total_len: usize) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend_from_slice(&[0, 0, 0, 13]);
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&width.to_be_bytes());
    b.extend_from_slice(&height.to_be_bytes());
    b.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    b.resize(total_len.max(b.len()), 0);
    b
}

fn content_blocks(response: &Value) -> &Vec<Value> {
    response["result"]["content"]
        .as_array()
        .expect("content blocks")
}

fn image_block(response: &Value) -> Option<&Value> {
    content_blocks(response)
        .iter()
        .find(|b| b["type"] == "image")
}

fn metadata(response: &Value) -> Value {
    let text = content_blocks(response)[0]["text"]
        .as_str()
        .expect("metadata text block first");
    serde_json::from_str(text).expect("metadata block is JSON")
}

/// Every failure is a single diagnostic text block: no metadata, no
/// partial payload, no image.
fn assert_failure_text_only(response: &Value) {
    let blocks = content_blocks(response);
    assert_eq!(blocks.len(), 1, "single failure block: {response}");
    assert_eq!(
        blocks[0]["type"], "text",
        "failure block is text: {response}"
    );
    assert!(image_block(response).is_none());
}

#[test]
fn raster_success_dual_channel_both_surfaces() {
    let env = hermetic_env();
    let png = png_bytes(320, 200, 64);
    plant_bytes(&env, "assets/probe.png", &png);
    let mut server = start_server(&env);

    let response = server
        .call_first_class("show_image", json!({"id": "assets/probe.png"}));
    assert!(!is_tool_error(&response), "response: {response}");
    let meta = metadata(&response);
    assert_eq!(meta["path"], "assets/probe.png");
    assert_eq!(meta["mime_type"], "image/png");
    assert_eq!(meta["byte_length"], png.len());
    let fp = meta["fingerprint"].as_str().unwrap();
    assert!(fp.starts_with("b3:") && fp.len() == 67, "fingerprint: {fp}");
    assert_eq!(
        fp,
        format!("b3:{}", blake3::hash(&png).to_hex()),
        "digest is over the exact raw bytes"
    );
    assert_eq!(meta["width"], 320);
    assert_eq!(meta["height"], 200);
    assert!(
        meta.get("lfs").is_none(),
        "no backing claim reported: {meta}"
    );
    let image = image_block(&response).expect("image block present");
    assert_eq!(image["mimeType"], "image/png");
    let data = image["data"].as_str().unwrap();
    assert!(data.starts_with("iVBORw0KGgo"), "PNG base64 prefix: {data}");
    assert_eq!(data.len(), png.len().div_ceil(3) * 4);
    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap(),
        png,
        "encoded bytes are byte-identical to the stored file"
    );

    // Multiplexed surface produces identical channel content.
    let multiplexed =
        server.call_nb("nb.show_image", json!({"id": "assets/probe.png"}));
    assert!(!is_tool_error(&multiplexed), "response: {multiplexed}");
    assert_eq!(metadata(&multiplexed), meta);
    assert_eq!(image_block(&multiplexed).unwrap()["data"], image["data"]);
}

#[test]
fn raster_formats_gif_webp_jpeg() {
    let env = hermetic_env();
    let mut gif = b"GIF89a".to_vec();
    gif.extend_from_slice(&320u16.to_le_bytes());
    gif.extend_from_slice(&200u16.to_le_bytes());
    gif.extend_from_slice(&[0, 0, 0]);
    plant_bytes(&env, "assets/probe.gif", &gif);
    let mut webp = b"RIFF\x00\x00\x00\x00WEBPVP8X".to_vec();
    webp.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0]);
    webp.extend_from_slice(&[0xFF, 0x01, 0x00, 0xDF, 0x00, 0x00]);
    plant_bytes(&env, "assets/probe.webp", &webp);
    let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, b'a', b'b'];
    jpg.extend_from_slice(&[
        0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0xC8, 0x01, 0x40, 0x03, 1, 0x22,
        0, 2, 0x11, 1, 3, 0x11, 1,
    ]);
    plant_bytes(&env, "assets/probe.jpg", &jpg);
    let mut server = start_server(&env);

    for (rel, mime, w, h) in [
        ("assets/probe.gif", "image/gif", 320, 200),
        ("assets/probe.webp", "image/webp", 512, 224),
        ("assets/probe.jpg", "image/jpeg", 320, 200),
    ] {
        let response =
            server.call_first_class("show_image", json!({"id": rel}));
        assert!(!is_tool_error(&response), "{rel}: {response}");
        assert_eq!(metadata(&response)["mime_type"], mime, "{rel}");
        assert_eq!(metadata(&response)["width"], w, "{rel}");
        assert_eq!(metadata(&response)["height"], h, "{rel}");
        assert_eq!(image_block(&response).unwrap()["mimeType"], mime);
    }
}

#[test]
fn exact_limit_admitted_one_over_refused() {
    let env = hermetic_env();
    plant_bytes(&env, "assets/exact.png", &png_bytes(1, 1, 524_288));
    plant_bytes(&env, "assets/over.png", &png_bytes(1, 1, 524_289));
    let mut server = start_server(&env);

    let ok = server
        .call_first_class("show_image", json!({"id": "assets/exact.png"}));
    assert!(!is_tool_error(&ok), "exact limit must admit: {ok}");
    assert!(image_block(&ok).is_some());

    let over = server
        .call_first_class("show_image", json!({"id": "assets/over.png"}));
    assert!(is_tool_error(&over), "response: {over}");
    let text = tool_text(&over);
    assert!(
        text.contains("524289") && text.contains("524288"),
        "oversize refusal names actual/max: {text}"
    );
    assert_failure_text_only(&over);
}

#[test]
fn lfs_pointer_and_magic_refusals() {
    let env = hermetic_env();
    plant_bytes(
        &env,
        "assets/pointer.png",
        b"version https://git-lfs.github.com/spec/v1\noid sha256:abc\nsize 10\n",
    );
    let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    jpg.resize(32, 0);
    plant_bytes(&env, "assets/fake.png", &jpg);
    plant_bytes(&env, "assets/random.png", b"not an image payload at all");
    plant_bytes(
        &env,
        "assets/pointer.bmp",
        b"version https://git-lfs.github.com/spec/v1\noid sha256:abc\nsize 10\n",
    );
    let mut server = start_server(&env);

    let pointer = server
        .call_first_class("show_image", json!({"id": "assets/pointer.png"}));
    assert!(is_tool_error(&pointer), "response: {pointer}");
    let text = tool_text(&pointer);
    assert!(
        text.contains("Git LFS pointer"),
        "pointer priority over magic: {text}"
    );
    assert_failure_text_only(&pointer);

    // Pointer detection also outranks suffix qualification, and the
    // multiplexed surface renders the identical diagnostic.
    let bmp_pointer = server
        .call_first_class("show_image", json!({"id": "assets/pointer.bmp"}));
    assert!(
        tool_text(&bmp_pointer).contains("Git LFS pointer"),
        "pointer priority over suffix: {}",
        tool_text(&bmp_pointer)
    );
    assert_failure_text_only(&bmp_pointer);
    let multiplexed_pointer =
        server.call_nb("nb.show_image", json!({"id": "assets/pointer.png"}));
    assert!(is_tool_error(&multiplexed_pointer));
    assert_eq!(tool_text(&multiplexed_pointer), text);
    assert_failure_text_only(&multiplexed_pointer);

    let mismatch = server
        .call_first_class("show_image", json!({"id": "assets/fake.png"}));
    let text = tool_text(&mismatch);
    assert!(
        text.contains("image/png") && text.contains("JPEG"),
        "mismatch names claimed/detected: {text}"
    );
    assert!(image_block(&mismatch).is_none());

    let unknown = server
        .call_first_class("show_image", json!({"id": "assets/random.png"}));
    let text = tool_text(&unknown);
    assert!(
        text.contains("unrecognized"),
        "unknown signature wording: {text}"
    );
    assert!(image_block(&unknown).is_none());
}

#[test]
fn truncated_header_succeeds_with_null_dimensions() {
    let env = hermetic_env();
    plant_bytes(
        &env,
        "assets/sig-only.png",
        &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
    );
    let mut server = start_server(&env);
    let response = server
        .call_first_class("show_image", json!({"id": "assets/sig-only.png"}));
    assert!(!is_tool_error(&response), "response: {response}");
    let meta = metadata(&response);
    assert!(meta["width"].is_null(), "width null: {meta}");
    assert!(meta["height"].is_null(), "height null: {meta}");
    assert!(image_block(&response).is_some());
}

#[test]
fn svg_metadata_plus_xml_and_refusals() {
    let env = hermetic_env();
    plant_bytes(
        &env,
        "assets/diagram.svg",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 640 480\"><rect/></svg>",
    );
    plant_bytes(&env, "assets/mismatched.svg", b"<svg><g></svg>");
    plant_bytes(&env, "assets/page.svg", b"<html><body>x</body></html>");
    plant_bytes(
        &env,
        "assets/doctype.svg",
        b"<!DOCTYPE svg><svg width=\"1\" height=\"2\"/>",
    );
    plant_bytes(
        &env,
        "assets/fake-doctype.svg",
        b"<!DOCTYPE html [<!-- [ -->]><html><!-- ]><svg/> --></html>",
    );
    plant_bytes(&env, "assets/binary.svg", &[0xFF, 0xFE, 0x3C, 0x73]);
    let mut server = start_server(&env);

    let ok = server
        .call_first_class("show_image", json!({"id": "assets/diagram.svg"}));
    assert!(!is_tool_error(&ok), "response: {ok}");
    let meta = metadata(&ok);
    assert_eq!(meta["mime_type"], "image/svg+xml");
    assert_eq!(meta["width"], 640);
    assert_eq!(meta["height"], 480);
    assert!(image_block(&ok).is_none(), "SVG has no ImageContent: {ok}");
    assert!(
        content_blocks(&ok)[1]["text"]
            .as_str()
            .unwrap()
            .contains("<svg"),
        "second block is the XML text: {ok}"
    );

    // Pinned: mismatched nesting passes root recognition (no
    // full-document validation) and returns inert.
    let mismatched = server.call_first_class(
        "show_image",
        json!({"id": "assets/mismatched.svg"}),
    );
    assert!(
        !is_tool_error(&mismatched),
        "mismatched nesting accepted inert: {mismatched}"
    );

    // Simple doctype prolog accepted; brackets inside doctype-subset
    // comments do not manufacture an SVG root.
    let doctype_ok = server
        .call_first_class("show_image", json!({"id": "assets/doctype.svg"}));
    assert!(!is_tool_error(&doctype_ok), "response: {doctype_ok}");
    assert_eq!(metadata(&doctype_ok)["width"], 1);
    assert_eq!(metadata(&doctype_ok)["height"], 2);

    // Multibyte content inside the doctype subset neither panics nor
    // confuses the scan.
    plant_bytes(
        &env,
        "assets/cafe.svg",
        "<!DOCTYPE svg [<!ENTITY café \"x\">]><svg width=\"3\" height=\"4\"/>"
            .as_bytes(),
    );
    let cafe = server
        .call_first_class("show_image", json!({"id": "assets/cafe.svg"}));
    assert!(!is_tool_error(&cafe), "response: {cafe}");
    assert_eq!(metadata(&cafe)["width"], 3);

    for rel in [
        "assets/page.svg",
        "assets/binary.svg",
        "assets/fake-doctype.svg",
    ] {
        let refused =
            server.call_first_class("show_image", json!({"id": rel}));
        assert!(is_tool_error(&refused), "{rel}: {refused}");
        assert!(image_block(&refused).is_none(), "{rel}: {refused}");
    }
}

#[test]
fn text_and_unsupported_targets_refuse() {
    let env = hermetic_env();
    plant_bytes(&env, "notes/probe.md", b"# Probe\n\nbody\n");
    plant_bytes(&env, "notes/probe.rst", b"Title\n=====\n\nbody\n");
    let mut gif = b"GIF89a".to_vec();
    gif.resize(16, 0);
    plant_bytes(&env, "assets/probe.bmp", &gif);
    plant_bytes(&env, "assets/probe.svgz", &gif);
    let mut server = start_server(&env);

    let text_target =
        server.call_first_class("show_image", json!({"id": "notes/probe.md"}));
    assert!(is_tool_error(&text_target), "response: {text_target}");
    assert!(
        tool_text(&text_target).contains("use `show`"),
        "textual refusal hints show: {}",
        tool_text(&text_target)
    );

    // Textual guidance is conditional on the payload, not a hardcoded
    // extension list: .rst hints `show` too.
    let rst_target = server
        .call_first_class("show_image", json!({"id": "notes/probe.rst"}));
    assert!(is_tool_error(&rst_target), "response: {rst_target}");
    assert!(
        tool_text(&rst_target).contains("use `show`"),
        "rst textual refusal hints show: {}",
        tool_text(&rst_target)
    );

    for rel in ["assets/probe.bmp", "assets/probe.svgz"] {
        let refused =
            server.call_first_class("show_image", json!({"id": rel}));
        assert!(is_tool_error(&refused), "{rel}: {refused}");
        assert!(
            tool_text(&refused).contains("not supported"),
            "{rel} unsupported wording: {}",
            tool_text(&refused)
        );
        assert!(image_block(&refused).is_none());
    }
}

#[test]
fn show_hints_supported_only_including_dotted_paths() {
    let env = hermetic_env();
    plant_bytes(&env, "assets/probe.png", &png_bytes(1, 1, 32));
    plant_bytes(&env, "folder.with.dots/img.v2.png", &png_bytes(1, 1, 32));
    let mut gif = b"GIF89a".to_vec();
    gif.resize(16, 0);
    plant_bytes(&env, "assets/probe.bmp", &gif);
    let mut server = start_server(&env);

    for rel in ["assets/probe.png", "folder.with.dots/img.v2.png"] {
        let response = server.call_first_class("show", json!({"id": rel}));
        assert!(is_tool_error(&response), "{rel}: {response}");
        assert!(
            tool_text(&response).contains("show_image"),
            "{rel} hints show_image: {}",
            tool_text(&response)
        );
    }

    // A directory whose name carries an image suffix keeps the folder
    // refusal (actual_type folder wins over the suffix hint).
    fs::create_dir_all(env.notebook_dir().join("assets/folder.png")).unwrap();
    let folder =
        server.call_first_class("show", json!({"id": "assets/folder.png"}));
    assert!(is_tool_error(&folder), "response: {folder}");
    let folder_text = tool_text(&folder);
    assert!(
        folder_text.contains("folders") && !folder_text.contains("show_image"),
        "folder target keeps folders guidance: {folder_text}"
    );
    let folder_mux =
        server.call_nb("nb.show", json!({"id": "assets/folder.png"}));
    assert!(is_tool_error(&folder_mux), "response: {folder_mux}");
    let folder_mux_text = tool_text(&folder_mux);
    assert!(
        folder_mux_text.contains("folders")
            && !folder_mux_text.contains("show_image"),
        "multiplexed folder target keeps folders guidance: {folder_mux_text}"
    );

    let bmp =
        server.call_first_class("show", json!({"id": "assets/probe.bmp"}));
    assert!(is_tool_error(&bmp), "response: {bmp}");
    assert!(
        !tool_text(&bmp).contains("show_image"),
        "unsupported format has no dead-end hint: {}",
        tool_text(&bmp)
    );
}

#[test]
fn confinement_qualified_and_missing_refusals() {
    let env = hermetic_env();
    plant_bytes(&env, "assets/probe.png", &png_bytes(1, 1, 32));
    let mut server = start_server(&env);

    for (id, needle) in [
        ("../outside.png", "escapes"),
        ("probebook:assets/probe.png", "bare notebook-relative"),
    ] {
        let response =
            server.call_first_class("show_image", json!({"id": id}));
        assert!(is_tool_error(&response), "{id}: {response}");
        assert!(
            tool_text(&response).contains(needle),
            "{id} refusal wording: {}",
            tool_text(&response)
        );
        assert!(image_block(&response).is_none());
    }

    // Qualified input refuses even when the qualifier matches the
    // notebook argument (no split-and-match routing).
    let matching = format!("{TEST_NOTEBOOK}:assets/probe.png");
    let qualified = server.call_first_class(
        "show_image",
        json!({"id": matching, "notebook": TEST_NOTEBOOK}),
    );
    assert!(is_tool_error(&qualified), "response: {qualified}");
    assert!(
        tool_text(&qualified).contains("bare notebook-relative"),
        "matching qualified refusal: {}",
        tool_text(&qualified)
    );
    assert!(image_block(&qualified).is_none());

    // Conflicting notebook argument: qualified input still refuses
    // outright (no split-and-match against the argument).
    let conflicting = server.call_first_class(
        "show_image",
        json!({"id": matching, "notebook": "other-book"}),
    );
    assert!(is_tool_error(&conflicting), "response: {conflicting}");
    assert!(
        tool_text(&conflicting).contains("bare notebook-relative"),
        "conflicting qualified refusal: {}",
        tool_text(&conflicting)
    );
    assert!(image_block(&conflicting).is_none());

    // Nonregular targets refuse before any read.
    fs::create_dir_all(env.notebook_dir().join("assets/adir.png")).unwrap();
    let nonregular = server
        .call_first_class("show_image", json!({"id": "assets/adir.png"}));
    assert!(is_tool_error(&nonregular), "response: {nonregular}");
    assert!(
        tool_text(&nonregular).contains("not a regular file"),
        "nonregular refusal: {}",
        tool_text(&nonregular)
    );

    let absolute = env
        .notebook_dir()
        .join("assets/probe.png")
        .to_string_lossy()
        .into_owned();
    let response =
        server.call_first_class("show_image", json!({"id": absolute}));
    assert!(is_tool_error(&response), "absolute: {response}");
    assert!(image_block(&response).is_none());

    let missing = server
        .call_first_class("show_image", json!({"id": "assets/missing.png"}));
    assert!(is_tool_error(&missing), "response: {missing}");
    assert!(image_block(&missing).is_none());

    let numeric =
        server.call_first_class("show_image", json!({"id": "assets/1"}));
    assert!(
        is_tool_error(&numeric),
        "numeric literal missing: {numeric}"
    );
    assert!(
        tool_text(&numeric).contains("not found:"),
        "numeric literal is the pinned NotFound diagnostic: {}",
        tool_text(&numeric)
    );
    assert_failure_text_only(&numeric);

    let no_notebook = server.call_first_class(
        "show_image",
        json!({"id": "assets/probe.png", "notebook": "no-such-notebook"}),
    );
    assert!(is_tool_error(&no_notebook), "response: {no_notebook}");
    assert!(
        !env.env.nb_dir().join("no-such-notebook").exists(),
        "missing notebook must not be created"
    );
}

#[cfg(unix)]
#[test]
fn symlink_escape_refuses() {
    let env = hermetic_env();
    let outside = env.env.working_dir().join("outside.png");
    fs::write(&outside, png_bytes(1, 1, 32)).unwrap();
    let link = env.notebook_dir().join("assets/escape.png");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    // In-root symlink to an oversize target: the component refuses
    // before any length is reported through the link.
    plant_bytes(&env, "assets/big.png", &png_bytes(1, 1, 524_289));
    std::os::unix::fs::symlink(
        "big.png",
        env.notebook_dir().join("assets/link.png"),
    )
    .unwrap();
    let mut server = start_server(&env);
    let response = server
        .call_first_class("show_image", json!({"id": "assets/escape.png"}));
    assert!(is_tool_error(&response), "response: {response}");
    assert!(image_block(&response).is_none());

    let in_root = server
        .call_first_class("show_image", json!({"id": "assets/link.png"}));
    assert!(is_tool_error(&in_root), "response: {in_root}");
    let text = tool_text(&in_root);
    assert!(
        text.contains("symbolic link"),
        "in-root symlink component refused: {text}"
    );
    assert!(
        !text.contains("524289"),
        "no target length disclosed through the link: {text}"
    );
    assert!(image_block(&in_root).is_none());

    // Foreign oversize target through a symlink: refused as a link,
    // with the foreign length never reported.
    let outside_big = env.env.working_dir().join("outside-big.png");
    fs::write(&outside_big, png_bytes(1, 1, 524_290)).unwrap();
    std::os::unix::fs::symlink(
        &outside_big,
        env.notebook_dir().join("assets/escape-big.png"),
    )
    .unwrap();
    let foreign = server.call_first_class(
        "show_image",
        json!({"id": "assets/escape-big.png"}),
    );
    assert!(is_tool_error(&foreign), "response: {foreign}");
    let text = tool_text(&foreign);
    assert!(
        text.contains("symbolic link") && !text.contains("524290"),
        "foreign oversize refused without length disclosure: {text}"
    );
    assert!(image_block(&foreign).is_none());
}

#[test]
fn exact_path_wins_over_title_shadowing() {
    let env = hermetic_env();
    plant_bytes(&env, "assets/img.png", &png_bytes(2, 2, 32));
    plant_bytes(&env, "notes/other.md", b"# assets/img.png\n\ntext note\n");
    let mut server = start_server(&env);
    let response =
        server.call_first_class("show_image", json!({"id": "assets/img.png"}));
    assert!(!is_tool_error(&response), "response: {response}");
    assert_eq!(metadata(&response)["path"], "assets/img.png");
    assert!(image_block(&response).is_some());
}

#[test]
fn indexed_numeric_id_paths_only_and_show_hint() {
    let env = hermetic_env();
    let source = env.env.working_dir().join("payload.png");
    fs::write(&source, png_bytes(4, 4, 48)).unwrap();
    let mut server =
        start_server_with_args(&env, &["--allow-nontextual-without-lfs"]);
    let imported = server.call_first_class(
        "import",
        json!({
            "source": source.to_string_lossy(),
            "folder": "assets",
            "filename": "probe.png",
        }),
    );
    assert!(!is_tool_error(&imported), "import: {imported}");
    let op = tool_json(&imported)["ops"][0].clone();
    let numeric_id = op["numeric_id"]
        .as_u64()
        .expect("imported binary is indexed");
    let numeric_selector = format!("assets/{numeric_id}");
    assert!(
        op["selector"]
            .as_str()
            .unwrap()
            .ends_with(&numeric_selector),
        "import selector carries the numeric id: {op}"
    );

    // show_image performs no numeric fallback: the literal numeric
    // path does not exist, so the read is a typed NotFound.
    let numeric =
        server.call_first_class("show_image", json!({"id": numeric_selector}));
    assert!(is_tool_error(&numeric), "response: {numeric}");
    assert!(image_block(&numeric).is_none());
    assert_failure_text_only(&numeric);

    // show on the numeric id resolves the png (single lookup) and its
    // refusal hints show_image with the listed/imported path.
    let shown =
        server.call_first_class("show", json!({"id": numeric_selector}));
    assert!(is_tool_error(&shown), "response: {shown}");
    assert!(
        tool_text(&shown).contains("show_image"),
        "numeric show hints show_image: {}",
        tool_text(&shown)
    );

    // The path-shaped selector reads the image normally.
    let by_path = server
        .call_first_class("show_image", json!({"id": "assets/probe.png"}));
    assert!(!is_tool_error(&by_path), "response: {by_path}");
    assert!(image_block(&by_path).is_some());
}
