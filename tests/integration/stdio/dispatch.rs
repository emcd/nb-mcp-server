use serde_json::{Value, json};

use super::harness::*;

#[test]
fn nb_tool_rejects_non_object_args_payloads() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    for args in [
        json!("{\"value\":\"ok\"}"),
        json!(["ok"]),
        json!(42),
        json!(true),
    ] {
        let response = server.call_nb("nb.status", args);
        assert!(is_tool_error(&response), "response: {response}");
        assert!(tool_text(&response).contains("args must be a JSON object"));
    }
}

#[test]
fn nb_tool_defaults_null_and_empty_args_objects() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    for args in [Value::Null, json!({})] {
        let response = server.call_nb("nb.status", args);
        assert!(!is_tool_error(&response), "response: {response}");
    }
}

#[test]
fn nb_tool_rejects_unknown_command_args() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let add_response = server.call_nb(
        "nb.add",
        json!({
            "selector": "coordination/general",
            "title": "Wrong field",
            "content": "Should fail."
        }),
    );
    assert!(is_tool_error(&add_response), "response: {add_response}");
    assert!(tool_text(&add_response).contains("unknown field `selector`"));
    let status_response =
        server.call_nb("nb.status", json!({"folder": "coordination"}));
    assert!(
        is_tool_error(&status_response),
        "response: {status_response}"
    );
    assert!(tool_text(&status_response).contains("unknown field `folder`"));
}

#[test]
fn nb_tool_reports_folder_required_before_running_nb() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let response = server.call_nb(
        "nb.add",
        json!({"title": "No Folder", "content": "Should fail."}),
    );
    assert!(is_tool_error(&response), "response: {response}");
    assert!(tool_text(&response).contains("require `folder`"));
    // Nothing was written: the notebook still holds no notes.
    let listed = server.call_nb("nb.list", json!({}));
    assert!(!is_tool_error(&listed), "list response: {listed}");
    assert!(
        tool_text(&listed).contains("[]"),
        "folder-required refusal must not create a note; got: {}",
        tool_text(&listed)
    );
}

#[test]
fn nb_tool_rejects_selector_like_routing_fields() {
    let env = hermetic_env();
    let mut server = start_server(&env);
    let invalid_notebook = server.call_nb(
        "nb.add",
        json!({
            "notebook": "agentmux:coordination",
            "folder": "coordination",
            "title": "Bad notebook",
            "content": "Should fail."
        }),
    );
    assert!(
        is_tool_error(&invalid_notebook),
        "response: {invalid_notebook}"
    );
    assert!(tool_text(&invalid_notebook).contains("Invalid `notebook`"));
    let invalid_folder = server.call_nb(
        "nb.add",
        json!({
            "notebook": "agentmux",
            "folder": "agentmux:coordination",
            "title": "Bad folder",
            "content": "Should fail."
        }),
    );
    assert!(is_tool_error(&invalid_folder), "response: {invalid_folder}");
    assert!(tool_text(&invalid_folder).contains("Invalid folder path"));
}
