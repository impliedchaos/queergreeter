//! Pre-rendered clips: RGB frames plus delays, written by `jgreet-prerender`
//! from a GIF and played back by [`ClipPlayer`] (`anim = "gif"`). The greeter
//! never decodes images: it only reads this simple format, checks every size
//! against hard limits first, and resizes to the pane itself.
//!
//! File layout (`.jgclip`, all integers little-endian):
//!
//! ```text
//! magic      8 bytes   "JGCLIP1\0"
//! width      u16       pixels, 1..=MAX_SIDE
//! height     u16       pixels, 1..=MAX_SIDE
//! frames     u32       1..=MAX_FRAMES
//! delays     frames x u32   milliseconds per frame
//! pixels     frames x width x height x 3 bytes (RGB, row-major)
//! ```
//!
//! Black (0,0,0) is the pane background, as everywhere else.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use jgreet_render::{GlyphSet, Pixels, Rgb};

use crate::{Animation, Poke};

pub const MAGIC: &[u8; 8] = b"JGCLIP1\0";
pub const MAX_SIDE: u16 = 1024;
pub const MAX_FRAMES: u32 = 1000;
/// Largest file the greeter will read.
pub const MAX_BYTES: u64 = 64 << 20;
/// Frame delays are clamped to this range when played.
pub const MIN_DELAY_MS: u32 = 20;
pub const MAX_DELAY_MS: u32 = 60_000;
const HEADER: usize = 8 + 2 + 2 + 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub delay_ms: u32,
    /// width x height x 3 bytes.
    pub rgb: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub width: u16,
    pub height: u16,
    pub frames: Vec<Frame>,
}

impl Clip {
    fn frame_len(&self) -> usize {
        self.width as usize * self.height as usize * 3
    }

    /// Checks sizes against the limits.
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=MAX_SIDE).contains(&self.width) || !(1..=MAX_SIDE).contains(&self.height) {
            return Err(format!("size {}x{} out of range", self.width, self.height));
        }
        if self.frames.is_empty() || self.frames.len() > MAX_FRAMES as usize {
            return Err(format!(
                "{} frames (1..={MAX_FRAMES} allowed)",
                self.frames.len()
            ));
        }
        let total = (HEADER + self.frames.len() * (4 + self.frame_len())) as u64;
        if total > MAX_BYTES {
            return Err(format!("{total} bytes, over the {MAX_BYTES} byte limit"));
        }
        if self.frames.iter().any(|f| f.rgb.len() != self.frame_len()) {
            return Err("frame with the wrong pixel count".into());
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::with_capacity(HEADER + self.frames.len() * (4 + self.frame_len()));
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&self.width.to_le_bytes());
        b.extend_from_slice(&self.height.to_le_bytes());
        b.extend_from_slice(&(self.frames.len() as u32).to_le_bytes());
        for f in &self.frames {
            b.extend_from_slice(&f.delay_ms.to_le_bytes());
        }
        for f in &self.frames {
            b.extend_from_slice(&f.rgb);
        }
        Ok(b)
    }

    /// Parses a clip. Every size is checked before anything is allocated, and
    /// the data must be exactly as long as the header says.
    pub fn from_bytes(b: &[u8]) -> Result<Clip, String> {
        if b.len() < HEADER || &b[..8] != MAGIC {
            return Err("not a jgclip file".into());
        }
        let width = u16::from_le_bytes([b[8], b[9]]);
        let height = u16::from_le_bytes([b[10], b[11]]);
        let n = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(format!("size {width}x{height} out of range"));
        }
        if !(1..=MAX_FRAMES).contains(&n) {
            return Err(format!("{n} frames (1..={MAX_FRAMES} allowed)"));
        }
        let n = n as usize;
        let frame_len = width as usize * height as usize * 3;
        let want = HEADER + n * 4 + n * frame_len;
        if b.len() != want {
            return Err(format!("{} bytes, header says {want}", b.len()));
        }
        let delays = &b[HEADER..HEADER + n * 4];
        let pixels = &b[HEADER + n * 4..];
        let frames = delays
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pixels.chunks_exact(frame_len))
            .map(|(d, rgb)| Frame {
                delay_ms: u32::from_le_bytes([d[0], d[1], d[2], d[3]]),
                rgb: rgb.to_vec(),
            })
            .collect();
        Ok(Clip {
            width,
            height,
            frames,
        })
    }

    /// Reads a clip file, refusing anything over [`MAX_BYTES`] before reading.
    pub fn load(path: &Path) -> Result<Clip, String> {
        let len = fs::metadata(path).map_err(|e| e.to_string())?.len();
        if len > MAX_BYTES {
            return Err(format!("{len} bytes, over the {MAX_BYTES} byte limit"));
        }
        Clip::from_bytes(&fs::read(path).map_err(|e| e.to_string())?)
    }

    /// Writes atomically (temp file + rename) next to `path`.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = self.to_bytes().map_err(io::Error::other)?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = Path::new(&tmp);
        let mut f = fs::File::create(tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        fs::rename(tmp, path)
    }
}

/// For each destination index, the source indices it covers and their weights
/// (box filter: area-averaging when shrinking, nearest when growing).
fn weights(src: usize, dst: usize) -> Vec<Vec<(usize, f32)>> {
    let scale = src as f64 / dst as f64;
    (0..dst)
        .map(|d| {
            let (a, b) = (d as f64 * scale, (d + 1) as f64 * scale);
            if b - a <= 1.0 {
                let i = (((a + b) / 2.0) as usize).min(src - 1);
                return vec![(i, 1.0)];
            }
            let mut w = Vec::new();
            let mut i = a.floor() as usize;
            while (i as f64) < b && i < src {
                let cover = (b.min(i as f64 + 1.0) - a.max(i as f64)) / (b - a);
                if cover > 0.0 {
                    w.push((i, cover as f32));
                }
                i += 1;
            }
            w
        })
        .collect()
}

/// Resizes an RGB image (`sw` x `sh` x 3 bytes) to `dw` x `dh`.
pub fn resize_rgb(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 || src.len() < sw * sh * 3 {
        return vec![0; dw * dh * 3];
    }
    // Horizontal pass into floats, then vertical.
    let wx = weights(sw, dw);
    let mut mid = vec![0f32; dw * sh * 3];
    for y in 0..sh {
        for (dx, ws) in wx.iter().enumerate() {
            for c in 0..3 {
                mid[(y * dw + dx) * 3 + c] = ws
                    .iter()
                    .map(|&(sx, w)| src[(y * sw + sx) * 3 + c] as f32 * w)
                    .sum();
            }
        }
    }
    let wy = weights(sh, dh);
    let mut out = vec![0u8; dw * dh * 3];
    for (dy, ws) in wy.iter().enumerate() {
        for dx in 0..dw {
            for c in 0..3 {
                let v: f32 = ws
                    .iter()
                    .map(|&(sy, w)| mid[(sy * dw + dx) * 3 + c] * w)
                    .sum();
                out[(dy * dw + dx) * 3 + c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// How a clip is fitted to its pane. Sub-pixels are taken as square.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Whole clip inside the pane, aspect kept, centred; the rest stays
    /// background (letterboxed).
    #[default]
    Contain,
    /// Fills the pane, aspect kept, centred; what sticks out is cropped.
    Cover,
    /// Fills the pane exactly; the aspect is not kept.
    Stretch,
}

impl Fit {
    pub fn from_name(name: &str) -> Option<Fit> {
        match name {
            "contain" => Some(Fit::Contain),
            "cover" => Some(Fit::Cover),
            "stretch" => Some(Fit::Stretch),
            _ => None,
        }
    }
}

/// Plays a [`Clip`] in a pane, fitted to it per its [`Fit`], looping forever.
pub struct ClipPlayer {
    clip: Clip,
    glyphs: GlyphSet,
    fit: Fit,
    /// Frames scaled to the current pane: (x offset, y offset, w, h, frames).
    fitted: (usize, usize, usize, usize, Vec<Vec<Rgb>>),
    frame: usize,
    t: f64,
}

impl ClipPlayer {
    /// `clip` must have passed [`Clip::validate`] (`load` and `from_bytes` do).
    pub fn new(clip: Clip, glyphs: GlyphSet, fit: Fit) -> Self {
        ClipPlayer {
            clip,
            glyphs,
            fit,
            fitted: (0, 0, 0, 0, Vec::new()),
            frame: 0,
            t: 0.0,
        }
    }

    fn delay(&self) -> f64 {
        let ms = self.clip.frames.get(self.frame).map_or(100, |f| f.delay_ms);
        ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS) as f64 / 1000.0
    }
}

impl Animation for ClipPlayer {
    fn name(&self) -> &'static str {
        "gif"
    }

    fn resize(&mut self, cols: u16, rows: u16) {
        let pw = cols as usize * jgreet_render::pixels::SUB_X;
        let ph = rows as usize * jgreet_render::pixels::SUB_Y;
        let (cw, ch) = (self.clip.width as usize, self.clip.height as usize);
        if pw == 0 || ph == 0 || cw == 0 || ch == 0 {
            self.fitted = (0, 0, 0, 0, Vec::new());
            return;
        }
        // Scaled size (w, h); then the visible part of it, centred both ways:
        // larger than the pane = cropped, smaller = letterboxed.
        let (sx, sy) = (pw as f64 / cw as f64, ph as f64 / ch as f64);
        let (w, h) = match self.fit {
            Fit::Stretch => (pw, ph),
            Fit::Contain | Fit::Cover => {
                let s = if self.fit == Fit::Cover {
                    sx.max(sy)
                } else {
                    sx.min(sy)
                };
                (
                    ((cw as f64 * s).round() as usize).max(1),
                    ((ch as f64 * s).round() as usize).max(1),
                )
            }
        };
        let (vw, vh) = (w.min(pw), h.min(ph));
        let (cx, cy) = ((w - vw) / 2, (h - vh) / 2);
        let frames = self
            .clip
            .frames
            .iter()
            .map(|f| {
                let rgb = resize_rgb(&f.rgb, cw, ch, w, h);
                let px = rgb.as_chunks::<3>().0;
                (cy..cy + vh)
                    .flat_map(|y| px[y * w + cx..y * w + cx + vw].iter())
                    .map(|p| Rgb::new(p[0], p[1], p[2]))
                    .collect()
            })
            .collect();
        self.fitted = ((pw - vw) / 2, (ph - vh) / 2, vw, vh, frames);
    }

    fn step(&mut self, dt: f64) {
        let n = self.clip.frames.len();
        if n == 0 {
            return;
        }
        self.t += dt.clamp(0.0, 0.25);
        // Bounded: at most a few frames per step even with tiny delays.
        for _ in 0..n.min(16) {
            let d = self.delay();
            if self.t < d {
                break;
            }
            self.t -= d;
            self.frame = (self.frame + 1) % n;
        }
        self.t = self.t.min(self.delay());
    }

    fn poke(&mut self, _poke: Poke) {}

    fn draw(&self, px: &mut Pixels) {
        let (ox, oy, w, h, frames) = &self.fitted;
        let Some(f) = frames.get(self.frame) else {
            return;
        };
        for y in 0..*h {
            for x in 0..*w {
                px.set(ox + x, oy + y, f[y * w + x]);
            }
        }
    }

    fn glyphs(&self) -> GlyphSet {
        self.glyphs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(w: u16, h: u16, n: usize) -> Clip {
        Clip {
            width: w,
            height: h,
            frames: (0..n)
                .map(|i| Frame {
                    delay_ms: 50,
                    rgb: vec![(i * 40) as u8; w as usize * h as usize * 3],
                })
                .collect(),
        }
    }

    #[test]
    fn round_trips() {
        let c = clip(5, 3, 4);
        assert_eq!(Clip::from_bytes(&c.to_bytes().unwrap()).unwrap(), c);
    }

    #[test]
    fn rejects_bad_files() {
        let good = clip(4, 4, 2).to_bytes().unwrap();
        assert!(Clip::from_bytes(b"nope").is_err());
        assert!(Clip::from_bytes(&good[..good.len() - 1]).is_err());
        let mut long = good.clone();
        long.push(0);
        assert!(Clip::from_bytes(&long).is_err());
        let mut huge = good.clone();
        huge[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Clip::from_bytes(&huge).is_err());
        let mut zero = good;
        zero[12..16].copy_from_slice(&0u32.to_le_bytes());
        assert!(Clip::from_bytes(&zero).is_err());
    }

    #[test]
    fn resize_averages_and_keeps_flat_colour() {
        // 2x1 black/white -> 1x1 grey.
        assert_eq!(
            resize_rgb(&[0, 0, 0, 255, 255, 255], 2, 1, 1, 1),
            vec![128, 128, 128]
        );
        let flat = vec![77u8; 7 * 5 * 3];
        assert!(resize_rgb(&flat, 7, 5, 3, 11).iter().all(|&v| v == 77));
        assert_eq!(resize_rgb(&[], 0, 0, 2, 2), vec![0; 12]);
    }

    #[test]
    fn player_fits_loops_and_survives_tiny() {
        let mut p = ClipPlayer::new(clip(10, 10, 3), GlyphSet::Blocks, Fit::Contain);
        p.resize(10, 4); // 20 x 16 sub-pixels -> 16 x 16, centred
        assert_eq!((p.fitted.0, p.fitted.2, p.fitted.3), (2, 16, 16));
        for _ in 0..10 {
            p.step(0.05);
        }
        assert!(p.frame < 3);
        let mut px = Pixels::new(10, 4);
        p.draw(&mut px);
        p.resize(0, 0);
        p.step(1.0);
        p.draw(&mut Pixels::new(0, 0));
    }

    #[test]
    fn fit_modes() {
        // 10 x 10 clip in a 20 x 16 sub-pixel pane (10 x 4 cells).
        let fitted = |fit| {
            let mut p = ClipPlayer::new(clip(10, 10, 1), GlyphSet::Blocks, fit);
            p.resize(10, 4);
            let (x, y, w, h, f) = p.fitted;
            assert_eq!(f[0].len(), w * h);
            (x, y, w, h)
        };
        assert_eq!(fitted(Fit::Contain), (2, 0, 16, 16));
        assert_eq!(fitted(Fit::Cover), (0, 0, 20, 16));
        assert_eq!(fitted(Fit::Stretch), (0, 0, 20, 16));
        // Cover crops the middle: a left/right split clip keeps both halves.
        let mut c = clip(2, 1, 1);
        c.frames[0].rgb = vec![0, 0, 0, 255, 255, 255];
        let mut p = ClipPlayer::new(c, GlyphSet::Blocks, Fit::Cover);
        p.resize(1, 4); // 2 x 16: scaled to 32 x 16, middle 2 columns kept
        let f = &p.fitted.4[0];
        assert_eq!(f.len(), 2 * 16);
        assert!(f[0] != f[1], "both halves visible");
        assert_eq!(Fit::from_name("cover"), Some(Fit::Cover));
        assert_eq!(Fit::from_name("zoom"), None);
    }
}
