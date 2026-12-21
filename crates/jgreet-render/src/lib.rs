//! Cell graphics for jojessgreet: draw into a sub-pixel [`Pixels`] canvas,
//! then [`Renderer::draw`] matches every cell to the best glyph and colour
//! pair for the terminal's [`Profile`] and writes it into a ratatui buffer.
//!
//! The matching core is adapted from termimg; nothing here knows about greetd.

pub mod color;
pub mod matcher;
pub mod palette;
pub mod pixels;
pub mod profile;
pub mod symbols;

pub use color::{Oklab, Rgb, hsv};
pub use pixels::Pixels;
pub use profile::Profile;
pub use symbols::GlyphSet;

use palette::Palette;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;

/// Turns [`Pixels`] into ratatui cells for one profile. Build once; palettes
/// are precomputed.
pub struct Renderer {
    profile: Profile,
    pal256: Palette,
    fg16: Palette,
    bg8: Palette,
}

impl Renderer {
    pub fn new(profile: Profile) -> Self {
        Renderer {
            profile,
            pal256: Palette::xterm256_stable(),
            fg16: Palette::console16(),
            bg8: Palette::console8(),
        }
    }

    pub fn profile(&self) -> Profile {
        self.profile
    }

    /// Draws `px` into `area` of `buf`, top-left aligned and clipped to both.
    /// All-black cells become blank cells with the terminal's own background.
    pub fn draw(&self, px: &Pixels, glyphs: GlyphSet, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let symbols = self.profile.glyphs(glyphs).symbols();
        let cols = area.width.min(px.cols());
        let rows = area.height.min(px.rows());
        for row in 0..rows {
            for col in 0..cols {
                let raw = px.cell(col, row);
                let Some(cell) = buf.cell_mut((area.x + col, area.y + row)) else {
                    continue;
                };
                if raw.iter().all(|c| c.is_black()) {
                    cell.reset();
                    continue;
                }
                let lab = raw.map(Oklab::from_rgb);
                let (ch, fg, bg) = match self.profile {
                    Profile::Truecolor => {
                        let m = matcher::match_cell(&lab, symbols);
                        (m.ch, rgb_color(m.fg.to_rgb()), rgb_color(m.bg.to_rgb()))
                    }
                    Profile::Indexed256 => {
                        let m = matcher::match_cell(&lab, symbols);
                        (
                            m.ch,
                            indexed_color(self.pal256.nearest(m.fg)),
                            indexed_color(self.pal256.nearest(m.bg)),
                        )
                    }
                    Profile::Console16 => {
                        let (ch, f, b) =
                            matcher::match_cell_quantized(&lab, symbols, &self.fg16, &self.bg8);
                        (ch, console_color(f), console_color(b))
                    }
                };
                cell.set_char(ch).set_fg(fg).set_bg(bg);
            }
        }
    }
}

/// Pure black maps to the terminal's default background, so panes blend in.
fn rgb_color(c: Rgb) -> Color {
    if c.is_black() {
        Color::Reset
    } else {
        Color::Rgb(c.r, c.g, c.b)
    }
}

fn indexed_color(i: u8) -> Color {
    // Index 16 is the cube's black.
    if i == 16 {
        Color::Reset
    } else {
        Color::Indexed(i)
    }
}

/// Named colours emit the classic SGR 30-37/90-97 codes the console knows.
fn console_color(i: u8) -> Color {
    match i {
        0 => Color::Reset,
        1 => Color::Red,
        2 => Color::Green,
        3 => Color::Yellow,
        4 => Color::Blue,
        5 => Color::Magenta,
        6 => Color::Cyan,
        7 => Color::Gray,
        8 => Color::DarkGray,
        9 => Color::LightRed,
        10 => Color::LightGreen,
        11 => Color::LightYellow,
        12 => Color::LightBlue,
        13 => Color::LightMagenta,
        14 => Color::LightCyan,
        _ => Color::White,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_every_profile_at_odd_sizes_without_panicking() {
        for profile in [Profile::Truecolor, Profile::Indexed256, Profile::Console16] {
            let r = Renderer::new(profile);
            for (w, h) in [(0, 0), (1, 1), (3, 2), (80, 24)] {
                let mut px = Pixels::new(w, h);
                for y in 0..px.height() {
                    for x in 0..px.width() {
                        px.set(x, y, hsv((x + y) as f64 / 17.0, 0.8, 0.9));
                    }
                }
                // Buffer smaller and offset from the canvas on purpose.
                let mut buf = Buffer::empty(Rect::new(1, 1, 40, 10));
                for glyphs in [GlyphSet::Console, GlyphSet::Blocks, GlyphSet::All] {
                    r.draw(&px, glyphs, Rect::new(0, 0, 100, 100), &mut buf);
                }
            }
        }
    }

    #[test]
    fn black_cells_are_reset() {
        let r = Renderer::new(Profile::Truecolor);
        let px = Pixels::new(2, 1);
        let mut buf = Buffer::empty(Rect::new(0, 0, 2, 1));
        buf[(0, 0)].set_char('x');
        r.draw(&px, GlyphSet::Blocks, buf.area, &mut buf);
        assert_eq!(buf[(0, 0)].symbol(), " ");
    }
}
