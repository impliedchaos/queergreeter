# Credits

jojessgreet is GPL-3.0-or-later (see [LICENSE](LICENSE)). It adapts code
from, or was shaped by, the projects below. **Adapted** means code was
ported and changed, and the file says so at the top; **ideas** means only the
approach was taken, with no code copied. Crate dependencies and their
licences are listed separately in [THIRD-PARTY.md](THIRD-PARTY.md).

## Adapted code

### termimg

Rust image-to-terminal renderer by JojessF, doing chafa-style symbol
matching. Licence: **unlicensed, "do what you want"** (its README). It takes
chafa's approach, not its code.

| Our file | From |
|---|---|
| `crates/jgreet-render/src/color.rs` | `src/color.rs`: sRGB/Oklab conversion, distances |
| `crates/jgreet-render/src/palette.rs` | `Palette256` and its "stable" 240-colour palette |
| `crates/jgreet-render/src/symbols.rs` | `src/symbols.rs`: glyph masks for blocks and braille |
| `crates/jgreet-render/src/matcher.rs` | `src/render.rs`: per-cell glyph and colour matching |

### fifo (via gayncmpcpp)

fifo is JojessF's terminal music visualiser for MPD, vendored into
gayncmpcpp (JojessF's Rust port of ncmpcpp) as `rust/vendor/fifo`. Its
plasma and Game of Life modes are fifo's own code. Only fifo's wave,
spectrum and ellipse modes are ported from ncmpcpp, and we took none of
those. fifo declares no licence of its own. It ships inside gayncmpcpp,
which carries ncmpcpp's GPL-2.0-or-later (COPYING), and that is compatible
with our GPL-3.0-or-later either way.

| Our file | From fifo |
|---|---|
| `crates/jgreet-anim/src/life/grid.rs` | `src/life.rs`: Life on a torus with cell ages and fading ghosts (RNG passed in, empty-safe) |
| `crates/jgreet-anim/src/life/mod.rs` | colouring and trails after `draw_life` in `src/vis.rs`; R-pentomino drops |
| `crates/jgreet-anim/src/plasma.rs` | sum-of-sines plasma after `draw_plasma` in `src/vis.rs` |
| `crates/jgreet-anim/src/rng.rs` | xorshift64* generator from `src/life.rs` |
| `crates/jgreet-render/src/color.rs` (`hsv`) | HSV to RGB from `src/vis.rs` |

fifo's own credits, which carry over to those animations:

- **Conway's Game of Life**, devised by John Horton Conway (1970) and
  introduced by Martin Gardner's "Mathematical Games" column in *Scientific
  American*, October 1970. The R-pentomino is one of the patterns Conway
  tracked.
- **[chroma](https://github.com/yuri-xyz/chroma)** by yuri-xyz: fifo's plasma
  is an ASCII shader in its spirit. (fifo also took chroma's glyph ramps; we
  don't use them, since our renderer picks glyphs by matching.)

## Ideas only (no code copied)

| Project | Licence | What we took |
|---|---|---|
| [chafa](https://hpjansson.org/chafa/) | LGPL-3.0 | symbol matching: pick the glyph and colour pair that best fits each cell's pixels (via termimg) |
| [greetd](https://sr.ht/~kennylevinsen/greetd/) | GPL-3.0 | the IPC protocol (via the `greetd_ipc` crate's types; framing is our own) |
| [tuigreet](https://github.com/apognu/tuigreet) | GPL-3.0 | greetd conversation flow, X session wrapping with startx, remembering users |
| disgreet | Apache-2.0 | small core/UI split, previous-user cache, cage + alacritty deployment |
| [cbonsai](https://gitlab.com/jallbrit/cbonsai) | GPL-3.0 | the idea of a bonsai that grows branch by branch (`bonsai.rs` is our own) |
| Doom PSX fire | (algorithm) | the heat-spread fire effect, as described by Fabien Sanglard; colour ramp and tuning are our own (`fire.rs`) |

## Assets

- `gif/`: GIFs supplied by the project owner for the gif panes.
