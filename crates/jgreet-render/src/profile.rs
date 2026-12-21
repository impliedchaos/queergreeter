//! Output profiles: what colours and glyphs the terminal can show.

use crate::symbols::GlyphSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// 24-bit colour, any glyph (alacritty).
    Truecolor,
    /// xterm-256 colour, any glyph.
    Indexed256,
    /// The bare Linux console: 16 foregrounds, 8 backgrounds, block glyphs only.
    Console16,
}

impl Profile {
    /// Guess from the environment.
    pub fn detect() -> Self {
        let term = std::env::var("TERM").ok();
        let colorterm = std::env::var("COLORTERM").ok();
        Self::detect_from(term.as_deref(), colorterm.as_deref())
    }

    pub fn detect_from(term: Option<&str>, colorterm: Option<&str>) -> Self {
        if term == Some("linux") {
            return Profile::Console16;
        }
        match colorterm {
            Some("truecolor" | "24bit") => Profile::Truecolor,
            _ if term.is_some_and(|t| t.contains("alacritty") || t.contains("direct")) => {
                Profile::Truecolor
            }
            _ => Profile::Indexed256,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "truecolor" | "24bit" => Profile::Truecolor,
            "256" => Profile::Indexed256,
            "console" | "16" => Profile::Console16,
            _ => return None,
        })
    }

    /// The glyph set actually usable for a wanted one.
    pub fn glyphs(self, wanted: GlyphSet) -> GlyphSet {
        match self {
            Profile::Console16 => GlyphSet::Console,
            _ => wanted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection() {
        assert_eq!(
            Profile::detect_from(Some("linux"), Some("truecolor")),
            Profile::Console16
        );
        assert_eq!(
            Profile::detect_from(Some("alacritty"), None),
            Profile::Truecolor
        );
        assert_eq!(
            Profile::detect_from(Some("xterm-256color"), Some("truecolor")),
            Profile::Truecolor
        );
        assert_eq!(
            Profile::detect_from(Some("xterm-256color"), None),
            Profile::Indexed256
        );
        assert_eq!(Profile::detect_from(None, None), Profile::Indexed256);
    }

    #[test]
    fn console_forces_console_glyphs() {
        assert_eq!(Profile::Console16.glyphs(GlyphSet::All), GlyphSet::Console);
        assert_eq!(
            Profile::Truecolor.glyphs(GlyphSet::Braille),
            GlyphSet::Braille
        );
    }
}
