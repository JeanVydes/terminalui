//! Offline CPU benchmark: retained views, ratatui frame diff, and in-memory terminal writes.
use ratatui::{backend::TestBackend, Terminal};
use std::{
    hint::black_box,
    io,
    time::{Duration, Instant},
};
use terminalui::components::{progress::Progress, spinner::Spinner};
use terminalui::{node, Stack, Text, Theme, Tree};

#[derive(Clone, Copy, Debug)]
enum Journey {
    AlwaysDraw,
    IdleDemand,
    TimedSpinner,
    EditRow,
}
impl Journey {
    fn name(self) -> &'static str {
        match self {
            Self::AlwaysDraw => "idle_forced",
            Self::IdleDemand => "idle_demand",
            Self::TimedSpinner => "timed_spinner",
            Self::EditRow => "edit_row",
        }
    }
}
struct Scene {
    tree: Tree,
    term: Terminal<TestBackend>,
    theme: Theme,
}
impl Scene {
    fn new(width: u16, height: u16, journey: Journey) -> io::Result<Self> {
        let mut rows = (0..height.saturating_sub(2))
            .map(|i| {
                node(
                    format!("row-{i}"),
                    Text::new(format!(
                        "Row {i}: selectable text in a retained terminal layout"
                    )),
                )
            })
            .collect::<Vec<_>>();
        rows.push(node("progress", Progress::new(0.75)));
        if matches!(journey, Journey::TimedSpinner) {
            rows.push(node("work", Spinner::new()));
        }
        let mut scene = Self {
            tree: Tree::new(node("screen", Stack::vertical().children(rows))),
            term: Terminal::new(TestBackend::new(width, height))?,
            theme: Theme::default(),
        };
        scene.draw()?;
        Ok(scene)
    }
    fn draw(&mut self) -> io::Result<()> {
        self.term.draw(|frame| {
            self.tree
                .render(frame.area(), frame.buffer_mut(), &self.theme)
        })?;
        Ok(())
    }
    fn update(&mut self, journey: Journey, step: usize) -> io::Result<bool> {
        if matches!(journey, Journey::EditRow) {
            if let Some(text) = self.tree.find_mut::<Text>("row-0") {
                text.set_text(format!("Revised row {step}: new content"));
            }
        }
        let demand = self.tree.tick_report(Duration::from_millis(16));
        let redraw = matches!(journey, Journey::AlwaysDraw | Journey::EditRow) || demand.redraw;
        if redraw {
            self.draw()?;
        }
        Ok(redraw)
    }
}
const STEPS: usize = 60;
const SAMPLES: usize = 15;
fn main() -> io::Result<()> {
    println!("journey,width,height,sample,updates,frames,total_ns");
    for (w, h) in [(80, 24), (160, 48)] {
        for journey in [
            Journey::AlwaysDraw,
            Journey::IdleDemand,
            Journey::TimedSpinner,
            Journey::EditRow,
        ] {
            let mut scene = Scene::new(w, h, journey)?;
            for i in 0..STEPS {
                black_box(scene.update(journey, i)?);
            }
            for sample in 1..=SAMPLES {
                let start = Instant::now();
                let mut drawn = 0usize;
                for i in 0..STEPS {
                    drawn += usize::from(scene.update(journey, black_box(i))?);
                }
                let nanos = start.elapsed().as_nanos();
                black_box(scene.term.backend().buffer());
                println!(
                    "{},{w},{h},{sample},{STEPS},{drawn},{nanos}",
                    journey.name()
                );
            }
        }
    }
    Ok(())
}
