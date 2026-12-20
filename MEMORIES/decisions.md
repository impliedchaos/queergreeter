# Initial decisions (2026-12-20)
- Runs in alacritty-in-cage, with fallback to the bare Linux VT.
- Graphics: unicode blocks, chafa-style (half-block / quadrant / braille). No kitty/sixel for now.
- Stack: Rust + ratatui + official greetd_ipc crate. User asked whether this is the most secure choice for a login greeter — STILL BEING EVALUATED.
- Prior art: disgreet (Apache-2.0, https://codeberg.org/dvorak/disgreet), tuigreet (GPL-3.0, https://github.com/tuigreet/tuigreet). Copying tuigreet code makes this project GPL-3.0.
- Bus agents GAYMPC, WAVFOMO, TERMIMG (rust terminal graphics projects) were asked for advice; answers PENDING.
- Pending: user hasn't answered "connect to the ulmcpbus on startup?".
- No git yet; user handles git. No Rust/Cargo project yet (design still planning).
