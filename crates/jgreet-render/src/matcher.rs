//! Per-cell symbol matching. Adapted from termimg (`src/render.rs`).
//!
//! For each candidate glyph, split the cell's 8 sub-pixels by the glyph's mask,
//! take the mean colour of each side, and score the squared Oklab error of
//! drawing the cell with those two colours. The lowest error wins.

use crate::color::Oklab;
use crate::palette::Palette;
use crate::symbols::Symbol;

/// A matched cell with free (unquantized) colours.
#[derive(Clone, Copy, Debug)]
pub struct Matched {
    pub ch: char,
    pub fg: Oklab,
    pub bg: Oklab,
}

/// Mean foreground/background colours under `mask`.
fn means(px: &[Oklab; 8], mask: u8) -> (Oklab, Oklab) {
    let (mut fg, mut bg) = (Oklab::ZERO, Oklab::ZERO);
    let (mut nf, mut nb) = (0u32, 0u32);
    for (i, &p) in px.iter().enumerate() {
        if mask & (1 << i) != 0 {
            fg = fg + p;
            nf += 1;
        } else {
            bg = bg + p;
            nb += 1;
        }
    }
    let fg_mean = if nf > 0 {
        fg.scale(1.0 / nf as f32)
    } else {
        Oklab::ZERO
    };
    let bg_mean = if nb > 0 {
        bg.scale(1.0 / nb as f32)
    } else {
        Oklab::ZERO
    };
    // Keep the unused colour sane when a partition is one-sided.
    match (nf, nb) {
        (0, _) => (bg_mean, bg_mean),
        (_, 0) => (fg_mean, fg_mean),
        _ => (fg_mean, bg_mean),
    }
}

fn error(px: &[Oklab; 8], mask: u8, fg: Oklab, bg: Oklab) -> f32 {
    px.iter()
        .enumerate()
        .map(|(i, &p)| p.dist2(if mask & (1 << i) != 0 { fg } else { bg }))
        .sum()
}

/// Lowest-error symbol with free colours (truecolour, or 256 quantized after).
pub fn match_cell(px: &[Oklab; 8], symbols: &[Symbol]) -> Matched {
    let mut best = Matched {
        ch: ' ',
        fg: Oklab::ZERO,
        bg: Oklab::ZERO,
    };
    let mut best_err = f32::MAX;
    for s in symbols {
        let (fg, bg) = means(px, s.mask);
        let err = error(px, s.mask, fg, bg);
        if err < best_err {
            best_err = err;
            best = Matched { ch: s.ch, fg, bg };
        }
    }
    best
}

/// Lowest-error symbol when colours must come from small palettes: the error
/// is scored *after* quantizing, so a glyph that only looks good with colours
/// the palette lacks loses. Worth it for the 16-colour console, where the
/// symbol set is tiny anyway.
pub fn match_cell_quantized(
    px: &[Oklab; 8],
    symbols: &[Symbol],
    fg_pal: &Palette,
    bg_pal: &Palette,
) -> (char, u8, u8) {
    let mut best = (' ', 0u8, 0u8);
    let mut best_err = f32::MAX;
    for s in symbols {
        let (fg, bg) = means(px, s.mask);
        let (fi, bi) = (fg_pal.nearest(fg), bg_pal.nearest(bg));
        let err = error(px, s.mask, fg_pal.lab_of(fi), bg_pal.lab_of(bi));
        if err < best_err {
            best_err = err;
            best = (s.ch, fi, bi);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::symbols::GlyphSet;

    fn cell(top: Rgb, bottom: Rgb) -> [Oklab; 8] {
        let (t, b) = (Oklab::from_rgb(top), Oklab::from_rgb(bottom));
        [t, t, t, t, b, b, b, b]
    }

    #[test]
    fn half_block_for_split_cell() {
        let px = cell(Rgb::new(255, 255, 255), Rgb::BLACK);
        let m = match_cell(&px, GlyphSet::Blocks.symbols());
        // ▀ with white fg, or ▄ with white bg: both are exact.
        assert!(m.ch == '▀' || m.ch == '▄', "{}", m.ch);
    }

    #[test]
    fn console_quantized_uses_dark_backgrounds() {
        let white = Rgb::new(255, 255, 255);
        let px = cell(white, white);
        let (ch, fg, bg) = match_cell_quantized(
            &px,
            GlyphSet::Console.symbols(),
            &Palette::console16(),
            &Palette::console8(),
        );
        assert!(bg < 8);
        // Bright white is only reachable as a foreground, so expect █ in 15.
        assert_eq!((ch, fg), ('█', 15));
    }
}
