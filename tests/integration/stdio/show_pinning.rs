//! Show precedence pinning (63): a single `show_note` call resolves
//! exact path, then numeric id, then root-scope exact title, on
//! both surfaces; folder targets refuse typed, never reroute.

use std::fs;

use serde_json::{Value, json};

use super::harness::*;

fn add_routing_note(server: &mut McpProcess) -> Value {
    let response = server.call_first_class(
        "add",
        json!({
            "folder": "session-notes",
            "title": "Routing Probe",
            "content": "routing body\n",
        }),
    );
    assert!(!is_tool_error(&response), "add response: {response}");
    tool_json(&response)
}

fn shown_path(response: &Value) -> String {
    tool_json(response)["path"].as_str().unwrap().to_string()
}

#[test]
fn show_exact_path_and_qualified_selector_agree_on_both_surfaces() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let outcome = add_routing_note(&mut server);
    let path = outcome["ops"][0]["path"].as_str().unwrap().to_string();
    let selector = outcome["ops"][0]["selector"].as_str().unwrap().to_string();
    for id in [format!("{TEST_NOTEBOOK}:{path}"), selector] {
        let first_class = server.call_first_class("show", json!({"id": id}));
        assert!(
            !is_tool_error(&first_class),
            "first-class show {id}: {first_class}"
        );
        assert_eq!(shown_path(&first_class), path);
        let multiplexed = server.call_nb("nb.show", json!({"id": id}));
        assert!(
            !is_tool_error(&multiplexed),
            "multiplexed show {id}: {multiplexed}"
        );
        assert_eq!(shown_path(&multiplexed), path);
    }
}

#[test]
fn show_numeric_id_resolves_same_note() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let outcome = add_routing_note(&mut server);
    let path = outcome["ops"][0]["path"].as_str().unwrap().to_string();
    let numeric_id = outcome["ops"][0]["numeric_id"].as_u64().unwrap();
    let response = server.call_first_class(
        "show",
        json!({"id": format!("session-notes/{numeric_id}")}),
    );
    assert!(!is_tool_error(&response), "response: {response}");
    let shown = tool_json(&response);
    assert_eq!(shown["path"].as_str(), Some(path.as_str()));
    assert_eq!(shown["numeric_id"].as_u64(), Some(numeric_id));
}

#[test]
fn show_root_scope_exact_title_resolves() {
    let env = hermetic_env();
    fs::write(
        env.notebook_dir().join("root_probe.md"),
        "# Root Probe Title\n\nroot body\n",
    )
    .unwrap();
    let mut server = start_server(&env);
    for surface in ["first_class", "multiplexed"] {
        let response = if surface == "first_class" {
            server.call_first_class("show", json!({"id": "Root Probe Title"}))
        } else {
            server.call_nb("nb.show", json!({"id": "Root Probe Title"}))
        };
        assert!(
            !is_tool_error(&response),
            "{surface} title show: {response}"
        );
        assert_eq!(shown_path(&response), "root_probe.md");
    }
}

#[test]
fn show_dead_numeric_id_never_resolves_to_another_note() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let outcome = add_routing_note(&mut server);
    let numeric_id = outcome["ops"][0]["numeric_id"].as_u64().unwrap();
    let selector = outcome["ops"][0]["selector"].as_str().unwrap().to_string();
    // Delete the note: its numeric slot dies with it.
    let deleted = server.call_first_class("delete", json!({"id": selector}));
    assert!(!is_tool_error(&deleted), "delete response: {deleted}");
    let dead = server.call_first_class(
        "show",
        json!({"id": format!("session-notes/{numeric_id}")}),
    );
    assert!(
        is_tool_error(&dead),
        "dead numeric id must not resolve; got: {dead}"
    );
}

#[test]
fn show_folder_target_refuses_typed_on_both_surfaces() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    add_routing_note(&mut server);
    let target = format!("{TEST_NOTEBOOK}:session-notes");
    for (label, response) in [
        (
            "first-class",
            server.call_first_class("show", json!({"id": target.clone()})),
        ),
        (
            "multiplexed",
            server.call_nb("nb.show", json!({"id": target})),
        ),
    ] {
        assert!(is_tool_error(&response), "{label}: {response}");
        let text = tool_text(&response);
        assert!(
            text.contains("session-notes"),
            "{label} folder error names target; got: {text}"
        );
        assert!(
            text.contains("folders") && text.contains("list"),
            "{label} folder error guides to folders/list; got: {text}"
        );
    }
}
