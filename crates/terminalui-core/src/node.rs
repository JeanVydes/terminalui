//! The one and only node in the tree: an id plus a view.

use serde::de::Error as _;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::styles::{InteractionState, Styles};
use crate::view_json::decode_view;

/// Common runtime state shared by all node kinds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeState {
    pub area: ratatui::layout::Rect,
    pub interaction: Vec<InteractionState>,
}

/// A node binds a view to a host-chosen id.
///
/// The id is used for programmatic queries (`Tree::focus`, `Tree::press`,
/// `Tree::find`), never by the views themselves. The id may be shared by
/// several nodes; queries filter by id and type.
///
/// The JSON form includes `id`, `kind`, `view`, and `hidden`; non-empty node
/// styles and interaction states are also serialized.
pub struct Node {
    /// Host-chosen id. It may be shared by several nodes; queries filter by id and type.
    pub id: String,
    /// The view itself.
    pub view: Box<dyn crate::view::View>,
    /// Hidden nodes keep their state and stay queryable, but they get no
    /// events, no focus slot and no ticks. Containers set this to model
    /// visibility without unmounting their children.
    pub(crate) hidden: bool,
    pub(crate) paint: Option<(usize, usize)>,
    paint_rank: usize,
    pub(crate) paint_clip: ratatui::layout::Rect,
    /// Shared style rules for this node.
    pub styles: Styles,
    /// Common runtime state shared by all nodes.
    pub state: NodeState,
}

impl Node {
    /// Whether common state currently blocks interaction.
    pub fn blocks_interaction(&self) -> bool {
        self.state.interaction.contains(&InteractionState::Disabled)
            || self.state.interaction.contains(&InteractionState::Loading)
    }

    /// Whether this node is disabled by the common interaction state.
    pub fn is_disabled(&self) -> bool {
        self.state.interaction.contains(&InteractionState::Disabled)
    }

    /// Whether this node was last laid out in a non-empty area.
    pub fn area(&self) -> ratatui::layout::Rect {
        self.state.area
    }

    /// The node's host-chosen id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether this node is excluded from rendering, focus and event walks.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Set visibility without unmounting the view or discarding its state.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// Set whether this node has a shared interaction state.
    pub fn set_interaction(&mut self, state: InteractionState, enabled: bool) {
        if enabled {
            if !self.state.interaction.contains(&state) {
                self.state.interaction.push(state);
            }
        } else {
            self.state.interaction.retain(|current| *current != state);
        }
    }

    /// Add a shared interaction state to this node.
    pub fn with_interaction(mut self, state: InteractionState) -> Self {
        self.set_interaction(state, true);
        self
    }

    /// Replace this node's style rules.
    pub fn with_styles(mut self, styles: Styles) -> Self {
        self.styles = styles;
        self
    }

    pub fn set_style(&mut self, style: crate::styles::Style) {
        self.styles.set(style);
    }

    pub fn push_style(&mut self, style: crate::styles::Style) {
        self.styles.push(style);
    }

    pub fn remove_style(&mut self, kind: crate::style_kind::StyleKind) -> usize {
        self.styles.remove(kind)
    }

    pub fn clear_style(&mut self, kind: crate::style_kind::StyleKind) -> usize {
        self.remove_style(kind)
    }

    pub fn clear_interaction(&mut self) {
        self.state.interaction.clear();
    }

    pub fn render(
        &mut self,
        area: ratatui::layout::Rect,
        buffer: &mut ratatui::buffer::Buffer,
        cx: &mut crate::Context,
        theme: &crate::Theme,
    ) {
        if self.hidden {
            return;
        }
        self.paint = Some(cx.paint_mark());
        self.paint_rank = cx.rank();
        let parent_clip = cx.paint_clip;
        self.paint_clip = parent_clip.unwrap_or(buffer.area).intersection(area);
        cx.paint_clip = Some(self.paint_clip);
        self.state.area = area;
        let previous = cx.enter_node(&self.styles, &self.state.interaction, area);
        self.view.render(area, buffer, cx, theme);
        cx.leave_node(previous);
        cx.paint_clip = parent_clip;
    }

    pub fn tick(&mut self, delta: std::time::Duration, cx: &mut crate::Context) {
        if self.hidden {
            return;
        }
        if let Some(frame) = cx.tick_frame {
            if self.paint_clip.is_empty() || self.paint.is_none_or(|mark| mark.0 != frame) {
                return;
            }
            cx.set_rank(self.paint_rank);
        }
        let previous = cx.enter_node(&self.styles, &self.state.interaction, self.state.area);
        self.view.tick(delta, cx);
        cx.leave_node(previous);
    }

    pub fn handle_event(
        &mut self,
        event: &crate::InputEvent,
        cx: &mut crate::Context,
    ) -> crate::Outcome {
        if self.hidden || self.blocks_interaction() {
            return crate::Outcome::Ignored;
        }
        let previous = cx.enter_node(&self.styles, &self.state.interaction, self.state.area);
        let result = self.view.handle_event(event, cx);
        cx.leave_node(previous);
        result
    }
}

impl Serialize for Node {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let field_count = 4
            + usize::from(!self.styles.is_empty())
            + usize::from(self.state != NodeState::default());
        let mut node = serializer.serialize_struct("Node", field_count)?;
        node.serialize_field("id", &self.id)?;
        node.serialize_field("kind", self.view.kind())?;
        node.serialize_field(
            "view",
            &self
                .view
                .to_json_value()
                .map_err(serde::ser::Error::custom)?,
        )?;
        node.serialize_field("hidden", &self.hidden)?;
        if !self.styles.is_empty() {
            node.serialize_field("styles", &self.styles)?;
        }
        if self.state != NodeState::default() {
            node.serialize_field("state", &self.state)?;
        }
        node.end()
    }
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SerializedNode {
            id: String,
            kind: String,
            view: serde_json::Value,
            #[serde(default)]
            hidden: bool,
            #[serde(default)]
            styles: Styles,
            #[serde(default)]
            state: NodeState,
        }

        let node = SerializedNode::deserialize(deserializer)?;
        let view = decode_view(&node.kind, node.view).map_err(D::Error::custom)?;
        Ok(Self {
            id: node.id,
            view,
            hidden: node.hidden,
            paint: None,
            paint_rank: 0,
            paint_clip: ratatui::layout::Rect::default(),
            styles: node.styles,
            state: node.state,
        })
    }
}

/// Constructs a [`Node`] from an id and a view value.
///
/// The view is boxed and registered under the id; the tree builder and leaf
/// renderers consume it.
pub fn node<V: crate::view::View + 'static>(id: impl Into<String>, view: V) -> Node {
    Node {
        id: id.into(),
        view: Box::new(view),
        hidden: false,
        paint: None,
        paint_rank: 0,
        paint_clip: ratatui::layout::Rect::default(),
        styles: Styles::default(),
        state: NodeState::default(),
    }
}
