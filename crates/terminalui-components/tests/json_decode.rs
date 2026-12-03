//! Every component kind that this crate registers must survive a JSON
//! round-trip through `Tree`, because restoration derives from the same
//! `Serialize`/`Deserialize` pair that produces the state.

use serde_json::{json, Value};
use terminalui_components::button::{Button, ButtonVariant};
use terminalui_components::separator::Separator;
use terminalui_components::spinner::Spinner;
use terminalui_components::stat::Stat;
use terminalui_core::{node, registered_kinds, Node, Stack, Text, Tree};

fn round_trip(node: Node) -> String {
    let tree = Tree::new(node);
    let json = tree.to_json().expect("serialize");
    let restored = Tree::from_json(&json).expect("decode");
    let again = restored.to_json().expect("re-serialize");
    assert_eq!(again, json, "round-trip changed the JSON");
    json
}

#[test]
fn button_round_trips_with_its_children() {
    let json = round_trip(node("root", Button::new(ButtonVariant::Primary, "Save")));
    let value: Value = serde_json::from_str(&json).expect("json");
    assert_eq!(value["root"]["kind"], "button");
    assert_eq!(value["root"]["view"]["children"][0]["kind"], "text");
}

#[test]
fn spinner_round_trips_including_its_elapsed_state() {
    round_trip(node("root", Spinner::new().with_label("working")));
}

#[test]
fn separator_and_stat_round_trip() {
    round_trip(node("sep", Separator::new()));
    round_trip(node("stat", Stat::new("Revenue", "1.2M")));
}

#[test]
fn nested_containers_round_trip() {
    round_trip(node(
        "outer",
        Stack::vertical().children(vec![
            node(
                "inner",
                Stack::horizontal().children(vec![node("leaf", Text::new("x"))]),
            ),
            node("btn", Button::new(ButtonVariant::Primary, "OK")),
        ]),
    ));
}

#[test]
fn every_registered_component_kind_is_decodable() {
    // A kind is only useful if the JSON that mentions it can be read back,
    // so probe each one with an empty payload and require a schema error
    // rather than an "unknown kind" error.
    let kinds = registered_kinds();
    for kind in &kinds {
        let json = json!({
            "focus": null,
            "root": {"id": "root", "kind": kind, "view": {}, "hidden": false},
        })
        .to_string();
        if let Err(error) = Tree::from_json(&json) {
            let message = error.to_string();
            assert!(
                !message.contains("unknown view kind"),
                "kind `{kind}` is not registered: {message}"
            );
        }
    }
}

#[test]
fn every_component_view_type_is_registered() {
    // Keep this list honest: it mirrors the `view_kind!` declarations in the
    // crate. A missing entry means a component cannot be restored.
    let expected = [
        "autocomplete",
        "badge",
        "bar_chart",
        "box_plot",
        "breadcrumb",
        "button",
        "candle_chart",
        "checkbox",
        "command_palette",
        "console",
        "context_menu",
        "dialog",
        "diff",
        "dropdown_menu",
        "expandable",
        "floating_box",
        "form",
        "form_field",
        "gauge",
        "grid",
        "input",
        "kbd",
        "line_chart",
        "list",
        "overlay",
        "pagination",
        "panel",
        "pie_chart",
        "popover",
        "progress",
        "radio_group",
        "rich_text",
        "select",
        "separator",
        "slider",
        "sparkline",
        "spinner",
        "stat",
        "status_bar",
        "stepper",
        "switch",
        "tab",
        "table",
        "table_cell",
        "table_row",
        "tabs",
        "toast",
        "tooltip",
        "tree_view",
    ];
    let registered = registered_kinds();
    for kind in expected {
        assert!(registered.contains(&kind), "missing kind `{kind}`");
    }
}
