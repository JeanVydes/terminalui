use std::any::Any;

use ratatui::{buffer::Buffer, layout::Rect};
use serde::{Deserialize, Serialize};
use terminalui_core::{
    node, Context, InputEvent, InteractionState, Outcome, Style, StyleColor, Styles, Text, Theme,
    ThemeColor, Tree, View,
};

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StyleProbe {
    seen: Vec<Style>,
    focused: bool,
}

terminalui_core::view_kind!(StyleProbe => "style_probe_test");

impl View for StyleProbe {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
    fn as_any_ref(&self) -> &dyn Any {
        self
    }
    fn render(&mut self, _area: Rect, _buffer: &mut Buffer, cx: &mut Context, _theme: &Theme) {
        self.seen = cx.resolved_styles().into_iter().cloned().collect();
        self.focused = cx.is_focused();
    }
    fn handle_event(&mut self, _event: &InputEvent, _cx: &mut Context) -> Outcome {
        Outcome::Ignored
    }
    fn focusable(&self) -> bool {
        true
    }
}

#[test]
fn node_style_and_interaction_round_trip() {
    let styles = Styles(vec![Style::Background(StyleColor::Theme(
        ThemeColor::Primary,
    ))]);
    let root = node("text", Text::new("hello"))
        .with_styles(styles.clone())
        .with_interaction(InteractionState::Disabled);
    let tree = Tree::new(root);
    let json = tree.to_json().unwrap();
    let decoded = Tree::from_json(&json).unwrap();
    let mut disabled = false;
    let mut decoded_styles = None;
    decoded.visit(|node| {
        disabled = node.is_disabled();
        decoded_styles = Some(node.styles.clone());
    });
    assert!(disabled);
    assert_eq!(decoded_styles, Some(styles));
}

#[test]
fn style_and_focus_are_supplied_by_the_tree_context() {
    let styles = Styles(vec![Style::Background(StyleColor::Theme(
        ThemeColor::Background,
    ))]);
    let mut tree = Tree::new(node("probe", StyleProbe::default()).with_styles(styles));
    assert!(tree.focus("probe"));
    let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 1));
    tree.render(Rect::new(0, 0, 2, 1), &mut buffer, &Theme::default());
    let probe = tree.find::<StyleProbe>("probe").unwrap();
    assert_eq!(probe.seen.len(), 1);
    assert!(probe.focused);
    let mut area = Rect::default();
    tree.visit(|node| area = node.state.area);
    assert_eq!(area, Rect::new(0, 0, 2, 1));
}

#[test]
fn state_styles_resolve_into_the_common_list() {
    let styles = Styles(vec![
        Style::Background(StyleColor::Theme(ThemeColor::Background)),
        Style::Disabled(Styles(vec![Style::Foreground(StyleColor::Theme(
            ThemeColor::Muted,
        ))])),
    ]);
    assert_eq!(styles.resolve(&[]).len(), 1);
    assert_eq!(styles.resolve(&[InteractionState::Disabled]).len(), 2);
}
