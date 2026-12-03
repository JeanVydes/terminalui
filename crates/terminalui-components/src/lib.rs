//! Ready-made components for terminalui.
//!
//! Every component is a self-contained view: it owns its geometry, its
//! hit-testing and its input mechanics and reports outcomes through typed
//! events. Nothing here makes decisions for you; the host wires component
//! state to meaning.
//!
//! # Example
//!
//! ```rust
//! use terminalui_core::{node, Stack, Text, Tree};
//! use terminalui_components::{button::{Button, ButtonVariant}, separator::Separator};
//!
//! let root = node("root", Stack::vertical().children(vec![
//!     node("title", Text::new("status")),
//!     node("sep", Separator::new()),
//!     node("ok", Button::new(ButtonVariant::Primary, "Save")),
//! ]));
//! let _tree = Tree::new(root);
//! ```
//!
//! # Customization
//!
//! Components share a typed style list and node-level interaction state.
//! Use `styled_node` with the capability traits from the prelude to configure a
//! view before it is erased into a tree node. Common styles remain on the node,
//! not in component-specific style fields. Components expose only the style
//! capabilities they consume.
//!
//! ```rust
//! use terminalui_components::{button::{Button, ButtonVariant}, prelude::*};
//! use terminalui_core::ThemeColor;
//!
//! let _save = styled_node("save", Button::new(ButtonVariant::Primary, "Save"))
//!     .background(ThemeColor::Primary)
//!     .border(BorderKind::Plain, ThemeColor::Border)
//!     .padding_x(1)
//!     .disabled()
//!     .build();
//! ```
//!
//! Components not yet migrated may still expose their legacy style builders.
//!
//! Every component serializes its full state to JSON through
//! [`Tree::to_json`](terminalui_core::Tree::to_json), including private
//! fields and composed children. [`Tree::inspect_outline`](terminalui_core::Tree::inspect_outline)
//! gives a compact one-line-per-node outline for agents and logs.

mod chart_empty;
pub mod chrome;
pub mod cursor;
mod layout;

pub mod autocomplete;
pub mod axis;
pub mod badge;
pub mod barchart;
pub mod boxplot;
pub mod breadcrumb;
pub mod button;
pub mod candlechart;
pub mod checkbox;
pub mod commandpalette;
pub mod console;
pub mod contextmenu;
pub mod dialog;
pub mod diff;
pub mod dropdown;
pub mod expandable;
pub mod floating;
pub mod form;
pub mod gauge;
pub mod grid;
pub mod icons;
pub mod input;
pub mod kbd;
pub mod linechart;
pub mod linefield;
pub mod list;
pub mod menu;
pub mod overlay;
pub mod pagination;
pub mod panel;
pub mod piechart;
pub mod popover;
pub mod presentation;
pub mod progress;
pub mod radio;
pub mod richtext;
pub mod scroll;
pub mod select;
pub mod separator;
pub mod slider;
pub mod sparkline;
pub mod spinner;
pub mod stat;
pub mod statusbar;
pub mod stepper;
pub mod switch;
pub mod table;
pub mod tabs;
pub mod toast;
pub mod tooltip;
pub mod treeview;

pub mod prelude {
    pub use terminalui_core::prelude::*;
}
