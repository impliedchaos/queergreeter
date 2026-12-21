# Packages

Debian package names, per display path. **Required** means that path won't
work without it; **recommended** means it's what we test with or it fixes a
known rough edge. Keep this in step with `install.sh`, `checkforpackages.sh` and
`scripts/test*.sh`. Run `./checkforpackages.sh [tty|x11|wayland]` to see what
a machine is missing.

## All paths (and TTY)

| Package | Why | |
|---|---|---|
| `greetd` | runs the greeter: PAM, logind sessions, VT ownership | required |
| `kbd` | `openvt`/`chvt` (test scripts), `setfont` (console font) | recommended |
| `console-setup` | console fonts, e.g. `VGA8x8` for a big 240×67 grid | recommended |

The TTY path needs nothing else: jojessgreet runs straight on greetd's VT
with 16 colours and block glyphs.

Building from source: a Rust toolchain via `rustup` (stable); not a Debian
package dependency of the installed greeter.

## X11

| Package | Why | |
|---|---|---|
| `xserver-xorg-core` | the X server | required |
| `xserver-xorg-video-amdgpu` | GPU driver (AMD; others: the built-in `modesetting`) | required on AMD |
| `xinit` | `xinit` starts the greeter's X server + `x11-session.sh` | required |
| `x11-xserver-utils` | `xrandr`: monitor layout and mirroring | required |
| `i3-wm` | kiosk window manager (fullscreen, no bindings) | required |
| `alacritty` | terminal the greeter runs in | required |
| `fonts-dejavu-core` | a monospace font for alacritty | recommended |
| `xserver-xorg-legacy` | `Xorg.wrap`, if rootless X via logind doesn't work for `_greetd` | maybe |
| `picom` | compositor; only if animations tear | optional |

Mirroring to every display works here (`xrandr --same-as`), from
`[display]` in the config.

## Wayland (cage)

| Package | Why | |
|---|---|---|
| `cage` | kiosk compositor | required |
| `alacritty` | terminal the greeter runs in | required |
| `xwayland` | Debian's cage won't start without it; also the XWayland path | required |
| `wlr-randr` | pick one monitor (cage only does "last" or "span all") | recommended |
| `fonts-dejavu-core` | a monospace font for alacritty | recommended |

No mirroring here: cage can't do it. Use the X11 path for mirrored displays.

## XWayland

Same as Wayland: alacritty runs as an X11 client inside cage (with
`WAYLAND_DISPLAY` unset), hosted by Xwayland.

## Testing only

| Package | Why |
|---|---|
| `util-linux` | `script` (fake terminal for smoke tests) |
| `sudo` | test scripts use it for `openvt`, `chvt`, X and cage |

## Not used (on purpose)

- `weston`: extra compositor dependency (decided 2026-12-20).
- `kitty`: avoided for political/ideological reasons.
- `seatd`: under greetd, logind provides the seat; the test scripts use
  libseat's built-in backend instead.
