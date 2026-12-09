//! Geometry-only diagnostics avoid serializing text, input contents, or application state.
use super::Tree;
use crate::Node;
use ratatui::layout::Rect;

/// Why a retained node does or does not occupy an interactive layout region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPresence {
    /// Hidden by this node or one of its ancestors.
    Hidden,
    /// Present in the retained tree but not visited in the last render.
    NotPainted,
    /// Visited during rendering but clipped to zero visible cells.
    Clipped,
    /// Visible bounds after clipping through all ancestors.
    Visible(Rect),
}

/// Geometry metadata only. The host id and view kind are identifiers, not a state dump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutNode<'a> {
    /// Node id, which need not be unique within a tree.
    pub id: &'a str,
    /// Registered view kind.
    pub kind: &'static str,
    /// Distance from the root.
    pub depth: usize,
    /// Presence in the last layout.
    pub presence: LayoutPresence,
    /// Whether the visible node can be targeted, ignoring any overlap from a sibling.
    pub interactive: bool,
}

impl Tree {
    /// Visit retained geometry in preorder without allocating a snapshot or revealing view state.
    pub fn visit_layout(&self, mut visit: impl FnMut(LayoutNode<'_>)) {
        inspect(&self.root, self.frame, 0, false, false, &mut visit);
    }
}
fn inspect(
    node: &Node,
    frame: usize,
    depth: usize,
    hidden: bool,
    blocked: bool,
    visit: &mut impl FnMut(LayoutNode<'_>),
) {
    let hidden = hidden || node.is_hidden();
    let blocked = blocked || node.blocks_interaction();
    let presence = if hidden {
        LayoutPresence::Hidden
    } else if node.paint.is_none_or(|p| p.0 != frame) {
        LayoutPresence::NotPainted
    } else if node.paint_clip.is_empty() {
        LayoutPresence::Clipped
    } else {
        LayoutPresence::Visible(node.paint_clip)
    };
    visit(LayoutNode {
        id: node.id(),
        kind: node.view.kind(),
        depth,
        presence,
        interactive: !blocked && matches!(presence, LayoutPresence::Visible(_)),
    });
    for child in node.view.children() {
        inspect(
            child,
            frame,
            depth.saturating_add(1),
            hidden,
            blocked,
            visit,
        );
    }
}
