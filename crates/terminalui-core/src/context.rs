//! Per-call context for render/event walks of the tree.
use ratatui::layout::Rect;

use crate::styles::{InteractionState, Styles};

/// Context passed to views during a tree walk.
#[derive(Debug, Clone)]
pub struct Context {
    focus_index: Option<usize>,
    counter: usize,
    frame: usize,
    pub(crate) paint_clip: Option<Rect>,
    order: usize,
    pub(crate) tick_frame: Option<usize>,
    pub(crate) report: crate::TickReport,
    current_focus: bool,
    area: Rect,
    styles: Styles,
    interaction: Vec<InteractionState>,
}

impl Context {
    pub(crate) fn new(focus_index: Option<usize>) -> Self {
        Self {
            focus_index,
            counter: 0,
            frame: 0,
            paint_clip: None,
            order: 0,
            tick_frame: None,
            report: crate::TickReport::default(),
            current_focus: false,
            area: Rect::default(),
            styles: Styles::default(),
            interaction: Vec::new(),
        }
    }

    pub(crate) fn start_layout(&mut self) -> usize {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        self.frame = NEXT.fetch_add(1, Ordering::Relaxed);
        self.frame
    }

    pub(crate) fn paint_mark(&mut self) -> (usize, usize) {
        self.order = self.order.saturating_add(1);
        (self.frame, self.order)
    }

    /// Mark visible time-driven state as changed. No drawing occurs inside the tick.
    pub fn request_redraw(&mut self) {
        self.report.redraw = true;
    }

    /// Ask the host to tick again no later than this delay. Earlier requests win.
    pub fn wake_after(&mut self, delay: std::time::Duration) {
        self.report.wake_after = Some(
            self.report
                .wake_after
                .map_or(delay, |prior| prior.min(delay)),
        );
    }

    pub(crate) fn rank(&self) -> usize {
        self.counter
    }

    pub(crate) fn set_rank(&mut self, rank: usize) {
        self.counter = rank;
    }

    /// Registers this view as the next focusable item and computes whether it owns focus.
    pub fn is_focused(&mut self) -> bool {
        if self.is_interaction_blocked() {
            self.current_focus = false;
            return false;
        }
        self.current_focus = self.focus_index == Some(self.counter);
        self.counter += 1;
        self.current_focus
    }

    /// Whether the current view holds tree-managed focus.
    pub fn focused(&self) -> bool {
        self.current_focus
    }

    /// Last layout area supplied by the tree for the current node.
    pub fn area(&self) -> Rect {
        self.area
    }

    /// Inherited style rules visible to the current node.
    pub fn styles(&self) -> &Styles {
        &self.styles
    }

    /// Common interaction states inherited by the current node.
    pub fn interaction(&self) -> &[InteractionState] {
        &self.interaction
    }

    /// Whether a common interaction state applies to this node.
    pub fn has_interaction(&self, state: InteractionState) -> bool {
        self.interaction.contains(&state)
    }

    /// Whether disabled or loading state blocks interaction.
    pub fn is_interaction_blocked(&self) -> bool {
        self.has_interaction(InteractionState::Disabled)
            || self.has_interaction(InteractionState::Loading)
    }

    /// Style rules applicable to the current interaction state.
    pub fn resolved_styles(&self) -> Vec<&crate::styles::Style> {
        self.styles.resolve(&self.interaction)
    }

    pub(crate) fn enter_node(
        &mut self,
        styles: &Styles,
        interaction: &[InteractionState],
        area: Rect,
    ) -> (Styles, Vec<InteractionState>, Rect, bool) {
        let previous = (
            self.styles.clone(),
            self.interaction.clone(),
            self.area,
            self.current_focus,
        );
        self.styles.extend(styles.0.iter().cloned());
        self.interaction.extend(interaction.iter().copied());
        self.area = area;
        self.current_focus = false;
        previous
    }

    pub(crate) fn leave_node(&mut self, previous: (Styles, Vec<InteractionState>, Rect, bool)) {
        (self.styles, self.interaction, self.area, self.current_focus) = previous;
    }
}
