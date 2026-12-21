//! Animations for jojessgreet's panes. Each [`Animation`] draws into a
//! sub-pixel canvas; a [`Pane`] owns one animation plus its canvas and renders
//! it into a ratatui buffer through a [`jgreet_render::Renderer`].
//!
//! Animations are decoration: they never see keystroke contents, only that a
//! key was pressed ([`Poke`]).

pub mod bonsai;
pub mod clip;
pub mod fire;
pub mod life;
pub mod matrix;
pub mod plasma;
pub mod rng;

use jgreet_render::{GlyphSet, Pixels, Renderer, Rgb};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

pub use bonsai::Bonsai;
pub use clip::{Clip, ClipPlayer, Fit};
pub use fire::Fire;
pub use life::Life;
pub use matrix::Matrix;
pub use plasma::Plasma;
pub use rng::Rng;

/// Something happened that an animation may react to. Carries no data: an
/// animation must never learn what was typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poke {
    Key,
    AuthFailed,
    AuthOk,
}

pub trait Animation: Send {
    fn name(&self) -> &'static str;
    /// Called with the pane's size in cells whenever it changes (and first).
    fn resize(&mut self, cols: u16, rows: u16);
    /// Advance by `dt` seconds.
    fn step(&mut self, dt: f64);
    fn poke(&mut self, _poke: Poke) {}
    /// Draw into a canvas already cleared to black (black = background).
    fn draw(&self, px: &mut Pixels);
    /// Preferred glyphs; the renderer's profile may narrow them.
    fn glyphs(&self) -> GlyphSet {
        GlyphSet::Blocks
    }
}

/// Builds an animation from its config name.
pub fn by_name(name: &str, rng: &mut Rng, glyphs: Option<GlyphSet>) -> Option<Box<dyn Animation>> {
    Some(match name {
        "life" => Box::new(Life::new(rng.fork())),
        "fire" => Box::new(Fire::new(rng.fork())),
        "bonsai" => Box::new(Bonsai::new(rng.fork(), glyphs.unwrap_or(GlyphSet::Blocks))),
        "matrix" => Box::new(Matrix::new(rng.fork(), glyphs.unwrap_or(GlyphSet::Braille))),
        "plasma" => Box::new(Plasma::new(glyphs.unwrap_or(GlyphSet::Blocks))),
        _ => return None,
    })
}

pub struct Pane {
    anim: Box<dyn Animation>,
    px: Pixels,
    sized: bool,
}

impl Pane {
    pub fn new(anim: Box<dyn Animation>) -> Self {
        Pane {
            anim,
            px: Pixels::default(),
            sized: false,
        }
    }

    pub fn name(&self) -> &'static str {
        self.anim.name()
    }

    pub fn step(&mut self, dt: f64) {
        if self.sized {
            self.anim.step(dt);
        }
    }

    pub fn poke(&mut self, poke: Poke) {
        if self.sized {
            self.anim.poke(poke);
        }
    }

    pub fn render(&mut self, area: Rect, buf: &mut Buffer, renderer: &Renderer) {
        if !self.sized || (self.px.cols(), self.px.rows()) != (area.width, area.height) {
            self.px.resize(area.width, area.height);
            self.anim.resize(area.width, area.height);
            self.sized = true;
        }
        self.px.clear(Rgb::BLACK);
        self.anim.draw(&mut self.px);
        renderer.draw(&self.px, self.anim.glyphs(), area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jgreet_render::Profile;

    #[test]
    fn panes_render_and_resize() {
        let r = Renderer::new(Profile::Truecolor);
        let mut rng = Rng::new(3);
        for name in ["life", "plasma"] {
            let mut pane = Pane::new(by_name(name, &mut rng, None).unwrap());
            for area in [
                Rect::new(0, 0, 10, 5),
                Rect::new(2, 1, 0, 0),
                Rect::new(5, 5, 30, 12),
            ] {
                let mut buf = Buffer::empty(Rect::new(0, 0, 40, 20));
                pane.step(0.03);
                pane.poke(Poke::Key);
                pane.render(area, &mut buf, &r);
            }
        }
        assert!(by_name("nope", &mut rng, None).is_none());
    }
}
