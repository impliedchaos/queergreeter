//! The greeter: login state machine, input, and drawing.
//!
//! Threads: this (main) thread polls the keyboard and draws at the frame
//! rate; the greetd thread ([`crate::greetd`]) does all socket I/O. They talk
//! over channels only, so nothing is shared or locked.

use std::io;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use jgreet_anim::{Pane, Poke, Rng};
use jgreet_render::{GlyphSet, Renderer};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use zeroize::Zeroizing;

use crate::config::{Config, PaneConfig};
use crate::greetd::{FromGreetd, ToGreetd};
use crate::remember::Remember;
use crate::sessions::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Typing a username.
    User,
    /// Waiting for greetd.
    Waiting,
    /// Answering a prompt (usually the password).
    Answer,
    /// Session requested; exiting.
    Starting,
}

/// How the run ended.
pub enum Outcome {
    /// greetd will start this command once we exit.
    Started(Vec<String>),
    /// Quit without logging in (mock mode only).
    Quit,
}

const MAX_INPUT: usize = 256;
const MAX_MESSAGES: usize = 3;

pub struct App {
    cfg: Config,
    mock: bool,
    hostname: String,
    sessions: Vec<Session>,
    selected: usize,
    /// The user picked a session by hand, so don't swap in a remembered one.
    session_touched: bool,
    remember: Remember,
    user: String,
    answer: Zeroizing<String>,
    prompt: Option<(String, bool)>,
    messages: Vec<(String, Color)>,
    stage: Stage,
    panes: Vec<(PaneConfig, Pane)>,
    renderer: Renderer,
    to_greetd: Sender<ToGreetd>,
    from_greetd: Receiver<FromGreetd>,
}

impl App {
    pub fn new(
        cfg: Config,
        warnings: Vec<String>,
        sessions: Vec<Session>,
        channels: (Sender<ToGreetd>, Receiver<FromGreetd>),
        mock: bool,
    ) -> Self {
        let remember = Remember::new(&cfg.cache_dir);
        let mut rng = Rng::from_time();
        let mut warnings = warnings;
        let panes = if cfg.fps == 0 {
            vec![]
        } else {
            cfg.panes
                .iter()
                .filter(|p| !p.is_login())
                .filter_map(|p| {
                    let glyphs = p.glyphs.as_deref().and_then(GlyphSet::from_name);
                    let anim: Box<dyn jgreet_anim::Animation> = if p.anim == "gif" {
                        // The only file a pane reads; a bad clip just drops the pane.
                        let path = cfg.clip_path(p.file.as_deref()?);
                        match jgreet_anim::Clip::load(&path) {
                            Ok(clip) => Box::new(jgreet_anim::ClipPlayer::new(
                                clip,
                                glyphs.unwrap_or(GlyphSet::Blocks),
                            )),
                            Err(e) => {
                                warnings
                                    .push(format!("clip {}: {e}; pane skipped", path.display()));
                                return None;
                            }
                        }
                    } else {
                        jgreet_anim::by_name(&p.anim, &mut rng, glyphs)?
                    };
                    Some((p.clone(), Pane::new(anim)))
                })
                .collect()
        };
        let user = remember.last_user().unwrap_or_default();
        let remembered = (!user.is_empty())
            .then(|| remember.session_for(&user))
            .flatten();
        let selected =
            crate::sessions::pick(&sessions, remembered.as_deref(), &cfg.default_session);
        let mut app = App {
            renderer: Renderer::new(cfg.profile()),
            hostname: hostname(),
            mock,
            sessions,
            selected,
            session_touched: false,
            remember,
            user,
            answer: Zeroizing::new(String::new()),
            prompt: None,
            messages: Vec::new(),
            stage: Stage::User,
            panes,
            to_greetd: channels.0,
            from_greetd: channels.1,
            cfg,
        };
        for w in warnings {
            app.message(w, Color::Yellow);
        }
        if app.sessions.is_empty() {
            app.message("no sessions found".into(), Color::Red);
        }
        if mock {
            app.message("mock mode: password is 'mock'".into(), Color::Cyan);
        }
        // Remembered user: go straight to the password.
        if !app.user.is_empty() {
            app.login();
        }
        app
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<Outcome> {
        let frame = Duration::from_secs_f64(1.0 / self.cfg.fps.max(10) as f64);
        let mut last = Instant::now();
        loop {
            let now = Instant::now();
            let dt = (now - last).as_secs_f64();
            last = now;
            for (_, p) in &mut self.panes {
                p.step(dt);
            }

            loop {
                match self.from_greetd.try_recv() {
                    Ok(msg) => {
                        if let Some(outcome) = self.on_greetd(msg) {
                            return Ok(outcome);
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        return Err(io::Error::other("greetd thread stopped"));
                    }
                }
            }

            terminal.draw(|f| self.draw(f))?;

            let deadline = now + frame;
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                if !event::poll(left)? {
                    break;
                }
                if let Event::Key(k) = event::read()?
                    && k.kind != KeyEventKind::Release
                    && let Some(outcome) = self.on_key(k)
                {
                    return Ok(outcome);
                }
            }
        }
    }

    fn message(&mut self, text: String, color: Color) {
        self.messages.push((text, color));
        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
        }
    }

    fn poke(&mut self, poke: Poke) {
        for (_, p) in &mut self.panes {
            p.poke(poke);
        }
    }

    fn send(&mut self, msg: ToGreetd) {
        if self.to_greetd.send(msg).is_err() {
            self.message("lost the greetd thread".into(), Color::Red);
        }
    }

    fn login(&mut self) {
        if !self.session_touched
            && let Some(id) = self.remember.session_for(&self.user)
        {
            self.selected =
                crate::sessions::pick(&self.sessions, Some(&id), &self.cfg.default_session);
        }
        self.stage = Stage::Waiting;
        let user = self.user.clone();
        self.send(ToGreetd::Login(user));
    }

    fn cancel_to_user(&mut self) {
        if matches!(self.stage, Stage::Answer | Stage::Waiting) {
            self.send(ToGreetd::Cancel);
        }
        self.answer = Zeroizing::new(String::new());
        self.prompt = None;
        self.stage = Stage::User;
    }

    fn cycle_session(&mut self, step: isize) {
        let n = self.sessions.len() as isize;
        if n > 0 {
            self.selected = (self.selected as isize + step).rem_euclid(n) as usize;
            self.session_touched = true;
        }
    }

    fn on_key(&mut self, k: KeyEvent) -> Option<Outcome> {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if self.mock && ctrl && k.code == KeyCode::Char('c') {
            return Some(Outcome::Quit);
        }
        if self.stage == Stage::Starting {
            return None;
        }
        match k.code {
            KeyCode::Left | KeyCode::F(3) => {
                self.cycle_session(-1);
                return None;
            }
            KeyCode::Right | KeyCode::F(2) => {
                self.cycle_session(1);
                return None;
            }
            KeyCode::Esc => {
                self.cancel_to_user();
                return None;
            }
            _ => {}
        }
        match self.stage {
            Stage::User => match k.code {
                KeyCode::Enter if !self.user.trim().is_empty() => {
                    self.user = self.user.trim().to_string();
                    self.login();
                }
                KeyCode::Backspace => {
                    self.user.pop();
                }
                KeyCode::Char('u') if ctrl => self.user.clear(),
                KeyCode::Char(c) if !ctrl && self.user.len() < MAX_INPUT => {
                    self.user.push(c);
                    self.poke(Poke::Key);
                }
                _ => {}
            },
            Stage::Answer => match k.code {
                KeyCode::Enter => {
                    let answer = std::mem::replace(&mut self.answer, Zeroizing::new(String::new()));
                    self.stage = Stage::Waiting;
                    self.send(ToGreetd::Answer(answer));
                }
                KeyCode::Backspace => {
                    self.answer.pop();
                }
                KeyCode::Char('u') if ctrl => self.answer.clear(),
                KeyCode::Char(c) if !ctrl && self.answer.len() < MAX_INPUT => {
                    self.answer.push(c);
                    self.poke(Poke::Key);
                }
                _ => {}
            },
            Stage::Waiting | Stage::Starting => {}
        }
        None
    }

    fn on_greetd(&mut self, msg: FromGreetd) -> Option<Outcome> {
        match msg {
            FromGreetd::Prompt { text, secret } => {
                self.prompt = Some((text, secret));
                self.stage = Stage::Answer;
            }
            FromGreetd::Info(t) => self.message(t, Color::Cyan),
            FromGreetd::PamError(t) => self.message(t, Color::Red),
            FromGreetd::AuthFailed(t) => {
                self.message(format!("login failed: {t}"), Color::Red);
                self.poke(Poke::AuthFailed);
                self.prompt = None;
                // Ask again for the same user.
                self.login();
            }
            FromGreetd::LoggedIn => {
                let Some(session) = self.sessions.get(self.selected).cloned() else {
                    self.message("no session to start".into(), Color::Red);
                    self.cancel_to_user();
                    return None;
                };
                self.poke(Poke::AuthOk);
                self.remember.save(&self.user, &session.id);
                let wrapper = self.cfg.x_wrapper_args().unwrap_or_default();
                let cmd = session.command(&wrapper);
                let env = vec![
                    format!("XDG_SESSION_TYPE={}", session.kind.label()),
                    format!("XDG_SESSION_DESKTOP={}", session.id),
                ];
                self.stage = Stage::Starting;
                self.prompt = Some((format!("starting {}…", session.name), false));
                self.send(ToGreetd::Start { cmd, env });
            }
            FromGreetd::Started => {
                let session = &self.sessions[self.selected];
                let wrapper = self.cfg.x_wrapper_args().unwrap_or_default();
                return Some(Outcome::Started(session.command(&wrapper)));
            }
            FromGreetd::Failed(t) => {
                self.message(t, Color::Red);
                self.answer = Zeroizing::new(String::new());
                self.prompt = None;
                self.stage = Stage::User;
            }
        }
        None
    }

    fn draw(&mut self, f: &mut Frame) {
        let area = f.area();
        let border = Style::new().fg(Color::DarkGray);
        let gap = self.cfg.gap;
        for (cfg, pane) in &mut self.panes {
            let mut rect = pane_rect(cfg, area, gap);
            if cfg.border && rect.width > 2 && rect.height > 2 {
                let block = Block::bordered().border_style(border);
                let inner = block.inner(rect);
                f.render_widget(block, rect);
                rect = inner;
            }
            pane.render(rect, f.buffer_mut(), &self.renderer);
        }

        let login = self.cfg.panes.iter().find(|p| p.is_login()).cloned();
        let rect = login_rect(&login.unwrap_or_else(PaneConfig::login_default), area, gap);
        f.render_widget(Clear, rect);
        // Rows inside the border: drop the spacer lines first, then old
        // messages, when the box is short.
        let inner_h = rect.height.saturating_sub(2) as usize;
        let roomy = inner_h >= 5 + self.messages.len().max(1);

        let dim = Style::new().fg(Color::DarkGray);
        let bold = Style::new().add_modifier(Modifier::BOLD);
        let cursor = |on: bool| if on { "▏" } else { "" };
        let mut lines = vec![Line::from(vec![
            Span::styled("user     ", dim),
            Span::styled(self.user.clone(), bold),
            Span::raw(cursor(self.stage == Stage::User)),
        ])];
        match &self.prompt {
            Some((text, secret)) => {
                let shown = if *secret {
                    "•".repeat(self.answer.chars().count())
                } else {
                    self.answer.to_string()
                };
                lines.push(Line::from(vec![
                    Span::styled(format!("{} ", text.trim()), dim),
                    Span::raw(shown),
                    Span::raw(cursor(self.stage == Stage::Answer)),
                ]));
            }
            None if self.stage == Stage::Waiting => lines.push(Line::styled("…", dim)),
            None => lines.push(Line::raw("")),
        }
        let session = self
            .sessions
            .get(self.selected)
            .map_or("(none)".to_string(), |s| s.label());
        if roomy {
            lines.push(Line::raw(""));
        }
        lines.push(Line::from(vec![
            Span::styled("session  ", dim),
            Span::raw("◂ "),
            Span::styled(session, bold),
            Span::raw(" ▸"),
        ]));
        if roomy {
            lines.push(Line::raw(""));
        }
        let room = inner_h.saturating_sub(lines.len());
        let skip = self.messages.len().saturating_sub(room);
        for (text, color) in self.messages.iter().skip(skip) {
            lines.push(Line::styled(text.clone(), Style::new().fg(*color)));
        }
        let title = format!(" {} ", self.hostname);
        f.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(title)),
            rect,
        );
    }
}

/// A pane's rectangle: its percentages of the screen less `gap` cells all
/// round, then `gap` cells off its right and bottom unless it reaches the
/// screen's edge. Panes that meet edge to edge get exactly `gap` cells
/// between them, and `gap` from the screen's edges.
fn pane_rect(p: &PaneConfig, area: Rect, gap: u16) -> Rect {
    let inner = Rect::new(
        area.x + gap.min(area.width / 2),
        area.y + gap.min(area.height / 2),
        area.width.saturating_sub(2 * gap),
        area.height.saturating_sub(2 * gap),
    );
    let pct = |v: u16, of: u16| (v as u32 * of as u32 / 100) as u16;
    let x0 = pct(p.x, inner.width);
    let y0 = pct(p.y, inner.height);
    let mut x1 = pct(p.x + p.w, inner.width);
    let mut y1 = pct(p.y + p.h, inner.height);
    if p.x + p.w < 100 {
        x1 = x1.saturating_sub(gap).max(x0);
    }
    if p.y + p.h < 100 {
        y1 = y1.saturating_sub(gap).max(y0);
    }
    Rect::new(inner.x + x0, inner.y + y0, x1 - x0, y1 - y0)
}

/// The login box: its pane's rectangle, grown (around its centre, inside the
/// screen) to at least MIN_LOGIN_W x MIN_LOGIN_H so it stays usable.
fn login_rect(p: &PaneConfig, area: Rect, gap: u16) -> Rect {
    const MIN_LOGIN_W: u16 = 30;
    const MIN_LOGIN_H: u16 = 5;
    let r = pane_rect(p, area, gap);
    let (x, w) = grow(r.x, r.width, MIN_LOGIN_W, area.x, area.width);
    let (y, h) = grow(r.y, r.height, MIN_LOGIN_H, area.y, area.height);
    Rect::new(x, y, w, h)
}

/// Grows the span `pos..pos+len` to `min` (at most `size`) around its centre,
/// kept inside `start..start+size`.
fn grow(pos: u16, len: u16, min: u16, start: u16, size: u16) -> (u16, u16) {
    if len >= min || size == 0 {
        return (pos, len);
    }
    let new = min.min(size);
    let mid = pos as i32 + len as i32 / 2;
    let lo = (mid - new as i32 / 2).clamp(start as i32, (start + size - new) as i32);
    (lo as u16, new)
}

fn hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "jojessgreet".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_box_uses_its_pane_and_grows_when_tiny() {
        let area = Rect::new(0, 0, 174, 49);
        let p = PaneConfig::login_default();
        assert_eq!(login_rect(&p, area, 1), pane_rect(&p, area, 1));
        // 2% x 2% is far too small: grown around its centre, inside the screen.
        let tiny = PaneConfig::new("login", 98, 50, 2, 2);
        let r = login_rect(&tiny, area, 1);
        assert_eq!((r.width, r.height), (30, 5));
        assert!(r.right() <= area.right() && r.bottom() <= area.bottom());
        let r = login_rect(&tiny, Rect::new(0, 0, 10, 3), 1);
        assert_eq!((r.width, r.height), (10, 3));
    }

    #[test]
    fn pane_rects_tile_without_gaps() {
        let area = Rect::new(0, 0, 241, 67);
        let l = pane_rect(&PaneConfig::new("life", 0, 0, 25, 50), area, 0);
        let r = pane_rect(&PaneConfig::new("life", 25, 0, 75, 50), area, 0);
        assert_eq!(l.right(), r.x);
        assert_eq!(l.width + r.width, 241);
        let full = pane_rect(&PaneConfig::new("life", 0, 0, 100, 100), area, 0);
        assert_eq!(full, area);
    }

    #[test]
    fn gap_is_exact_between_tiles_and_at_edges() {
        for (w, h) in [(174, 49), (174, 54), (80, 24), (241, 67)] {
            let area = Rect::new(0, 0, w, h);
            for gap in [0, 1, 3] {
                let r: Vec<Rect> = [(0, 33), (33, 34), (67, 33)]
                    .iter()
                    .map(|&(at, len)| {
                        pane_rect(&PaneConfig::new("life", at, at, len, len), area, gap)
                    })
                    .collect();
                assert_eq!((r[0].x, r[0].y), (gap, gap), "{w}x{h} gap {gap}");
                assert_eq!(r[1].x - r[0].right(), gap, "{w}x{h} gap {gap}");
                assert_eq!(r[2].x - r[1].right(), gap, "{w}x{h} gap {gap}");
                assert_eq!(r[1].y - r[0].bottom(), gap, "{w}x{h} gap {gap}");
                assert_eq!(w - r[2].right(), gap, "{w}x{h} gap {gap}");
                assert_eq!(h - r[2].bottom(), gap, "{w}x{h} gap {gap}");
            }
        }
    }
}
