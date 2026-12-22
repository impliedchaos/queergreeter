# Credits

jojessgreet is GPL-3.0-or-later (see [LICENSE](LICENSE)). It adapts code
from, or was shaped by, the projects below. **Adapted** means code was
ported and changed, and the file says so at the top; **ideas** means only the
approach was taken, with no code copied. Crate dependencies and their
licences are listed separately in [THIRD-PARTY.md](THIRD-PARTY.md).

## Adapted code

### termimg

Rust image-to-terminal renderer (chafa-style symbol matching), by JojessF.
Licence: **TODO: confirm (see termimg's LICENSE / Cargo.toml)**.

| Our file | From |
|---|---|
| `crates/jgreet-render/src/color.rs` | `src/color.rs`: sRGB/Oklab conversion, distances |
| `crates/jgreet-render/src/palette.rs` | `Palette256` and its "stable" 240-colour palette |
| `crates/jgreet-render/src/symbols.rs` | `src/symbols.rs`: glyph masks for blocks and braille |
| `crates/jgreet-render/src/matcher.rs` | `src/render.rs`: per-cell glyph and colour matching |

### gayncmpcpp

Rust port of ncmpcpp, by JojessF; the visualiser code lives in
`rust/vendor/fifo`. ncmpcpp itself is GPL-2.0-or-later.
Licence: **TODO: confirm (see gayncmpcpp's COPYING / Cargo.toml)**.

| Our file | From |
|---|---|
| `crates/jgreet-anim/src/life/grid.rs` | `rust/vendor/fifo/src/life.rs`: Game of Life grid (RNG passed in, empty-safe) |
| `crates/jgreet-anim/src/life/mod.rs` | colouring and trails after `draw_life` |
| `crates/jgreet-anim/src/plasma.rs` | sum-of-sines plasma after `draw_plasma` |
| `crates/jgreet-anim/src/rng.rs` | xorshift64* generator from `life.rs` |
| `crates/jgreet-render/src/color.rs` (`hsv`) | HSV to RGB from `vis.rs` |

## Ideas only (no code copied)

| Project | Licence | What we took |
|---|---|---|
| [greetd](https://sr.ht/~kennylevinsen/greetd/) | GPL-3.0 | the IPC protocol (via the `greetd_ipc` crate's types; framing is our own) |
| [tuigreet](https://github.com/apognu/tuigreet) | GPL-3.0 | greetd conversation flow, X session wrapping with startx, remembering users |
| disgreet | Apache-2.0 | small core/UI split, previous-user cache, cage + alacritty deployment |
| [cbonsai](https://gitlab.com/jallbrit/cbonsai) | GPL-3.0 | the idea of a bonsai that grows branch by branch (`bonsai.rs` is our own) |
| Doom PSX fire | (algorithm) | the heat-spread fire effect, as described by Fabien Sanglard; colour ramp and tuning are our own (`fire.rs`) |

## Assets

- `gif/`: GIFs supplied by the project owner for the gif panes.
