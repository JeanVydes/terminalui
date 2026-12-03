use terminalui_components::button::{Button, ButtonVariant};
use terminalui_components::pagination::Pagination;
use terminalui_core::prelude::*;
use terminalui_core::{Style, Styles};

#[test]
fn styled_node_builds_typed_styles_and_common_interaction_state() {
    let node = styled_node("save", Button::new(ButtonVariant::Primary, "Save"))
        .background(ThemeColor::Primary)
        .border(BorderKind::Plain, ThemeColor::Border)
        .padding_x(1)
        .disabled()
        .build();

    assert_eq!(
        node.styles.0,
        vec![
            Style::Background(ThemeColor::Primary.into()),
            Style::Border {
                color: Some(ThemeColor::Border.into()),
                kind: BorderKind::Plain,
                radius: CornerRadius::None,
            },
            Style::PaddingX(1),
        ]
    );
    assert_eq!(node.state.interaction, vec![InteractionState::Disabled]);
}

#[test]
fn component_style_capabilities_are_discoverable() {
    let capabilities = Button::style_capabilities();
    assert!(capabilities.contains(&StyleCapability::Surface));
    assert!(capabilities.contains(&StyleCapability::Border));
    assert!(capabilities.contains(&StyleCapability::Text));

    assert!(Pagination::style_capabilities().contains(&StyleCapability::Text));
}

#[test]
fn common_interaction_states_are_independent_of_component_state() {
    let node = styled_node("save", Button::new(ButtonVariant::Primary, "Save"))
        .disabled()
        .without_interaction(InteractionState::Disabled)
        .loading()
        .build();

    assert_eq!(node.state.interaction, vec![InteractionState::Loading]);
}

#[test]
fn node_styles_can_be_replaced_appended_and_removed_by_kind() {
    let mut node = styled_node("save", Button::new(ButtonVariant::Primary, "Save"))
        .background(ThemeColor::Primary)
        .border(BorderKind::Plain, ThemeColor::Border)
        .build();

    node.set_style(Style::Background(ThemeColor::Accent.into()));
    node.push_style(Style::Bold(true));
    assert_eq!(node.styles.0.len(), 3);
    assert_eq!(
        node.styles.0[0],
        Style::Background(ThemeColor::Accent.into())
    );

    assert_eq!(node.remove_style(StyleKind::Border), 1);
    assert_eq!(node.styles.0.len(), 2);

    let mut styles = Styles::default();
    styles.set(Style::Bold(true));
    styles.set(Style::Bold(false));
    assert_eq!(styles.0, vec![Style::Bold(false)]);
}
