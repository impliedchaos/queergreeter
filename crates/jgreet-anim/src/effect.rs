//! Effects any pane can layer over its animation, applied to the pane's
//! sub-pixels after the animation has drawn.
//!
//! [`Pulse`] is plasma's keypress beat made generic: on a key (or a failed
//! login) a ring expands from the pane's centre and everything drawn flashes
//! brighter, both fading out over a moment. Like animations, effects only
//! learn *that* something happened ([`Poke`]), never what was typed.
//!
//! Background (black) sub-pixels: the ring lights them faintly (a soft
//! lavender wash, at most [`tune::BG_RING`] bright), so a pulse reads even
//! over sparse animations and a gif's letterbox bars; the flash leaves them
//! alone, so the pane's background stays background apart from the ring.

use jgreet_render::{Pixels, Rgb};

use crate::Poke;

/// Shared with plasma's built-in pulse so the two look and time alike.
pub mod tune {
    /// Time constant (s) of the exponential fade of the flash and ring.
    pub const PULSE_DECAY: f64 = 0.4;
    /// Ring speed (half-heights per second) and sharpness (bigger = thinner).
    pub const RIPPLE_SPEED: f64 = 2.5;
    pub const RIPPLE_SHARPNESS: f64 = 40.0;
    /// Extra brightness of drawn sub-pixels at the start of a pulse
    /// (0.5 = half as bright again).
    pub const FLASH: f64 = 0.5;
    /// Extra brightness of drawn sub-pixels on the ring's crest, and how much
    /// the crest also lifts them towards white (so saturated colours whose
    /// channels are already maxed still show it).
    pub const RING_GAIN: f64 = 0.8;
    pub const RING_WHITE: f64 = 0.25;
    /// Peak brightness (0..1) of the ring over background, and its tint.
    pub const BG_RING: f64 = 0.22;
    pub const BG_TINT: (f64, f64, f64) = (0.85, 0.75, 1.0);
    /// Background sub-pixels dimmer than this (0..255) stay black, so a
    /// fading ring doesn't leave near-black specks over the background.
    pub const BG_MIN: f64 = 12.0;
    /// Below this level the pulse is over and costs nothing.
    pub const ACTIVE_MIN: f64 = 0.01;
    /// Beyond this distance from the crest (in half-heights) the ring is
    /// treated as zero: exp(-0.45² · 40) ≈ 3e-4.
    pub const RING_REACH: f64 = 0.45;
}

/// The keypress pulse. Deterministic: its state is just a level and the time
/// since the last poke.
#[derive(Clone, Debug)]
pub struct Pulse {
    level: f64,
    since: f64,
}

impl Default for Pulse {
    fn default() -> Self {
        Pulse::new()
    }
}

impl Pulse {
    pub fn new() -> Self {
        Pulse {
            level: 0.0,
            since: 1e9,
        }
    }

    /// Keys and failed logins start a pulse; a successful login doesn't.
    pub fn poke(&mut self, poke: Poke) {
        if matches!(poke, Poke::Key | Poke::AuthFailed) {
            self.level = 1.0;
            self.since = 0.0;
        }
    }

    pub fn step(&mut self, dt: f64) {
        if !self.active() {
            return;
        }
        let dt = dt.clamp(0.0, 0.1);
        self.since += dt;
        self.level *= (-dt / tune::PULSE_DECAY).exp();
        if self.level < tune::ACTIVE_MIN {
            self.level = 0.0;
        }
    }

    /// Whether a pulse is still visible; when not, [`Pulse::apply`] is free.
    pub fn active(&self) -> bool {
        self.level >= tune::ACTIVE_MIN
    }

    /// Current strength, 1 right after a poke, fading to 0.
    pub fn level(&self) -> f64 {
        self.level
    }

    /// Brightens `px` in place: the flash on drawn sub-pixels, the ring on
    /// all of them (faintly on black). Does nothing once the pulse is over.
    pub fn apply(&self, px: &mut Pixels) {
        let (w, h) = (px.width(), px.height());
        if !self.active() || w == 0 || h == 0 {
            return;
        }
        let (wf, hf) = (w as f64, h as f64);
        // Same geometry as plasma: sub-pixels about square, y spans -1..1.
        let scale = hf / 2.0;
        let ring_r = self.since * tune::RIPPLE_SPEED;
        let flash = tune::FLASH * self.level;
        let (tr, tg, tb) = tune::BG_TINT;
        for y in 0..h {
            let v = (y as f64 + 0.5 - hf / 2.0) / scale;
            for x in 0..w {
                let u = (x as f64 + 0.5 - wf / 2.0) / scale;
                let d = (u * u + v * v).sqrt() - ring_r;
                let ring = if d.abs() < tune::RING_REACH {
                    self.level * (-d * d * tune::RIPPLE_SHARPNESS).exp()
                } else {
                    0.0
                };
                let c = px.get(x, y);
                if c.is_black() {
                    let s = ring * tune::BG_RING * 255.0;
                    if s >= tune::BG_MIN {
                        px.set(x, y, Rgb::new(chan(s * tr), chan(s * tg), chan(s * tb)));
                    }
                    continue;
                }
                let gain = 1.0 + flash + tune::RING_GAIN * ring;
                let lift = tune::RING_WHITE * ring * 255.0;
                let f = |ch: u8| chan(ch as f64 * gain + lift);
                px.set(x, y, Rgb::new(f(c.r), f(c.g), f(c.b)));
            }
        }
    }
}

fn chan(v: f64) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decays_to_inactive() {
        let mut p = Pulse::new();
        assert!(!p.active());
        p.poke(Poke::AuthOk);
        assert!(!p.active());
        p.poke(Poke::Key);
        assert!(p.active());
        for _ in 0..30 {
            p.step(0.1);
        }
        assert!(!p.active());
        assert_eq!(p.level(), 0.0);
        p.poke(Poke::AuthFailed);
        assert!(p.active());
    }

    #[test]
    fn brightens_mid_pulse_and_is_free_when_idle() {
        let grey = Rgb::new(100, 100, 100);
        let mut px = Pixels::new(10, 4);
        px.clear(grey);
        let mut p = Pulse::new();
        p.apply(&mut px);
        assert!((0..px.height()).all(|y| (0..px.width()).all(|x| px.get(x, y) == grey)));

        p.poke(Poke::Key);
        p.step(0.05);
        p.apply(&mut px);
        let brighter = (0..px.height())
            .flat_map(|y| (0..px.width()).map(move |x| (x, y)))
            .all(|(x, y)| px.get(x, y).r > grey.r);
        assert!(brighter, "flash should brighten every drawn sub-pixel");
    }

    #[test]
    fn ring_lights_background_faintly() {
        let mut p = Pulse::new();
        p.poke(Poke::Key);
        p.step(0.1); // ring at 0.25 half-heights: inside the pane
        let mut px = Pixels::new(20, 8);
        p.apply(&mut px);
        let lit: Vec<Rgb> = (0..px.height())
            .flat_map(|y| (0..px.width()).map(move |x| (x, y)))
            .map(|(x, y)| px.get(x, y))
            .filter(|c| !c.is_black())
            .collect();
        assert!(!lit.is_empty());
        let cap = (tune::BG_RING * 255.0).ceil() as u8;
        assert!(lit.iter().all(|c| c.r.max(c.g).max(c.b) <= cap));
        // Corners are far from the ring and stay background.
        assert!(px.get(0, 0).is_black());
    }

    #[test]
    fn deterministic() {
        let run = || {
            let mut p = Pulse::new();
            p.poke(Poke::Key);
            p.step(0.07);
            let mut px = Pixels::new(12, 6);
            px.fill_rect(3, 3, 10, 10, Rgb::new(10, 200, 90));
            p.apply(&mut px);
            (0..px.height())
                .flat_map(|y| (0..px.width()).map(move |x| (x, y)))
                .map(|(x, y)| px.get(x, y))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn tiny_canvases() {
        let mut p = Pulse::new();
        p.poke(Poke::Key);
        p.apply(&mut Pixels::new(0, 0));
        p.apply(&mut Pixels::new(1, 1));
    }
}
