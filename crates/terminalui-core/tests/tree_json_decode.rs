//! JSON round-trip for the tree: restore what `to_json` produced, and fail
//! loudly on anything that does not match the schema.

use ratatui::layout::Constraint;
use serde::{Deserialize, Serialize};
use serde_json::json;
use terminalui_core::{
    node, registered_kinds, Node, Pane, Spacer, Stack, Text, Tree, TreeDecodeError,
};

fn tree() -> Tree {
    Tree::new(node(
        "root",
        Stack::vertical()
            .gap(1)
            .constraints(vec![Constraint::Length(3), Constraint::Fill(1)])
            .children(vec![
                node("title", Text::new("hello")),
                node("body", Pane::new(vec![node("page", Spacer::new())])),
            ]),
    ))
}

#[test]
fn a_serialized_tree_decodes_back_to_the_same_json() {
    let original = tree();
    let json = original.to_json().expect("serialize");
    let restored = Tree::from_json(&json).expect("decode");
    assert_eq!(restored.to_json().expect("re-serialize"), json);
}

#[test]
fn decoded_state_is_the_state_that_was_serialized() {
    let json = tree().to_json().expect("serialize");
    let restored = Tree::from_json(&json).expect("decode");

    assert!(restored.find::<Text>("title").is_some());
    assert!(restored.find::<Pane>("body").is_some());
    assert!(restored.find::<Spacer>("page").is_some());
}

#[test]
fn hidden_nodes_survive_the_round_trip() {
    let mut root = node("outer", Stack::vertical());
    let mut hidden = node("inner", Text::new("secret"));
    hidden.set_hidden(true);
    root.view
        .as_any()
        .downcast_mut::<Stack>()
        .unwrap()
        .set_children(vec![hidden]);

    let json = Tree::new(root).to_json().expect("serialize");
    let restored = Tree::from_json(&json).expect("decode");

    assert_eq!(restored.to_json().expect("re-serialize"), json);
    assert!(matches!(
        serde_json::from_str::<serde_json::Value>(&json).expect("json")["root"]["view"]["children"]
            [0]["hidden"],
        serde_json::Value::Bool(true)
    ));
}

#[test]
fn focus_is_restored_by_id() {
    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct FocusLabel {
        label: String,
    }

    terminalui_core::view_kind!(FocusLabel => "focus_label");

    impl terminalui_core::View for FocusLabel {
        fn as_any(&mut self) -> &mut dyn std::any::Any {
            self
        }
        fn as_any_ref(&self) -> &dyn std::any::Any {
            self
        }
        fn render(
            &mut self,
            _area: ratatui::layout::Rect,
            _buffer: &mut ratatui::buffer::Buffer,
            _context: &mut terminalui_core::Context,
            _theme: &terminalui_core::Theme,
        ) {
        }
        fn handle_event(
            &mut self,
            _event: &terminalui_core::InputEvent,
            _context: &mut terminalui_core::Context,
        ) -> terminalui_core::Outcome {
            terminalui_core::Outcome::Ignored
        }
        fn focusable(&self) -> bool {
            true
        }
    }

    let root = node(
        "root",
        Stack::vertical().children(vec![
            node("first", FocusLabel { label: "a".into() }),
            node("second", FocusLabel { label: "b".into() }),
        ]),
    );
    let mut tree = Tree::new(root);
    assert!(tree.focus("second"));

    let json = tree.to_json().expect("serialize");
    let restored = Tree::from_json(&json).expect("decode");
    assert_eq!(restored.focused_id(), Some("second"));
}

#[test]
fn an_unregistered_kind_is_rejected() {
    let json = json!({
        "focus": null,
        "root": {"id": "root", "kind": "not_a_view", "view": {}, "hidden": false},
    })
    .to_string();

    let error = Tree::from_json(&json)
        .err()
        .expect("unknown kind must fail");
    assert!(error.to_string().contains("not_a_view"), "{error}");
}

#[test]
fn a_payload_that_does_not_match_its_component_is_rejected() {
    let json = json!({
        "focus": null,
        "root": {
            "id": "root",
            "kind": "text",
            "view": {"content": "x", "style": {"bold": true, "italic": false,
                "underline": false, "foreground": null, "background": null},
                "surprise": 1},
            "hidden": false,
        },
    })
    .to_string();

    let error = Tree::from_json(&json)
        .err()
        .expect("unknown field must fail");
    assert!(error.to_string().contains("surprise"), "{error}");
}

#[test]
fn a_missing_required_field_is_rejected() {
    let json = json!({
        "focus": null,
        "root": {"id": "root", "kind": "text", "view": {"content": "x"}, "hidden": false},
    })
    .to_string();

    let error = Tree::from_json(&json)
        .err()
        .expect("missing field must fail");
    assert!(error.to_string().contains("style"), "{error}");
}

#[test]
fn a_node_with_an_unknown_key_is_rejected() {
    let json = json!({
        "focus": null,
        "root": {"id": "root", "kind": "spacer", "view": {}, "hidden": false, "extra": 1},
    })
    .to_string();

    let error = Tree::from_json(&json)
        .err()
        .expect("unknown node key must fail");
    assert!(error.to_string().contains("extra"), "{error}");
}

#[test]
fn a_non_focusable_focus_target_is_rejected() {
    let json = json!({
        "focus": "title",
        "root": {
            "id": "title",
            "kind": "text",
            "view": {"content": "x", "style": {"foreground": null, "background": null,
                "bold": false, "italic": false, "underline": false}},
            "hidden": false,
        },
    })
    .to_string();

    let error = Tree::from_json(&json)
        .err()
        .expect("unfocusable focus must fail");
    assert!(matches!(error, TreeDecodeError::InvalidFocus(id) if id == "title"));
}

#[test]
fn a_ratio_constraint_with_a_zero_denominator_is_rejected() {
    let json = json!({
        "focus": null,
        "root": {
            "id": "root",
            "kind": "stack",
            "view": {"children": [], "direction": "vertical", "gap": 0,
                "constraints": [{"ratio": [1, 0]}]},
            "hidden": false,
        },
    })
    .to_string();

    let error = Tree::from_json(&json)
        .err()
        .expect("zero denominator must fail");
    assert!(error.to_string().contains("nonzero"), "{error}");
}

#[test]
fn core_kinds_are_registered_without_extra_setup() {
    let kinds = registered_kinds();
    for kind in ["pane", "spacer", "stack", "text"] {
        assert!(kinds.contains(&kind), "missing core kind `{kind}`");
    }
}

#[test]
fn a_node_round_trips_through_serde_directly() {
    let original = node("solo", Text::new("direct"));
    let json = serde_json::to_string(&original).expect("serialize node");
    let restored: Node = serde_json::from_str(&json).expect("decode node");
    assert_eq!(restored.id(), "solo");
    assert_eq!(
        serde_json::to_string(&restored).expect("re-serialize"),
        json
    );
}
