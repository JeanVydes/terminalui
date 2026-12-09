//! Pointer routing follows the topmost visible branch of the last actual layout.
use super::{focus::count_focusable, Tree};
use crate::{Context, InputEvent, Node, Outcome};
use ratatui::layout::{Position, Rect};

/// A current hit with its clipped bounds and child indices; duplicate ids remain distinguishable.
#[derive(Debug, PartialEq, Eq)]
pub struct PointerHit<'a> {
    /// Host id of the deepest visible target.
    pub id: &'a str,
    /// Visible part of the node after clipping through its ancestors and the buffer.
    pub bounds: Rect,
    /// Child indices from the root to the target. Valid only for this layout.
    pub path: Vec<usize>,
}

impl Tree {
    /// Inspect the topmost target from the last render without changing focus.
    #[must_use]
    pub fn hit_test(&self, column: u16, row: u16) -> Option<PointerHit<'_>> {
        let p = Position::new(column, row);
        let mut node = &self.root;
        let mut bounds = clipped(node, self.frame, self.surface, p)?;
        let mut path = Vec::new();
        while let Some((index, child, area)) = node
            .view
            .children()
            .iter()
            .enumerate()
            .filter_map(|(index, child)| {
                Some((index, child, clipped(child, self.frame, bounds, p)?))
            })
            .max_by_key(|(_, child, _)| child.paint)
        {
            path.push(index);
            node = child;
            bounds = area;
        }
        Some(PointerHit {
            id: node.id(),
            bounds,
            path,
        })
    }

    /// Send a pointer event to the hit view, then its ancestors until consumed.
    /// Non-pointer events retain normal keyboard and tab behavior. There is no
    /// implicit focus transfer or pointer capture.
    pub fn handle_event_at(&mut self, event: &InputEvent) -> Outcome {
        let InputEvent::Mouse(m) = event else {
            return self.handle_event(event);
        };
        let Some(hit) = self.hit_test(m.column, m.row) else {
            return Outcome::Ignored;
        };
        let path = hit.path;
        let mut cx = Context::new(self.focus_index());
        bubble(&mut self.root, &path, 0, event, &mut cx)
    }
}

fn clipped(node: &Node, frame: usize, parent: Rect, p: Position) -> Option<Rect> {
    if node.is_hidden()
        || node.blocks_interaction()
        || node.paint.is_none_or(|(seen, _)| seen != frame)
    {
        return None;
    }
    let bounds = parent.intersection(node.area());
    bounds.contains(p).then_some(bounds)
}
fn bubble(
    node: &mut Node,
    path: &[usize],
    rank: usize,
    event: &InputEvent,
    cx: &mut Context,
) -> Outcome {
    let prev = cx.enter_node(&node.styles, &node.state.interaction, node.area());
    let child = if let Some((&index, rest)) = path.split_first() {
        let rank = node.view.children().iter().take(index).fold(
            rank.saturating_add(usize::from(node.view.focusable())),
            |sum, c| sum.saturating_add(count_focusable(c)),
        );
        node.view
            .children_mut()
            .get_mut(index)
            .map_or(Outcome::Ignored, |c| bubble(c, rest, rank, event, cx))
    } else {
        Outcome::Ignored
    };
    let result = if child == Outcome::Consumed {
        child
    } else {
        cx.set_rank(rank);
        node.view.handle_event(event, cx)
    };
    cx.leave_node(prev);
    result
}
