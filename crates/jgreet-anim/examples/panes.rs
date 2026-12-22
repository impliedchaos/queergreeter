//! Preview of the greeter's pane layout, with no greetd involved.
//!
//!     cargo run --release -p jgreet-anim --example panes [truecolor|256|console]
//!
//! Any key pokes the animations, `f` fakes a failed login, `q`/Esc quits.

use std::io;
use std::time::{Duration, Instant};

use jgreet_anim::{Pane, Poke, Rng, by_name};
use jgreet_render::{Profile, Renderer};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::widgets::{Block, Clear, Paragraph};
use ratatui::{DefaultTerminal, Frame};

const FRAME: Duration = Duration::from_millis(33);

fn main() -> io::Result<()> {
    let profile = std::env::args()
        .nth(1)
        .and_then(|a| Profile::from_name(&a))
        .unwrap_or_else(Profile::detect);
    let renderer = Renderer::new(profile);

    // Four corner panes plus one under the login box; animation names after
    // the profile replace the defaults (cycled to fill all five).
    let names: Vec<String> = std::env::args().skip(2).collect();
    let names = if names.is_empty() {
        ["life", "matrix", "plasma", "fire", "fire"]
            .map(String::from)
            .to_vec()
    } else {
        names
    };
    let mut rng = Rng::from_time();
    let mut panes: Vec<Pane> = names
        .iter()
        .cycle()
        .take(5)
        .map(|n| Pane::new(by_name(n, &mut rng, None).expect("known animation")))
        .collect();

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut panes, &renderer);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, panes: &mut [Pane], renderer: &Renderer) -> io::Result<()> {
    let mut last = Instant::now();
    loop {
        let now = Instant::now();
        let dt = (now - last).as_secs_f64();
        last = now;
        for p in panes.iter_mut() {
            p.step(dt);
        }
        terminal.draw(|f| draw(f, panes, renderer))?;

        // Wait out the rest of the frame, handling input as it arrives.
        let deadline = now + FRAME;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            if !event::poll(left)? {
                break;
            }
            if let Event::Key(k) = event::read()?
                && k.kind == KeyEventKind::Press
            {
                let poke = match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('f') => Poke::AuthFailed,
                    _ => Poke::Key,
                };
                panes.iter_mut().for_each(|p| p.poke(poke));
            }
        }
    }
}

fn draw(f: &mut Frame, panes: &mut [Pane], renderer: &Renderer) {
    let area = f.area();
    let [left, middle, right] = Layout::horizontal([
        Constraint::Percentage(25),
        Constraint::Percentage(50),
        Constraint::Percentage(25),
    ])
    .areas(area);
    let halves = |r: Rect| -> [Rect; 2] {
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(r)
    };
    let [tl, bl] = halves(left);
    let [tr, br] = halves(right);
    let [_, bm] =
        Layout::vertical([Constraint::Percentage(65), Constraint::Percentage(35)]).areas(middle);
    let bm = Layout::horizontal([
        Constraint::Percentage(20),
        Constraint::Percentage(60),
        Constraint::Percentage(20),
    ])
    .areas::<3>(bm)[1];

    let buf = f.buffer_mut();
    for (pane, rect) in panes.iter_mut().zip([tl, tr, bl, br, bm]) {
        pane.render(rect, buf, renderer);
    }

    // Placeholder login box: drawn over everything, blank background.
    let w = 40.min(middle.width);
    let h = 9.min(middle.height);
    let login = Rect::new(
        middle.x + (middle.width - w) / 2,
        middle.y + (middle.height - h) / 2,
        w,
        h,
    );
    f.render_widget(Clear, login);
    let text = format!(
        "user: ________\npass: ********\n\nprofile: {:?}\nkeys poke · f = fail · q quits",
        renderer.profile()
    );
    f.render_widget(
        Paragraph::new(text).block(Block::bordered().title(" jojessgreet preview ")),
        login,
    );
}
