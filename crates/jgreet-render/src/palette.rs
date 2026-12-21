//! Indexed palettes with Oklab coordinates for nearest-colour search.
//!
//! Adapted from termimg's `Palette256`. A palette keeps its full index
//! numbering but only searches the entries in `usable`, so a profile can opt
//! out of part of it (the redefinable 16 system colours in 256-colour mode, the
//! bright backgrounds the Linux console can't show) without renumbering.

use crate::color::{Oklab, Rgb};

pub struct Palette {
    lab: Vec<Oklab>,
    usable: Vec<u8>,
}

/// The Linux kernel console's default palette (VGA colours). On the bare VT
/// these are exactly what gets drawn, unless someone ran `setvtrgb`.
const CONSOLE16: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (170, 0, 0),
    (0, 170, 0),
    (170, 85, 0),
    (0, 0, 170),
    (170, 0, 170),
    (0, 170, 170),
    (170, 170, 170),
    (85, 85, 85),
    (255, 85, 85),
    (85, 255, 85),
    (255, 255, 85),
    (85, 85, 255),
    (255, 85, 255),
    (85, 255, 255),
    (255, 255, 255),
];

/// The standard xterm 256-colour palette: 16 system + 6x6x6 cube + 24 greys.
fn xterm256_rgb() -> Vec<Rgb> {
    const SYS: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (128, 0, 0),
        (0, 128, 0),
        (128, 128, 0),
        (0, 0, 128),
        (128, 0, 128),
        (0, 128, 128),
        (192, 192, 192),
        (128, 128, 128),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (0, 0, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

    let mut v: Vec<Rgb> = SYS.iter().map(|&(r, g, b)| Rgb::new(r, g, b)).collect();
    for &r in &LEVELS {
        for &g in &LEVELS {
            for &b in &LEVELS {
                v.push(Rgb::new(r, g, b));
            }
        }
    }
    for i in 0..24u8 {
        let l = 8 + i * 10;
        v.push(Rgb::new(l, l, l));
    }
    v
}

impl Palette {
    fn from_rgb(
        colors: impl IntoIterator<Item = Rgb>,
        usable: impl IntoIterator<Item = u8>,
    ) -> Self {
        let lab: Vec<Oklab> = colors.into_iter().map(Oklab::from_rgb).collect();
        let usable: Vec<u8> = usable
            .into_iter()
            .filter(|&i| (i as usize) < lab.len())
            .collect();
        assert!(!usable.is_empty(), "palette with no usable entries");
        Palette { lab, usable }
    }

    /// xterm-256 minus the 16 system colours, which terminal themes redefine
    /// (see termimg's `Palette256::stable`). The cube still has exact black and
    /// white.
    pub fn xterm256_stable() -> Self {
        Self::from_rgb(xterm256_rgb(), 16..=255)
    }

    /// All 16 Linux console colours (foregrounds).
    pub fn console16() -> Self {
        Self::from_rgb(CONSOLE16.iter().map(|&(r, g, b)| Rgb::new(r, g, b)), 0..16)
    }

    /// The 8 non-bright console colours: the Linux console can't show bright
    /// backgrounds without giving up blinking/bold semantics.
    pub fn console8() -> Self {
        Self::from_rgb(CONSOLE16.iter().map(|&(r, g, b)| Rgb::new(r, g, b)), 0..8)
    }

    /// Nearest usable index to `c` by Oklab distance.
    pub fn nearest(&self, c: Oklab) -> u8 {
        let mut best = self.usable[0];
        let mut best_d = f32::MAX;
        for &i in &self.usable {
            let d = c.dist2(self.lab[i as usize]);
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        best
    }

    pub fn lab_of(&self, i: u8) -> Oklab {
        self.lab[i as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_skips_system_colours() {
        let p = Palette::xterm256_stable();
        assert!(p.nearest(Oklab::from_rgb(Rgb::new(255, 0, 0))) >= 16);
        assert_eq!(p.nearest(Oklab::from_rgb(Rgb::BLACK)), 16);
    }

    #[test]
    fn console8_has_no_bright() {
        let p = Palette::console8();
        assert!(p.nearest(Oklab::from_rgb(Rgb::new(255, 255, 255))) < 8);
        assert_eq!(
            Palette::console16().nearest(Oklab::from_rgb(Rgb::new(255, 255, 255))),
            15
        );
    }
}
