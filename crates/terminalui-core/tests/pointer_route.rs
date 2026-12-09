//! Recorded layouts include only painted targets, ordered by actual paint order.
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::{buffer::Buffer, layout::Rect};
use terminalui_core::{node, Context, InputEvent, Node, Outcome, Theme, Tree, View};
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Probe {
    children: Vec<Node>,
    rect: Option<Rect>,
    consume: bool,
    events: usize,
    focused: bool,
    skip: bool,
}
terminalui_core::view_kind!(Probe=>"pointer_fixture");
impl View for Probe {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn as_any_ref(&self) -> &dyn std::any::Any {
        self
    }
    fn children(&self) -> &[Node] {
        &self.children
    }
    fn children_mut(&mut self) -> &mut [Node] {
        &mut self.children
    }
    fn focusable(&self) -> bool {
        true
    }
    fn render(&mut self, area: Rect, buf: &mut Buffer, cx: &mut Context, t: &Theme) {
        cx.is_focused();
        if !self.skip {
            for child in &mut self.children {
                let r = child
                    .view
                    .as_any_ref()
                    .downcast_ref::<Self>()
                    .and_then(|p| p.rect)
                    .unwrap_or(area);
                child.render(r, buf, cx, t);
            }
        }
    }
    fn handle_event(&mut self, event: &InputEvent, cx: &mut Context) -> Outcome {
        self.focused = cx.is_focused();
        if matches!(event, InputEvent::Mouse(_)) {
            self.events += 1;
        }
        if self.consume {
            Outcome::Consumed
        } else {
            Outcome::Ignored
        }
    }
}
fn row(id: &str, rect: Option<Rect>, children: Vec<Node>, consume: bool) -> Node {
    node(
        id,
        Probe {
            rect,
            children,
            consume,
            ..Probe::default()
        },
    )
}
fn wheel(x: u16, y: u16) -> InputEvent {
    InputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    })
}
fn draw(t: &mut Tree) {
    let rect = Rect::new(0, 0, 12, 5);
    t.render(rect, &mut Buffer::empty(rect), &Theme::default());
}
fn count(t: &Tree, id: &str) -> usize {
    t.find::<Probe>(id).unwrap().events
}
#[test]
fn wheel_reaches_deepest_clipped_target_then_stops_at_consuming_ancestor() {
    let mut t = Tree::new(row(
        "root",
        None,
        vec![
            row("background", None, vec![], true),
            row(
                "outer",
                Some(Rect::new(2, 1, 4, 2)),
                vec![
                    row("leaf", Some(Rect::new(3, 0, 9, 5)), vec![], false),
                    row("zero", Some(Rect::new(3, 1, 0, 2)), vec![], true),
                ],
                true,
            ),
        ],
        false,
    ));
    assert!(t.hit_test(3, 1).is_none());
    assert!(t.focus("leaf"));
    draw(&mut t);
    let mut zero = None;
    t.visit_layout(|n| {
        if n.id == "zero" {
            zero = Some(n.presence)
        }
    });
    assert_eq!(zero, Some(terminalui_core::LayoutPresence::Clipped));
    let hit = t.hit_test(3, 1).unwrap();
    assert_eq!(
        (hit.id, hit.bounds, hit.path),
        ("leaf", Rect::new(3, 1, 3, 2), vec![1, 0])
    );
    assert_eq!(t.handle_event_at(&wheel(3, 1)), Outcome::Consumed);
    assert_eq!(
        (
            count(&t, "leaf"),
            count(&t, "outer"),
            count(&t, "root"),
            count(&t, "background")
        ),
        (1, 1, 0, 0)
    );
    assert!(t.find::<Probe>("leaf").unwrap().focused);
    assert_eq!(t.hit_test(7, 1).unwrap().id, "background");
    assert!(t.hit_test(12, 1).is_none());
    t.find_mut::<Probe>("outer").unwrap().skip = true;
    draw(&mut t);
    assert_eq!(t.hit_test(3, 1).unwrap().id, "outer");
    t.visit_mut(|n| {
        if n.id() == "outer" {
            n.set_hidden(true)
        }
    });
    assert_eq!(t.hit_test(3, 1).unwrap().id, "background");
}
#[test]
fn compatibility_dispatch_and_tab_navigation_remain_distinct() {
    let mut t = Tree::new(row(
        "parent",
        None,
        vec![
            row("first", None, vec![], true),
            row("last", None, vec![], true),
        ],
        false,
    ));
    draw(&mut t);
    t.handle_event_at(&InputEvent::Key(KeyEvent::new(
        KeyCode::Tab,
        KeyModifiers::NONE,
    )));
    assert_eq!(t.focused_id(), Some("parent"));
    t.handle_event_at(&wheel(1, 1));
    assert_eq!((count(&t, "first"), count(&t, "last")), (0, 1));
    t.handle_event(&wheel(1, 1));
    assert_eq!((count(&t, "first"), count(&t, "last")), (1, 2));
    let recovered = Tree::from_json(&t.to_json().unwrap()).unwrap();
    assert!(recovered.hit_test(1, 1).is_none());
}
