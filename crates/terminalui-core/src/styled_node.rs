use crate::node::{node, Node};
use crate::style_kind::StyleKind;
use crate::styles::{
    BorderKind, CornerRadius, InteractionState, Presentation, Style, StyleColor, StyleGlyph,
    Styles, Visibility,
};
use crate::view::View;

pub trait SupportsSurface {}
pub trait SupportsBorder {}
pub trait SupportsText {}
pub trait SupportsScroll {}
pub trait SupportsInteraction {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleCapability {
    Surface,
    Border,
    Text,
    Scroll,
    Interaction,
}

pub trait HasStyleCapabilities {
    fn style_capabilities() -> &'static [StyleCapability];
}

/// A typed node builder that keeps the view type available for capability checks.
pub struct StyledNode<V> {
    id: String,
    view: V,
    styles: Styles,
    interaction: Vec<InteractionState>,
}

impl<V: View + 'static> StyledNode<V> {
    pub fn new(id: impl Into<String>, view: V) -> Self {
        Self {
            id: id.into(),
            view,
            styles: Styles::default(),
            interaction: Vec::new(),
        }
    }

    pub fn style(mut self, style: Style) -> Self {
        self.styles.set(style);
        self
    }

    pub fn push_style(mut self, style: Style) -> Self {
        self.styles.push(style);
        self
    }

    pub fn remove_style(mut self, kind: StyleKind) -> Self {
        self.styles.remove(kind);
        self
    }

    pub fn build(self) -> Node {
        let mut node = node(self.id, self.view).with_styles(self.styles);
        for state in self.interaction {
            node.set_interaction(state, true);
        }
        node
    }

    fn set_interaction(&mut self, state: InteractionState, active: bool) {
        if active && !self.interaction.contains(&state) {
            self.interaction.push(state);
        } else if !active {
            self.interaction.retain(|current| *current != state);
        }
    }
}

pub fn styled_node<V: View + 'static>(id: impl Into<String>, view: V) -> StyledNode<V> {
    StyledNode::new(id, view)
}

pub trait SurfaceStylesExt: Sized {
    fn background(self, color: impl Into<StyleColor>) -> Self;
    fn foreground(self, color: impl Into<StyleColor>) -> Self;
    fn accent(self, color: impl Into<StyleColor>) -> Self;
}

impl<V: View + SupportsSurface + 'static> SurfaceStylesExt for StyledNode<V> {
    fn background(mut self, color: impl Into<StyleColor>) -> Self {
        self.styles.set(Style::Background(color.into()));
        self
    }

    fn foreground(mut self, color: impl Into<StyleColor>) -> Self {
        self.styles.set(Style::Foreground(color.into()));
        self
    }

    fn accent(mut self, color: impl Into<StyleColor>) -> Self {
        self.styles.set(Style::Accent(color.into()));
        self
    }
}

pub trait BorderStylesExt: Sized {
    fn border(self, kind: BorderKind, color: impl Into<StyleColor>) -> Self;
    fn radius(self, radius: CornerRadius) -> Self;
    fn padding_x(self, amount: i64) -> Self;
    fn padding(self, horizontal: i64, vertical: i64) -> Self;
}

impl<V: View + SupportsBorder + 'static> BorderStylesExt for StyledNode<V> {
    fn border(mut self, kind: BorderKind, color: impl Into<StyleColor>) -> Self {
        self.styles.set(Style::Border {
            kind,
            color: Some(color.into()),
            radius: CornerRadius::None,
        });
        self
    }

    fn radius(mut self, radius: CornerRadius) -> Self {
        self.styles.set(Style::Radius(radius));
        self
    }

    fn padding_x(mut self, amount: i64) -> Self {
        self.styles.set(Style::PaddingX(amount));
        self
    }

    fn padding(mut self, horizontal: i64, vertical: i64) -> Self {
        self.styles.set(Style::Padding {
            horizontal,
            vertical,
        });
        self
    }
}

pub trait TextStylesExt: Sized {
    fn bold(self, enabled: bool) -> Self;
    fn text_color(self, color: impl Into<StyleColor>) -> Self;
    fn glyph(self, glyph: StyleGlyph) -> Self;
    fn bold_current(self, enabled: bool) -> Self;
    fn separator(self, glyph: StyleGlyph) -> Self;
}

impl<V: View + SupportsText + 'static> TextStylesExt for StyledNode<V> {
    fn bold(mut self, enabled: bool) -> Self {
        self.styles.set(Style::Bold(enabled));
        self
    }

    fn text_color(mut self, color: impl Into<StyleColor>) -> Self {
        self.styles.set(Style::Color(color.into()));
        self
    }

    fn glyph(mut self, glyph: StyleGlyph) -> Self {
        self.styles.set(Style::Glyph(glyph));
        self
    }

    fn bold_current(mut self, enabled: bool) -> Self {
        self.styles.set(Style::BoldCurrent(enabled));
        self
    }

    fn separator(mut self, glyph: StyleGlyph) -> Self {
        self.styles.set(Style::Separator(glyph));
        self
    }
}

pub trait ScrollStylesExt: Sized {
    fn presentation(self, presentation: Presentation) -> Self;
    fn scrollbar_visibility(self, visibility: Visibility) -> Self;
    fn scrollbar_styles(self, styles: Styles) -> Self;
}

impl<V: View + SupportsScroll + 'static> ScrollStylesExt for StyledNode<V> {
    fn presentation(mut self, presentation: Presentation) -> Self {
        self.styles.set(Style::Presentation(presentation));
        self
    }

    fn scrollbar_visibility(mut self, visibility: Visibility) -> Self {
        self.styles.set(Style::ScrollbarVisibility(visibility));
        self
    }

    fn scrollbar_styles(mut self, styles: Styles) -> Self {
        self.styles.set(Style::Scrollbar(styles));
        self
    }
}

pub trait InteractionStylesExt: Sized {
    fn interaction(self, state: InteractionState, enabled: bool) -> Self;
    fn without_interaction(self, state: InteractionState) -> Self {
        self.interaction(state, false)
    }
    fn disabled(self) -> Self {
        self.interaction(InteractionState::Disabled, true)
    }
    fn loading(self) -> Self {
        self.interaction(InteractionState::Loading, true)
    }
    fn pressed(self) -> Self {
        self.interaction(InteractionState::Pressed, true)
    }
    fn active(self) -> Self {
        self.interaction(InteractionState::Active, true)
    }
    fn selected(self) -> Self {
        self.interaction(InteractionState::Selected, true)
    }
}

impl<V: View + 'static> InteractionStylesExt for StyledNode<V> {
    fn interaction(mut self, state: InteractionState, enabled: bool) -> Self {
        self.set_interaction(state, enabled);
        self
    }
}

#[macro_export]
macro_rules! impl_style_capabilities {
    ($view:ty: $($capability:ident),+ $(,)?) => {
        $( $crate::impl_style_capabilities!(@impl $view, $capability); )+
        impl $crate::styled_node::HasStyleCapabilities for $view {
            fn style_capabilities() -> &'static [$crate::styled_node::StyleCapability] {
                &[$($crate::styled_node::StyleCapability::$capability),+]
            }
        }
    };
    (@impl $view:ty, Surface) => { impl $crate::styled_node::SupportsSurface for $view {} };
    (@impl $view:ty, Border) => { impl $crate::styled_node::SupportsBorder for $view {} };
    (@impl $view:ty, Text) => { impl $crate::styled_node::SupportsText for $view {} };
    (@impl $view:ty, Scroll) => { impl $crate::styled_node::SupportsScroll for $view {} };
    (@impl $view:ty, Interaction) => { impl $crate::styled_node::SupportsInteraction for $view {} };
}
