//! Glyph dictionary for cell matching. Adapted from termimg (`src/symbols.rs`).
//!
//! Every cell is a 2x4 grid of sub-pixels. A symbol is a glyph plus an 8-bit
//! coverage mask of which sub-pixels are foreground. The bit for sub-pixel
//! (x, y) is `y * 2 + x`:
//!
//! ```text
//!   bit0 bit1
//!   bit2 bit3
//!   bit4 bit5
//!   bit6 bit7
//! ```

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub ch: char,
    pub mask: u8,
}

/// Which glyph families to search.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlyphSet {
    /// Space, full and half blocks only: what a ~512-glyph console font has
    /// (VGA8x8 / CP437).
    Console,
    /// Space, full/half blocks and quadrants. Smooth and colourful; cheap.
    Blocks,
    /// All 256 braille patterns. Line art and fine detail, one colour pair.
    Braille,
    /// Blocks + braille: the full chafa-style search. Best, and ~17x the cost
    /// of `Blocks`.
    All,
}

impl GlyphSet {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "console" => GlyphSet::Console,
            "blocks" => GlyphSet::Blocks,
            "braille" => GlyphSet::Braille,
            "all" => GlyphSet::All,
            _ => return None,
        })
    }

    pub fn symbols(self) -> &'static [Symbol] {
        static CONSOLE: OnceLock<Vec<Symbol>> = OnceLock::new();
        static BLOCKS: OnceLock<Vec<Symbol>> = OnceLock::new();
        static BRAILLE: OnceLock<Vec<Symbol>> = OnceLock::new();
        static ALL: OnceLock<Vec<Symbol>> = OnceLock::new();
        match self {
            GlyphSet::Console => CONSOLE.get_or_init(|| CONSOLE_SYMBOLS.to_vec()),
            GlyphSet::Blocks => BLOCKS.get_or_init(|| BLOCK_SYMBOLS.to_vec()),
            GlyphSet::Braille => BRAILLE.get_or_init(all_braille),
            GlyphSet::All => ALL.get_or_init(|| {
                let mut v = BLOCK_SYMBOLS.to_vec();
                v.extend(all_braille());
                v
            }),
        }
    }
}

const fn sym(ch: char, mask: u8) -> Symbol {
    Symbol { ch, mask }
}

const CONSOLE_SYMBOLS: [Symbol; 6] = [
    sym(' ', 0x00),
    sym('█', 0xFF),
    sym('▀', 0x0F),
    sym('▄', 0xF0),
    sym('▌', 0x55),
    sym('▐', 0xAA),
];

const BLOCK_SYMBOLS: [Symbol; 16] = [
    sym(' ', 0x00),
    sym('█', 0xFF),
    sym('▀', 0x0F),
    sym('▄', 0xF0),
    sym('▌', 0x55),
    sym('▐', 0xAA),
    sym('▘', 0x05),
    sym('▝', 0x0A),
    sym('▖', 0x50),
    sym('▗', 0xA0),
    sym('▚', 0xA5),
    sym('▞', 0x5A),
    sym('▙', 0xF5),
    sym('▟', 0xFA),
    sym('▛', 0x5F),
    sym('▜', 0xAF),
];

/// Braille codepoint (U+2800..=U+28FF) for a 2x4 grid mask.
fn braille_char(mask: u8) -> char {
    // Grid bit -> braille dot bit. Dots are numbered 1 4 / 2 5 / 3 6 / 7 8.
    const MAP: [u8; 8] = [0x01, 0x08, 0x02, 0x10, 0x04, 0x20, 0x40, 0x80];
    let mut dots = 0u32;
    for (i, &dot) in MAP.iter().enumerate() {
        if mask & (1 << i) != 0 {
            dots |= dot as u32;
        }
    }
    char::from_u32(0x2800 + dots).unwrap_or(' ')
}

fn all_braille() -> Vec<Symbol> {
    (0u16..256)
        .map(|m| sym(braille_char(m as u8), m as u8))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braille_mapping() {
        assert_eq!(braille_char(0x00), '⠀');
        assert_eq!(braille_char(0xFF), '⣿');
        // Left column (bits 0, 2, 4, 6) is dots 1, 2, 3, 7.
        assert_eq!(braille_char(0x55), '⡇');
    }

    #[test]
    fn set_sizes() {
        assert_eq!(GlyphSet::Console.symbols().len(), 6);
        assert_eq!(GlyphSet::Blocks.symbols().len(), 16);
        assert_eq!(GlyphSet::Braille.symbols().len(), 256);
        assert_eq!(GlyphSet::All.symbols().len(), 272);
    }
}
