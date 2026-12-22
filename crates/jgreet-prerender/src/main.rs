//! jgreet-prerender: GIF -> .jgclip for jojessgreet's `anim = "gif"` panes,
//! and a terminal preview that draws exactly like the greeter does.
//!
//! It writes only where `-o` says; install.sh is what points it at
//! /var/cache/jojessgreet/clips.

mod decode;

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use jgreet_anim::{Clip, ClipPlayer, Fit, Pane, Poke};
use jgreet_render::{GlyphSet, Profile, Renderer};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Paragraph};

const USAGE: &str = "\
usage: jgreet-prerender IN.gif -o OUT.jgclip [--max N]     (IN.gif may be - for stdin)
       jgreet-prerender --preview FILE [--profile P] [--glyphs G] [--fit F] [--size COLSxROWS] [--pulse]
       jgreet-prerender IN.gif -o OUT.jgclip --preview ...   (render, then preview)

  -o PATH          write the clip here (nothing is written without -o)
  --max N          longest side in pixels (default 240; a full-screen pane on
                   the console is 480x268 sub-pixels)
  --preview FILE   play a .gif or .jgclip in this terminal, as the greeter would
  --profile P      truecolor | 256 | console (default: detect from TERM)
  --glyphs G       console | blocks | braille | all (default blocks)
  --fit F          contain | cover | stretch (default contain), as a pane's fit
  --size CxR       preview pane size in cells (default: most of the terminal)
  --pulse          preview with the keypress pulse on, as a pane's pulse = true
  keys in preview: q / Esc quit, space pause, any other key pokes (pulses)";

struct Args {
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    max: usize,
    preview: Option<Option<PathBuf>>,
    profile: Option<Profile>,
    glyphs: GlyphSet,
    fit: Fit,
    size: Option<(u16, u16)>,
    pulse: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        input: None,
        output: None,
        max: 240,
        preview: None,
        profile: None,
        glyphs: GlyphSet::Blocks,
        fit: Fit::Contain,
        size: None,
        pulse: false,
    };
    let mut it = std::env::args().skip(1).peekable();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "-o" => a.output = Some(value("-o")?.into()),
            "--max" => {
                a.max = value("--max")?
                    .parse()
                    .map_err(|_| "--max wants a number")?;
                if !(1..=jgreet_anim::clip::MAX_SIDE as usize).contains(&a.max) {
                    return Err(format!("--max must be 1..={}", jgreet_anim::clip::MAX_SIDE));
                }
            }
            "--preview" => {
                // Optional FILE: absent (or another flag next) = preview the output.
                let file = match it.peek() {
                    Some(n) if !n.starts_with('-') => it.next().map(PathBuf::from),
                    _ => None,
                };
                a.preview = Some(file);
            }
            "--profile" => {
                let v = value("--profile")?;
                a.profile = Some(Profile::from_name(&v).ok_or(format!("unknown profile {v}"))?);
            }
            "--glyphs" => {
                let v = value("--glyphs")?;
                a.glyphs = GlyphSet::from_name(&v).ok_or(format!("unknown glyphs {v}"))?;
            }
            "--pulse" => a.pulse = true,
            "--fit" => {
                let v = value("--fit")?;
                a.fit = Fit::from_name(&v).ok_or(format!("unknown fit {v}"))?;
            }
            "--size" => {
                let v = value("--size")?;
                let (c, r) = v.split_once('x').ok_or("--size wants COLSxROWS")?;
                let c: u16 = c.parse().map_err(|_| "bad --size")?;
                let r: u16 = r.parse().map_err(|_| "bad --size")?;
                if c == 0 || r == 0 {
                    return Err("--size must be at least 1x1".into());
                }
                a.size = Some((c, r));
            }
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown option {s}")),
            _ if a.input.is_none() => a.input = Some(arg.into()),
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    Ok(a)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("jgreet-prerender: {e}");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("jgreet-prerender: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<(), String> {
    let mut rendered = None;
    if let Some(input) = &args.input {
        let Some(output) = &args.output else {
            if args.preview.is_none() {
                return Err("nothing to do: give -o OUT.jgclip and/or --preview".into());
            }
            return Err("an input file without -o: use --preview FILE to just look at it".into());
        };
        let (clip, warnings) = decode::gif_to_clip(input, args.max)?;
        for w in &warnings {
            eprintln!("jgreet-prerender: warning: {w}");
        }
        clip.save(output)
            .map_err(|e| format!("{}: {e}", output.display()))?;
        let ms: u32 = clip.frames.iter().map(|f| f.delay_ms).sum();
        eprintln!(
            "jgreet-prerender: {} -> {} ({}x{}, {} frames, {:.1}s loop)",
            input.display(),
            output.display(),
            clip.width,
            clip.height,
            clip.frames.len(),
            ms as f64 / 1000.0
        );
        rendered = Some(clip);
    } else if args.output.is_some() {
        return Err("-o needs an input GIF".into());
    }

    if let Some(file) = &args.preview {
        let clip = match (file, rendered) {
            (Some(f), _) => load_any(f, args.max)?,
            (None, Some(c)) => c,
            (None, None) => return Err("--preview needs a FILE".into()),
        };
        preview(clip, &args).map_err(|e| format!("preview: {e}"))?;
    } else if args.input.is_none() {
        return Err("nothing to do (try --help)".into());
    }
    Ok(())
}

/// A .jgclip as is, or anything else decoded as a GIF in memory.
fn load_any(path: &Path, max: usize) -> Result<Clip, String> {
    if path.extension().is_some_and(|e| e == "jgclip") {
        return Clip::load(path).map_err(|e| format!("{}: {e}", path.display()));
    }
    let (clip, warnings) = decode::gif_to_clip(path, max)?;
    for w in warnings {
        eprintln!("jgreet-prerender: warning: {w}");
    }
    Ok(clip)
}

fn preview(clip: Clip, args: &Args) -> io::Result<()> {
    let profile = args.profile.unwrap_or_else(Profile::detect);
    let renderer = Renderer::new(profile);
    let info = format!(
        " {}x{} px · {} frames · {:?} · {:?} · q quits, space pauses{} ",
        clip.width,
        clip.height,
        clip.frames.len(),
        profile,
        args.glyphs,
        if args.pulse { ", keys pulse" } else { "" }
    );
    let mut pane =
        Pane::new(Box::new(ClipPlayer::new(clip, args.glyphs, args.fit))).with_pulse(args.pulse);
    let mut terminal = ratatui::init();
    let result = (|| -> io::Result<()> {
        let mut last = Instant::now();
        let mut paused = false;
        loop {
            let now = Instant::now();
            if !paused {
                pane.step((now - last).as_secs_f64());
            }
            last = now;
            terminal.draw(|f| {
                let area = f.area();
                // A bordered pane like the greeter's, sized by --size or the
                // terminal minus a margin.
                let (cols, rows) = args.size.map_or(
                    (area.width.saturating_sub(4), area.height.saturating_sub(3)),
                    |(c, r)| (c + 2, r + 2),
                );
                let (w, h) = (
                    cols.min(area.width),
                    rows.min(area.height.saturating_sub(1)),
                );
                let rect = Rect::new(area.x + (area.width - w) / 2, area.y, w, h);
                let block = Block::bordered();
                let inner = block.inner(rect);
                f.render_widget(block, rect);
                pane.render(inner, f.buffer_mut(), &renderer);
                let bottom = Rect::new(
                    area.x,
                    area.y + area.height.saturating_sub(1),
                    area.width,
                    1,
                );
                f.render_widget(
                    Paragraph::new(format!(
                        "{info}· pane {}x{} cells",
                        inner.width, inner.height
                    )),
                    bottom,
                );
            })?;
            let deadline = now + Duration::from_millis(33);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                if !event::poll(left)? {
                    break;
                }
                if let Event::Key(k) = event::read()?
                    && k.kind == KeyEventKind::Press
                {
                    match k.code {
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        KeyCode::Char(' ') => paused = !paused,
                        _ => pane.poke(Poke::Key),
                    }
                }
            }
        }
    })();
    ratatui::restore();
    result
}
