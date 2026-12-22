//! Heavy slanted rain in three layers: far drops are short, dim and slow,
//! near ones long, bright and fast, so the storm has depth. The wind gusts
//! now and then, easing the slant one way or the other; near and mid drops
//! splash where they hit the bottom, and dark cloud bands roll along the top.
//! Keypresses nudge the wind. Braille glyphs suit the thin streaks best.
//!
//! [`crate::Thunderstorm`] wraps this and lights it up with
//! [`Rainstorm::draw_lit`].

use jgreet_render::pixels::{SUB_X, SUB_Y};
use jgreet_render::{GlyphSet, Pixels, Rgb};

use crate::{Animation, Poke, Rng};

mod tune {
    use jgreet_render::Rgb;

    /// Drops per cell of pane area, and a hard cap.
    pub const DENSITY: f64 = 0.2;
    pub const MAX_DROPS: usize = 700;
    /// Random spread of a drop's speed around its layer's (fraction).
    pub const SPEED_JITTER: f64 = 0.15;
    /// Wind slant (sub-pixels sideways per sub-pixel down) at rest, how far a
    /// gust swings it, and the limits it stays in.
    pub const SLANT: f64 = 0.3;
    pub const GUST: f64 = 0.3;
    pub const SLANT_MIN: f64 = -0.1;
    pub const SLANT_MAX: f64 = 0.75;
    /// Seconds between gusts, and how quickly the slant eases to a new one.
    pub const GUST_MIN: f64 = 1.5;
    pub const GUST_MAX: f64 = 5.0;
    pub const GUST_EASE: f64 = 1.2;
    /// A keypress pushes the wind by this much (alternating with the gust).
    pub const KEY_GUST: f64 = 0.12;
    /// Splash droplets: per landing drop, launch speed (sub-pixels/s),
    /// gravity, lifetime (s), and a cap on how many exist at once.
    pub const SPLASH_BITS: usize = 2;
    pub const SPLASH_UP: (f64, f64) = (20.0, 50.0);
    pub const SPLASH_SIDE: (f64, f64) = (8.0, 30.0);
    pub const GRAVITY: f64 = 220.0;
    pub const SPLASH_LIFE: (f64, f64) = (0.15, 0.35);
    pub const MAX_SPLASHES: usize = 240;
    pub const SPLASH_COLOR: Rgb = Rgb::new(150, 170, 200);
    /// Cloud band height as a fraction of the pane (at most CLOUD_MAX
    /// sub-pixels), and how fast it rolls with the wind (sub-pixels/s per unit
    /// of slant, plus a slow base drift).
    pub const CLOUD_FRAC: f64 = 0.22;
    pub const CLOUD_MAX: f64 = 24.0;
    pub const CLOUD_ROLL: f64 = 14.0;
    pub const CLOUD_BASE: f64 = 2.0;
    /// Cloud colours, darkest to lightest, and what lightning lights them to.
    pub const CLOUD_DARK: Rgb = Rgb::new(14, 16, 24);
    pub const CLOUD_LIGHT: Rgb = Rgb::new(52, 58, 76);
    pub const CLOUD_LIT: Rgb = Rgb::new(190, 196, 235);
    /// What rain is pushed towards (by up to RAIN_LIT) in a lightning flash.
    pub const RAIN_LIT: f64 = 0.55;
    pub const LIT: Rgb = Rgb::new(225, 230, 255);
    /// Tail brightness at its far end, relative to the head.
    pub const TAIL: f64 = 0.25;
}

/// One depth layer of rain.
struct Layer {
    /// Fraction of all drops in this layer.
    share: f64,
    /// Fall speed, sub-pixels per second.
    speed: f64,
    /// Streak length range, sub-pixels.
    len: (f64, f64),
    color: Rgb,
    /// Chance a drop splashes when it lands.
    splash: f64,
}

/// Far to near (drawn in this order, so near drops end up on top).
const LAYERS: [Layer; 3] = [
    Layer {
        share: 0.45,
        speed: 55.0,
        len: (2.0, 4.0),
        color: Rgb::new(40, 52, 72),
        splash: 0.0,
    },
    Layer {
        share: 0.35,
        speed: 105.0,
        len: (4.0, 8.0),
        color: Rgb::new(84, 102, 130),
        splash: 0.3,
    },
    Layer {
        share: 0.20,
        speed: 175.0,
        len: (8.0, 15.0),
        color: Rgb::new(160, 180, 212),
        splash: 0.85,
    },
];

pub(crate) fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let l = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
    Rgb::new(l(a.r, b.r), l(a.g, b.g), l(a.b, b.b))
}

pub(crate) fn scale(c: Rgb, t: f64) -> Rgb {
    mix(Rgb::BLACK, c, t)
}

/// Sets a sub-pixel at float coordinates; anything off the canvas (including
/// negative) is dropped.
pub(crate) fn plot(px: &mut Pixels, x: f64, y: f64, c: Rgb) {
    let (x, y) = (x.round(), y.round());
    if x >= 0.0 && y >= 0.0 {
        px.set(x as usize, y as usize, c);
    }
}

fn range(rng: &mut Rng, (lo, hi): (f64, f64)) -> f64 {
    lo + (hi - lo) * rng.random()
}

struct Drop {
    /// Head position, sub-pixels.
    x: f64,
    y: f64,
    speed: f64,
    len: f64,
    layer: usize,
    landed: bool,
}

struct Splash {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    max: f64,
}

pub struct Rainstorm {
    /// Size in sub-pixels.
    w: usize,
    h: usize,
    drops: Vec<Drop>,
    splashes: Vec<Splash>,
    rng: Rng,
    wind: f64,
    wind_target: f64,
    gust_timer: f64,
    /// Cloud clock and horizontal roll.
    t: f64,
    roll: f64,
    phase: [f64; 3],
    glyphs: GlyphSet,
}

impl Rainstorm {
    pub fn new(mut rng: Rng, glyphs: GlyphSet) -> Self {
        let phase = std::array::from_fn(|_| rng.random() * std::f64::consts::TAU);
        let gust_timer = range(&mut rng, (tune::GUST_MIN, tune::GUST_MAX));
        Rainstorm {
            w: 0,
            h: 0,
            drops: Vec::new(),
            splashes: Vec::new(),
            rng,
            wind: tune::SLANT,
            wind_target: tune::SLANT,
            gust_timer,
            t: 0.0,
            roll: 0.0,
            phase,
            glyphs,
        }
    }

    /// Size in sub-pixels.
    pub(crate) fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// Height of the cloud band in sub-pixels.
    pub(crate) fn cloud_h(&self) -> f64 {
        (self.h as f64 * tune::CLOUD_FRAC)
            .round()
            .min(tune::CLOUD_MAX)
    }

    /// Current wind slant (sideways sub-pixels per sub-pixel down).
    pub(crate) fn wind(&self) -> f64 {
        self.wind
    }

    /// A fresh drop: above the pane, or (`anywhere`) mid-fall.
    fn spawn(&mut self, anywhere: bool) -> Drop {
        let (w, h) = (self.w as f64, self.h as f64);
        let mut r = self.rng.random();
        let layer = LAYERS
            .iter()
            .position(|l| {
                r -= l.share;
                r < 0.0
            })
            .unwrap_or(LAYERS.len() - 1);
        let l = &LAYERS[layer];
        let len = range(&mut self.rng, l.len).min(h * 0.5).max(1.0);
        let speed = l.speed * (1.0 + tune::SPEED_JITTER * (2.0 * self.rng.random() - 1.0));
        let y = if anywhere {
            self.rng.random() * (h + len) - len
        } else {
            -self.rng.random() * h * 0.3
        };
        // Pick where it lands, then walk back up the slant, so landings cover
        // the pane evenly whichever way the wind blows.
        let x = self.rng.random() * w - self.wind * (h - y);
        Drop {
            x,
            y,
            speed,
            len,
            layer,
            landed: false,
        }
    }

    fn splash(&mut self, x: f64, layer: usize) {
        let h = self.h as f64;
        let power = LAYERS[layer].speed / LAYERS[LAYERS.len() - 1].speed;
        for i in 0..tune::SPLASH_BITS {
            if self.splashes.len() >= tune::MAX_SPLASHES {
                return;
            }
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let life = range(&mut self.rng, tune::SPLASH_LIFE);
            self.splashes.push(Splash {
                x,
                y: h - 1.0,
                vx: side * range(&mut self.rng, tune::SPLASH_SIDE) + self.wind * 20.0,
                vy: -range(&mut self.rng, tune::SPLASH_UP) * power,
                life,
                max: life,
            });
        }
    }

    /// Draws the storm with lightning at `light` (0 = none, 1 = full flash).
    pub(crate) fn draw_lit(&self, px: &mut Pixels, light: f64) {
        let light = light.clamp(0.0, 1.0);
        let lit = light * tune::RAIN_LIT;
        for (li, layer) in LAYERS.iter().enumerate() {
            let head = mix(layer.color, tune::LIT, lit);
            for d in self.drops.iter().filter(|d| d.layer == li) {
                let n = d.len.ceil() as usize;
                for k in 0..n {
                    let b = 1.0 - (1.0 - tune::TAIL) * k as f64 / n as f64;
                    let y = d.y - k as f64;
                    if y >= self.h as f64 {
                        continue;
                    }
                    plot(px, d.x - self.wind * k as f64, y, scale(head, b));
                }
            }
        }
        for s in &self.splashes {
            let c = scale(tune::SPLASH_COLOR, s.life / s.max);
            plot(px, s.x, s.y, mix(c, tune::LIT, lit));
        }
        self.draw_clouds(px, light);
    }

    fn draw_clouds(&self, px: &mut Pixels, light: f64) {
        let ch = self.cloud_h();
        if ch < 1.0 {
            return;
        }
        let [p0, p1, p2] = self.phase;
        let t = self.t;
        for y in 0..ch as usize {
            let fy = y as f64;
            let depth = fy / ch; // 0 at the top, 1 at the band's lower edge
            for x in 0..self.w {
                let xs = x as f64 + self.roll;
                let n = 0.5
                    + 0.22 * (xs * 0.045 + p0).sin()
                    + 0.17 * (xs * 0.11 + fy * 0.35 + p1 + t * 0.4).sin()
                    + 0.11 * (xs * 0.27 - fy * 0.6 + p2 - t * 0.8).sin();
                let cover = n * 1.3 - depth;
                if cover <= 0.0 {
                    continue;
                }
                let mut c = mix(tune::CLOUD_DARK, tune::CLOUD_LIGHT, n * (1.0 - 0.5 * depth));
                if cover < 0.15 {
                    // Ragged, thinning lower edge.
                    c = scale(c, 0.4 + 4.0 * cover);
                }
                if light > 0.0 {
                    c = mix(c, tune::CLOUD_LIT, light * (0.5 + 0.5 * n));
                }
                px.set(x, y, c);
            }
        }
    }
}

impl Animation for Rainstorm {
    fn name(&self) -> &'static str {
        "rainstorm"
    }

    fn resize(&mut self, cols: u16, rows: u16) {
        self.w = cols as usize * SUB_X;
        self.h = rows as usize * SUB_Y;
        self.drops.clear();
        self.splashes.clear();
        let area = cols as usize * rows as usize;
        if area == 0 {
            return;
        }
        let n = ((area as f64 * tune::DENSITY).round() as usize).clamp(1, tune::MAX_DROPS);
        // Start mid-fall, so the pane isn't empty for the first second.
        self.drops = (0..n).map(|_| self.spawn(true)).collect();
    }

    fn step(&mut self, dt: f64) {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        self.gust_timer -= dt;
        if self.gust_timer <= 0.0 {
            self.gust_timer = range(&mut self.rng, (tune::GUST_MIN, tune::GUST_MAX));
            self.wind_target = (tune::SLANT + tune::GUST * (2.0 * self.rng.random() - 1.0))
                .clamp(tune::SLANT_MIN, tune::SLANT_MAX);
        }
        self.wind += (self.wind_target - self.wind) * (1.0 - (-dt / tune::GUST_EASE).exp());
        self.roll -= (tune::CLOUD_BASE + self.wind * tune::CLOUD_ROLL) * dt;
        if self.w == 0 || self.h == 0 {
            return;
        }
        let h = self.h as f64;
        for i in 0..self.drops.len() {
            let d = &mut self.drops[i];
            d.y += d.speed * dt;
            d.x += self.wind * d.speed * dt;
            if !d.landed && d.y >= h {
                d.landed = true;
                let (x, layer) = (d.x - self.wind * (d.y - h), d.layer);
                if (0.0..self.w as f64).contains(&x) && self.rng.random() < LAYERS[layer].splash {
                    self.splash(x, layer);
                }
            }
            if self.drops[i].y - self.drops[i].len > h {
                self.drops[i] = self.spawn(false);
            }
        }
        for s in &mut self.splashes {
            s.vy += tune::GRAVITY * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.life -= dt;
        }
        self.splashes.retain(|s| s.life > 0.0 && s.y < h);
    }

    fn poke(&mut self, poke: Poke) {
        if let Poke::Key | Poke::AuthFailed = poke {
            // Push away from wherever the gust is heading, so typing sways it.
            let dir = if self.wind_target > tune::SLANT {
                -1.0
            } else {
                1.0
            };
            self.wind_target =
                (self.wind_target + dir * tune::KEY_GUST).clamp(tune::SLANT_MIN, tune::SLANT_MAX);
        }
    }

    fn draw(&self, px: &mut Pixels) {
        self.draw_lit(px, 0.0);
    }

    fn glyphs(&self) -> GlyphSet {
        self.glyphs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit_count(px: &Pixels) -> usize {
        (0..px.height())
            .flat_map(|y| (0..px.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| !px.get(x, y).is_black())
            .count()
    }

    #[test]
    fn rains_splashes_and_stays_bounded() {
        for (c, r) in [(60, 20), (80, 25), (17, 7), (3, 40)] {
            let mut s = Rainstorm::new(Rng::new(5), GlyphSet::Braille);
            s.resize(c, r);
            let mut splashed = false;
            for i in 0..600 {
                s.step(1.0 / 30.0);
                if i % 7 == 0 {
                    s.poke(Poke::Key);
                }
                splashed |= !s.splashes.is_empty();
                assert!(s.drops.len() <= tune::MAX_DROPS);
                assert!(s.splashes.len() <= tune::MAX_SPLASHES);
                assert!((tune::SLANT_MIN..=tune::SLANT_MAX).contains(&s.wind));
            }
            assert!(splashed, "{c}x{r} never splashed");
            let mut px = Pixels::new(c, r);
            s.draw(&mut px);
            assert!(lit_count(&px) > 0);
            // Rain below the cloud band, not just clouds.
            let below = s.cloud_h() as usize;
            assert!(
                (below..px.height()).any(|y| (0..px.width()).any(|x| !px.get(x, y).is_black()))
            );
        }
    }

    #[test]
    fn deterministic() {
        let run = || {
            let mut s = Rainstorm::new(Rng::new(9), GlyphSet::Braille);
            s.resize(30, 10);
            for _ in 0..90 {
                s.step(0.033);
            }
            let mut px = Pixels::new(30, 10);
            s.draw(&mut px);
            (0..px.height())
                .flat_map(|y| (0..px.width()).map(move |x| (x, y)))
                .map(|(x, y)| px.get(x, y))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn survives_tiny_and_empty() {
        for (c, r) in [(0, 0), (1, 1), (0, 5), (5, 0), (1, 9), (9, 1), (2, 2)] {
            let mut s = Rainstorm::new(Rng::new(1), GlyphSet::Braille);
            s.resize(c, r);
            for _ in 0..200 {
                s.step(0.1);
                s.poke(Poke::Key);
            }
            s.step(-1.0);
            s.step(f64::MAX);
            s.draw(&mut Pixels::new(c, r));
            s.draw_lit(&mut Pixels::new(c, r), 1.0);
        }
    }
}
