use std::fs;

use serde_json::json;

use super::harness::*;

#[test]
fn first_class_status_works() {
    let env = hermetic_env();
    // Native status reports porcelain dirt; a clean tree yields empty
    // output, so plant an untracked file and expect it reported.
    fs::write(env.notebook_dir().join("status-probe.md"), "probe\n").unwrap();
    let mut server = start_server(&env);
    let response = server.call_first_class("status", json!({}));
    assert!(!is_tool_error(&response), "response: {response}");
    assert!(tool_text(&response).contains("status-probe.md"));
}

#[test]
fn status_clean_notebook_renders_owned_clean_signal() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let expected = format!("{TEST_NOTEBOOK}: clean");
    let first_class = server.call_first_class("status", json!({}));
    assert!(!is_tool_error(&first_class), "response: {first_class}");
    assert_eq!(tool_text(&first_class), expected);
    let multiplexed = server.call_nb("nb.status", json!({}));
    assert!(!is_tool_error(&multiplexed), "response: {multiplexed}");
    assert_eq!(tool_text(&multiplexed), expected);
}

#[test]
fn status_missing_notebook_is_typed_error_and_creates_nothing() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    for (label, response) in [
        (
            "first-class",
            server.call_first_class(
                "status",
                json!({"notebook": "status-missing-notebook"}),
            ),
        ),
        (
            "multiplexed",
            server.call_nb(
                "nb.status",
                json!({"notebook": "status-missing-notebook"}),
            ),
        ),
    ] {
        assert!(is_tool_error(&response), "{label}: {response}");
        assert!(
            tool_text(&response).contains("status-missing-notebook"),
            "{label} typed error names the notebook; got: {}",
            tool_text(&response)
        );
    }
    assert!(
        !env.env.nb_dir().join("status-missing-notebook").exists(),
        "status on a missing notebook must create nothing"
    );
}

#[test]
fn first_class_notebooks_works() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server.call_first_class("notebooks", json!({}));
    assert!(!is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains(TEST_NOTEBOOK),
        "notebooks should name the fixture notebook; got: {text}"
    );
    assert!(
        text.contains("(default)"),
        "server-resolved default should be annotated; got: {text}"
    );
}

#[test]
fn first_class_tasks_non_recursive_works() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response =
        server.call_first_class("tasks", json!({"recursive": false}));
    assert!(!is_tool_error(&response), "response: {response}");
    assert_eq!(tool_text(&response), "0 tasks.");
}

#[test]
fn first_class_todos_empty_works() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server.call_first_class("todos", json!({}));
    assert!(!is_tool_error(&response), "response: {response}");
}

#[test]
fn first_class_folders_works() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server.call_first_class("folders", json!({}));
    assert!(!is_tool_error(&response), "response: {response}");
    assert_eq!(tool_text(&response), "[]");
}

#[test]
fn per_command_notebook_never_overrides_store() {
    // A notebook existing only in a *different* store must not be
    // reachable by naming it: the notebook argument selects a name
    // within the server's store, never the store itself.
    let other = nb_api::testing::NbTestEnv::builder()
        .notebook("other-store-only")
        .build_hermetic()
        .expect("second hermetic store");
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server
        .call_first_class("list", json!({"notebook": "other-store-only"}));
    assert!(is_tool_error(&response), "response: {response}");
    assert!(
        !env.env.nb_dir().join("other-store-only").exists(),
        "named notebook must not be created in the server store"
    );
    assert!(
        other.nb_dir().join("other-store-only").is_dir(),
        "sanity: notebook exists in the other store"
    );
}

#[test]
fn first_class_tasks_status_schema_is_plain_type() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server.list_tools();
    let tools = response["result"]["tools"].as_array().unwrap();
    for tool_name in ["tasks", "todos"] {
        let tool = tools
            .iter()
            .find(|t| t["name"].as_str().unwrap() == tool_name)
            .unwrap();
        let schema = &tool["inputSchema"];
        let status_prop = &schema["properties"]["status"];
        // status should be a plain string enum or $ref, not a nullable union
        assert!(
            status_prop.get("anyOf").is_none()
                && status_prop.get("oneOf").is_none(),
            "{tool_name}.status should not be a nullable union"
        );
        // status should be a string type or $ref to the state enum
        let is_string_type = status_prop["type"].as_str() == Some("string");
        let has_ref = status_prop["$ref"].is_string();
        assert!(
            is_string_type || has_ref,
            "{tool_name}.status should be string type or $ref, got: {status_prop}"
        );
        // status should not be in required array
        let required = schema["required"].as_array();
        if let Some(req) = required {
            assert!(
                !req.iter().any(|r| r.as_str() == Some("status")),
                "{tool_name}.status should not be required"
            );
        }
    }
}

// Cross-surface equivalence for pure-CLI reads.

#[test]
fn cross_surface_status_equivalence() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    // Read-only: both should return status output
    let multiplexed = server.call_nb("nb.status", json!({}));
    let first_class = server.call_first_class("status", json!({}));
    assert!(!is_tool_error(&multiplexed), "multiplexed: {multiplexed}");
    assert!(!is_tool_error(&first_class), "first_class: {first_class}");
    assert_eq!(tool_text(&multiplexed), tool_text(&first_class));
}

#[test]
fn cross_surface_list_equivalence() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    // Read-only: both should return list output
    let multiplexed = server.call_nb("nb.list", json!({}));
    let first_class = server.call_first_class("list", json!({}));
    assert!(!is_tool_error(&multiplexed), "multiplexed: {multiplexed}");
    assert!(!is_tool_error(&first_class), "first_class: {first_class}");
    assert_eq!(tool_text(&multiplexed), tool_text(&first_class));
}

// Removed `edit` surface regressions.

#[test]
fn nb_edit_subcommand_is_rejected_with_recovery_guidance() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server.call_nb(
        "nb.edit",
        json!({
            "id": format!("{TEST_NOTEBOOK}:session-notes/test.md"),
            "content": "Updated content.",
            "mode": "overwrite",
        }),
    );
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("removed"),
        "nb.edit rejection should mention removal, got: {text}"
    );
    for tool in [
        "replace_note_body",
        "edit_note_substring",
        "edit_note_lines",
        "retitle_note",
        "edit_note_tags",
    ] {
        assert!(
            text.contains(tool),
            "nb.edit rejection should name {tool}, got: {text}"
        );
    }
}

#[test]
fn direct_only_tools_have_no_multiplexed_alias() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    for tool in [
        "replace_note_body",
        "edit_note_substring",
        "edit_note_lines",
        "retitle_note",
        "edit_note_tags",
        "show_note_lines",
        "search_note_lines",
    ] {
        let response = server.call_nb(tool, json!({}));
        assert!(is_tool_error(&response), "{tool}: {response}");
        let text = tool_text(&response);
        assert!(
            text.contains("direct-only"),
            "{tool} rejection should say direct-only, got: {text}"
        );
        assert!(
            text.contains(tool),
            "{tool} rejection should name the direct tool, got: {text}"
        );
    }
}

#[test]
fn list_renders_typed_entries_on_both_surfaces() {
    let env = hermetic_env();
    // Plant an unindexed file: list rendering must omit the
    // numeric segment gracefully (no `#0`, no trailing separator).
    fs::write(env.notebook_dir().join("probe.md"), "# Probe\n\nbody\n")
        .unwrap();
    let mut server = start_server(&env);
    let expected = format!("{TEST_NOTEBOOK}:probe.md | probe.md | note");
    let first_class = server.call_first_class("list", json!({}));
    assert_exact_text("first-class list", &first_class, &expected);
    let multiplexed = server.call_nb("nb.list", json!({}));
    assert_exact_text("multiplexed nb.list", &multiplexed, &expected);
}

#[test]
fn list_empty_scope_renders_empty_signal_on_both_surfaces() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let first_class = server.call_first_class("list", json!({}));
    assert_exact_text("first-class list", &first_class, "[]");
    let multiplexed = server.call_nb("nb.list", json!({}));
    assert_exact_text("multiplexed nb.list", &multiplexed, "[]");
}

#[test]
fn folders_render_typed_entries_on_both_surfaces() {
    let env = hermetic_env();
    fs::create_dir(env.notebook_dir().join("probe-folder")).unwrap();
    let mut server = start_server(&env);
    let expected =
        format!("{TEST_NOTEBOOK}:probe-folder | probe-folder | folder");
    let first_class = server.call_first_class("folders", json!({}));
    assert_exact_text("first-class folders", &first_class, &expected);
    let multiplexed = server.call_nb("nb.folders", json!({}));
    assert_exact_text("multiplexed nb.folders", &multiplexed, &expected);
}

#[test]
fn missing_notebook_listing_is_typed_error_not_empty_signal() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server
        .call_first_class("list", json!({"notebook": "no-such-notebook"}));
    assert!(is_tool_error(&response), "response: {response}");
    let text = tool_text(&response);
    assert!(
        text.contains("no-such-notebook"),
        "typed missing-notebook error should name the notebook; got: {text}"
    );
    assert!(
        !env.env.nb_dir().join("no-such-notebook").exists(),
        "read of a missing notebook must create nothing"
    );
}

// Help-text consistency: add/todo guidance must name the Note/Todo kinds
// everywhere help describes them (detailed entries and nb overview).

#[test]
fn help_add_todo_descriptions_name_note_todo_kinds() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    for query in ["nb.add", "add"] {
        let description = help_description(&mut server, query);
        assert!(
            description.contains("DocumentKind::Note"),
            "{query} help should name DocumentKind::Note; got: {description}"
        );
        assert!(
            description.contains("`todo`"),
            "{query} help should point at todo; got: {description}"
        );
    }
    for query in ["nb.todo", "todo"] {
        let description = help_description(&mut server, query);
        assert!(
            description.contains("DocumentKind::Todo"),
            "{query} help should name DocumentKind::Todo; got: {description}"
        );
        assert!(
            description.contains("`add`"),
            "{query} help should contrast with add; got: {description}"
        );
    }
    // nb overview entries carry the short pointer form (both arrays).
    let response = server.call_help("nb");
    let help = tool_json(&response);
    let first_class = help["first_class_tools"].as_array().unwrap();
    let entry = |tool: &str| {
        first_class
            .iter()
            .find(|t| t["tool"].as_str() == Some(tool))
            .unwrap()["description"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(
        entry("add").contains("`todo`"),
        "nb overview add entry should point at todo"
    );
    assert!(
        entry("todo").contains("`add`"),
        "nb overview todo entry should contrast with add"
    );
    let commands = help["commands"].as_array().unwrap();
    let command_entry = |command: &str| {
        commands
            .iter()
            .find(|t| t["command"].as_str() == Some(command))
            .unwrap()["description"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(
        command_entry("nb.add").contains("DocumentKind::Note")
            && command_entry("nb.add").contains("`todo`"),
        "nb commands nb.add entry should name the Note kind and point at todo"
    );
    assert!(
        command_entry("nb.todo").contains("DocumentKind::Todo")
            && command_entry("nb.todo").contains("`add`"),
        "nb commands nb.todo entry should name the Todo kind and contrast with add"
    );
}
