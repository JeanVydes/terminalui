# Input routing and idle rendering

The tree is presentation. The host still owns the terminal, input wait, external
data, cursor capture and when to draw.

Use `Tree::handle_event` for the original broadcast semantics. To route a
wheel or click to the visible view under the pointer, render once and call
`Tree::handle_event_at`. It picks the last painted overlapping child, clips
through ancestors and stops when a handler consumes the event. An ignored event
bubbles upward, never sideways to an unrelated view. Keyboard handling and tab
order are unchanged. If a drag must continue outside its original target, the
host captures the drag explicitly.

`Tree::hit_test` exposes the winning id, clipped bounds and child-index path.
Use `Tree::visit_layout` to diagnose hidden, unpainted and clipped nodes without
dumping text or editable input contents into logs. Layout diagnostics describe
the last completed render, not a layout prediction.

`Scroll::new(window, total).with_offset(first).rail(height)` maps logical
`usize` rows to terminal cells. Save the pointer's offset within the thumb at
mouse-down, then pass that grab offset to `rail.offset_for_drag` during motion.
Use `offset_for_top` when a track position is already a requested thumb top.
Track coordinates are local. A one-cell or empty rail cannot express movement.

## Event-loop contract

1. Render the initial frame. Ask `tree.tick_report(Duration::ZERO)` for the
   next deadline.
2. If there is no deadline, block on input or a host data notification. Do not
   start a periodic timer just to repaint a static screen.
3. On a deadline, pass measured elapsed time to `tick_report`. Draw only if
   its `redraw` flag is set. On input, a resize, focus change or host model
   change, independently decide whether to redraw.
4. After changing layout or starting/stopping an animation, recompute the
   deadline from the resulting rendered tree. Custom time-based views call
   `Context::request_redraw` for presentation changes and `Context::wake_after`
   for future work. Legacy hosts can continue to call `Tree::tick`.

Spinner frames, running consoles, active carets, changing progress and toast
expiry provide timing feedback. A toast expiry is an observable transition so
the host can remove the notification. The toolkit does not remove the host's
node. No background thread, async runtime or global animation clock is started.
See [the offline rendering benchmark](benchmarks/README.md) for the measurement
boundary and reproducible comparisons.
