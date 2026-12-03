//! A hierarchical tree. Nodes are host-provided data with one label each;
//! the component owns expansion, cursor, scroll and hit-testing.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use serde::{Deserialize, Serialize};
use std::any::Any;

use terminalui_core::input::InputEvent;
use terminalui_core::theme::Theme;
use terminalui_core::{Context, Node, Outcome, Text, View};

use super::scroll::{clamp_view, render_scrollbar, Scroll, ScrollbarStyle};

/// One host-provided node of the tree.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreeNode {
    /// The label view, which may itself compose child views.
    pub label: Node,
    /// Whether the branch is expanded; ignored for leaves.
    pub expanded: bool,
    /// Child nodes, in order.
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    /// Creates a leaf with a plain text label.
    pub fn leaf(label: impl Into<String>) -> Self {
        Self::leaf_view(terminalui_core::node("label", Text::new(label)))
    }

    /// Creates a leaf with an arbitrary view label.
    pub fn leaf_view(label: Node) -> Self {
        Self {
            label,
            expanded: false,
            children: Vec::new(),
        }
    }

    /// Creates a collapsed branch with a plain text label.
    pub fn branch(label: impl Into<String>, children: Vec<TreeNode>) -> Self {
        Self::branch_view(terminalui_core::node("label", Text::new(label)), children)
    }

    /// Creates a collapsed branch with an arbitrary view label.
    pub fn branch_view(label: Node, children: Vec<TreeNode>) -> Self {
        Self {
            label,
            expanded: false,
            children,
        }
    }

    /// Set the expansion state.
    pub fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TreeItem {
    label_index: usize,
    expanded: bool,
    children: Vec<TreeItem>,
}

fn normalize_nodes(nodes: Vec<TreeNode>, labels: &mut Vec<Node>) -> Vec<TreeItem> {
    nodes
        .into_iter()
        .map(|item| {
            let label_index = labels.len();
            labels.push(item.label);
            TreeItem {
                label_index,
                expanded: item.expanded,
                children: normalize_nodes(item.children, labels),
            }
        })
        .collect()
}

/// Public state of the tree view: cursor and scroll offset.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreeViewState {
    /// Index into the visible (flattened) rows.
    pub cursor: usize,
    /// First visible row when the tree overflows.
    pub offset: usize,
}

struct FlatRow<'a> {
    path: Vec<usize>,
    depth: usize,
    node: &'a TreeItem,
}

impl TreeItem {
    fn is_branch(&self) -> bool {
        !self.children.is_empty()
    }
}

/// One visible row of a tree, as reported to the host.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreeRow {
    /// The label of the node.
    pub label: String,
    /// Depth from the root, starting at zero.
    pub depth: usize,
    /// Indices from the root to this node.
    pub path: Vec<usize>,
    /// Whether the node has children.
    pub is_branch: bool,
    /// Whether the branch is expanded.
    pub expanded: bool,
}

/// A keyboard-navigable tree. Left/Right collapse/expand branches,
/// Enter/Space toggle them, arrows move the cursor, and clicking a
/// branch disclosure toggles it.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TreeView {
    /// Public state: cursor and scroll offset.
    pub state: TreeViewState,
    nodes: Vec<TreeItem>,
    labels: Vec<Node>,
}

impl TreeView {
    /// Creates a tree view with the given root nodes.
    pub fn new(nodes: Vec<TreeNode>) -> Self {
        let mut labels = Vec::new();
        let nodes = normalize_nodes(nodes, &mut labels);
        let mut tree = Self {
            state: TreeViewState {
                cursor: 0,
                offset: 0,
            },
            nodes,
            labels,
        };
        tree.sync_label_visibility();
        tree
    }

    /// Replace the whole data set. Expansion flags come with the data.
    pub fn set_nodes(&mut self, nodes: Vec<TreeNode>) {
        let mut labels = Vec::new();
        self.nodes = normalize_nodes(nodes, &mut labels);
        self.labels = labels;
        self.state.cursor = 0;
        self.state.offset = 0;
        self.sync_label_visibility();
    }

    /// Path of labels from the root to the cursored node, if any.
    pub fn selected_path(&self) -> Option<Vec<String>> {
        let flat = self.flatten();
        let row = flat.get(self.state.cursor)?;
        let mut labels = Vec::with_capacity(row.path.len());
        let mut current = self.nodes.as_slice();
        for &index in &row.path {
            let node = current.get(index)?;
            labels.push(self.label_text(node.label_index));
            current = &node.children;
        }
        Some(labels)
    }

    /// Label of the cursored node, if the tree is not empty.
    pub fn selected_label(&self) -> Option<String> {
        let row = self.flatten().into_iter().nth(self.state.cursor)?;
        Some(self.label_text(row.node.label_index))
    }

    /// Visible rows after expansion, in draw order.
    pub fn rows(&self) -> Vec<TreeRow> {
        self.flatten()
            .into_iter()
            .map(|row| TreeRow {
                label: self.label_text(row.node.label_index),
                depth: row.depth,
                path: row.path,
                is_branch: row.node.is_branch(),
                expanded: row.node.expanded,
            })
            .collect()
    }

    /// The cursored row, when the tree is not empty.
    pub fn selected_row(&self) -> Option<TreeRow> {
        self.rows().into_iter().nth(self.state.cursor)
    }

    /// Move the cursor to a visible row.
    pub fn set_cursor(&mut self, index: usize, area: Rect) -> Outcome {
        self.move_cursor(index, area)
    }

    /// Toggle expansion of the cursored branch. Leaves consume the key
    /// without changing anything, so hosts can act on the selection.
    pub fn toggle_selected(&mut self, area: Rect) -> Outcome {
        let Some(row) = self.selected_row() else {
            return Outcome::Ignored;
        };
        if row.is_branch {
            self.toggle_at(&row.path, area)
        } else {
            Outcome::Consumed
        }
    }

    /// Handle a key press without requiring tree focus. Hosts that own key
    /// dispatch can drive the tree directly.
    pub fn handle_key(&mut self, key: &KeyEvent, area: Rect) -> Outcome {
        if key.kind != KeyEventKind::Press {
            return Outcome::Ignored;
        }
        let page = self.body_height(area).max(1);
        match key.code {
            KeyCode::Up => self.move_cursor(self.state.cursor.saturating_sub(1), area),
            KeyCode::Down => self.move_cursor(self.state.cursor + 1, area),
            KeyCode::PageUp => self.move_cursor(self.state.cursor.saturating_sub(page), area),
            KeyCode::PageDown => self.move_cursor(self.state.cursor + page, area),
            KeyCode::Home => self.move_cursor(0, area),
            KeyCode::End => self.move_cursor(usize::MAX, area),
            KeyCode::Right => self.collapse_expand(true, area),
            KeyCode::Left => self.collapse_expand(false, area),
            KeyCode::Enter | KeyCode::Char(' ') => self.toggle_selected(area),
            _ => Outcome::Ignored,
        }
    }

    fn flatten(&self) -> Vec<FlatRow<'_>> {
        let mut out = Vec::new();
        flatten_into(&self.nodes, Vec::new(), 0, &mut out);
        out
    }

    fn label_text(&self, index: usize) -> String {
        let label = &self.labels[index];
        label
            .view
            .as_any_ref()
            .downcast_ref::<Text>()
            .map(|text| text.text().to_owned())
            .or_else(|| label.view.outline())
            .unwrap_or_else(|| label.id().to_owned())
    }

    fn sync_label_visibility(&mut self) {
        let visible: std::collections::HashSet<usize> = self
            .flatten()
            .into_iter()
            .map(|row| row.node.label_index)
            .collect();
        for (index, label) in self.labels.iter_mut().enumerate() {
            label.set_hidden(!visible.contains(&index));
        }
    }

    fn visible_len(&self) -> usize {
        self.flatten().len()
    }

    fn body_height(&self, area: Rect) -> usize {
        area.height as usize
    }

    fn clamp_view(&mut self, area: Rect) {
        let total = self.visible_len();
        let (cursor, offset) = clamp_view(
            self.state.cursor,
            self.state.offset,
            self.body_height(area),
            total,
        );
        self.state.cursor = cursor;
        self.state.offset = offset;
    }

    fn move_cursor(&mut self, index: usize, area: Rect) -> Outcome {
        let total = self.visible_len();
        if total == 0 {
            return Outcome::Ignored;
        }
        self.state.cursor = index.min(total - 1);
        self.clamp_view(area);
        Outcome::Consumed
    }

    fn node_at_mut(&mut self, path: &[usize]) -> Option<&mut TreeItem> {
        let mut current = &mut self.nodes;
        for (depth, &index) in path.iter().enumerate() {
            let node = current.get_mut(index)?;
            if depth + 1 == path.len() {
                return Some(node);
            }
            current = &mut node.children;
        }
        None
    }

    fn toggle_at(&mut self, path: &[usize], area: Rect) -> Outcome {
        match self.node_at_mut(path) {
            Some(node) if node.is_branch() => {
                node.expanded = !node.expanded;
                self.sync_label_visibility();
                self.clamp_view(area);
                Outcome::Consumed
            }
            _ => Outcome::Ignored,
        }
    }

    /// Right expands a collapsed branch; Left collapses it or jumps to the
    /// parent row. Anything else is ignored.
    fn collapse_expand(&mut self, expand: bool, area: Rect) -> Outcome {
        let flat = self.flatten();
        let Some(row) = flat.get(self.state.cursor) else {
            return Outcome::Ignored;
        };
        let path = row.path.clone();
        let is_branch = row.node.is_branch();
        let expanded = row.node.expanded;
        if expand && is_branch && !expanded {
            return self.toggle_at(&path, area);
        }
        if !expand && is_branch && expanded {
            return self.toggle_at(&path, area);
        }
        if !expand && path.len() > 1 {
            let parent = &path[..path.len() - 1];
            let flat = self.flatten();
            if let Some(index) = flat.iter().position(|row| row.path == parent) {
                return self.move_cursor(index, area);
            }
        }
        Outcome::Ignored
    }
}

fn flatten_into<'a>(
    nodes: &'a [TreeItem],
    path: Vec<usize>,
    depth: usize,
    out: &mut Vec<FlatRow<'a>>,
) {
    for (index, node) in nodes.iter().enumerate() {
        let mut row_path = path.clone();
        row_path.push(index);
        out.push(FlatRow {
            path: row_path.clone(),
            depth,
            node,
        });
        if node.expanded {
            flatten_into(&node.children, row_path, depth + 1, out);
        }
    }
}

impl Default for TreeView {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

terminalui_core::view_kind!(TreeView => "tree_view");
terminalui_core::impl_style_capabilities!(TreeView: Text, Scroll, Interaction);

impl View for TreeView {
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any_ref(&self) -> &dyn Any {
        self
    }

    fn children(&self) -> &[Node] {
        &self.labels
    }

    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.labels
    }

    fn outline(&self) -> Option<String> {
        Some(format!(
            "cursor={}, offset={}",
            self.state.cursor, self.state.offset
        ))
    }

    fn focusable(&self) -> bool {
        true
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, theme: &Theme) {
        let _focused = cx.is_focused();
        if area.width == 0 || area.height == 0 {
            return;
        }
        self.clamp_view(area);
        for label in &mut self.labels {
            label.set_interaction(terminalui_core::InteractionState::Selected, false);
        }
        let rules = cx.resolved_styles();
        let color = |kind: fn(&terminalui_core::Style) -> Option<&terminalui_core::StyleColor>,
                     fallback| {
            rules
                .iter()
                .rev()
                .find_map(|rule| kind(rule))
                .map(|color| color.resolve(theme))
                .unwrap_or(fallback)
        };
        let label_color = color(
            |rule| {
                if let terminalui_core::Style::Label(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.foreground,
        );
        let selected_fg = color(
            |rule| {
                if let terminalui_core::Style::SelectedForeground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.background,
        );
        let selected_bg = color(
            |rule| {
                if let terminalui_core::Style::SelectedBackground(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.primary,
        );
        let disclosure_color = color(
            |rule| {
                if let terminalui_core::Style::Chevron(color) = rule {
                    Some(color)
                } else {
                    None
                }
            },
            theme.muted,
        );
        let bold = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::BoldSelected(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(true);
        let scrollbar_style = rules
            .iter()
            .rev()
            .find_map(|rule| match rule {
                terminalui_core::Style::Scrollbar(styles) => {
                    Some(ScrollbarStyle::from_styles(styles, theme))
                }
                _ => None,
            })
            .unwrap_or_default();
        let rows: Vec<_> = self
            .flatten()
            .into_iter()
            .map(|row| {
                (
                    row.depth,
                    row.node.label_index,
                    row.node.is_branch(),
                    row.node.expanded,
                )
            })
            .collect();
        let visible = self.body_height(area);
        let overflow = rows.len() > visible;
        let row_width = if overflow {
            area.width.saturating_sub(1)
        } else {
            area.width
        };

        for visible_index in 0..visible {
            let index = self.state.offset + visible_index;
            let Some((depth, label_index, is_branch, expanded)) = rows.get(index).copied() else {
                break;
            };
            let y = area.y + visible_index as u16;
            let indent = area.x + (depth as u16) * 2;
            let selected = index == self.state.cursor;
            let row_rect = Rect::new(area.x, y, row_width, 1);
            let mut row_style =
                Style::default().fg(if selected { selected_fg } else { label_color });
            if selected {
                row_style = row_style.bg(selected_bg);
                if bold {
                    row_style = row_style.add_modifier(Modifier::BOLD);
                }
            }
            if selected {
                buf.set_style(row_rect, row_style);
            }
            let disclosure = if is_branch {
                if expanded {
                    "▾"
                } else {
                    "▸"
                }
            } else {
                " "
            };
            let disclosure_style = if selected {
                row_style
            } else {
                Style::default().fg(disclosure_color)
            };
            buf.set_string(indent, y, disclosure, disclosure_style);
            let label_x = indent + 2;
            let label_width = row_width.saturating_sub((depth as u16) * 2 + 2);
            let label_area = Rect::new(label_x, y, label_width, 1);
            if let Some(label) = self.labels.get_mut(label_index) {
                label.set_interaction(terminalui_core::InteractionState::Selected, selected);
                label.render(label_area, buf, cx, theme);
            }
        }
        if overflow {
            let mut scroll = Scroll::new(visible, rows.len());
            scroll.offset = self.state.offset;
            render_scrollbar(
                buf,
                Rect::new(
                    area.x + area.width.saturating_sub(1),
                    area.y,
                    1,
                    area.height,
                ),
                &scrollbar_style,
                theme,
                &scroll,
            );
        }
    }

    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        let _focused = cx.is_focused();
        let area = cx.area();
        match event {
            InputEvent::Key(key) => self.handle_key(key, area),
            InputEvent::Mouse(mouse) => {
                if !matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    return Outcome::Ignored;
                }
                if mouse.row < cx.area().y
                    || mouse.row >= cx.area().y.saturating_add(cx.area().height)
                    || mouse.column < cx.area().x
                    || mouse.column >= cx.area().x.saturating_add(cx.area().width)
                {
                    return Outcome::Ignored;
                }
                let visible_index = (mouse.row - cx.area().y) as usize;
                let index = self.state.offset + visible_index;
                let flat = self.flatten();
                let Some(row) = flat.get(index) else {
                    return Outcome::Ignored;
                };
                let indent = cx.area().x + (row.depth as u16) * 2;
                let path = row.path.clone();
                let is_branch = row.node.is_branch();
                if is_branch && mouse.column >= indent && mouse.column < indent + 2 {
                    return self.toggle_at(&path, area);
                }
                self.move_cursor(index, area)
            }
            _ => Outcome::Ignored,
        }
    }

    fn activate(&mut self, _cx: &Context) -> bool {
        let flat = self.flatten();
        let Some(row) = flat.get(self.state.cursor) else {
            return false;
        };
        let path = row.path.clone();
        if row.node.is_branch() {
            self.toggle_at(&path, _cx.area());
        }
        true
    }
}
