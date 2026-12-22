# TODO

## Install
- [x] `install.sh` (--dry-run, --keep-config, --no-build, --uninstall [--purge];
  --update-config / --with-config accepted, same as the default)
  - /opt/jojessgreet/bin: jojessgreet, jgreet-prerender, jojessgreet-x11,
    jojessgreet-cage
  - /opt/jojessgreet/share: x11-session.sh, cage-session.sh, i3-greeter.conf,
    alacritty.toml, sample.config.toml, doc/
  - /etc/jojessgreet/config.toml replaced by default with sample.config.toml
    + hosts/<hostname>.toml (`jojessgreet --merge`), linted first; a different
    old one kept as config.toml.bak-<timestamp>; --keep-config leaves it alone
  - renders ./gif/*.gif and /etc/jojessgreet/clips/*.gif (as the greeter user)
    to /var/cache/jojessgreet/clips/<name>.jgclip
  - /var/cache/jojessgreet owned by greetd's user, 0750
  - never edits /etc/greetd; prints the [default_session] lines; uninstall
    refuses while greetd still points at /opt/jojessgreet
- [x] alacritty config for the greeter (contrib/alacritty.toml; 10pt, scale
  factor pinned to 1 by x11-session.sh)
- [x] per-host overrides (hosts/<hostname>.toml)
- [x] first real install + greetd run: X11 path works (rootless Xorg as
  _greetd, login into i3), 2026-12-21
- [ ] still untested under greetd: TERM on the TTY path, cage seat via logind

## Launch modes
jojessgreet is a **greetd greeter only**: greetd is a required dependency
(it does PAM, logind sessions, VT ownership and privilege drop). No standalone
display-manager mode (decided 2026-12-20).

Display paths, all launched by greetd:
- [ ] **TTY**: `jojessgreet` directly on greetd's VT (16-colour console)
- [x] **X11**: xinit + contrib/x11-session.sh + kiosk i3 + alacritty (live
      under greetd on niwaishi)
- [ ] **XWayland**: X apps under a small Wayland compositor (e.g. cage)
- [x] greetd changeover: live on niwaishi since 2026-12-21 (jojessgreet-x11 → i3 login works)
- [x] install.sh checks greetd is installed and prints the greetd
      `[default_session]` snippet for each path instead of editing
      /etc/greetd itself

## Graphics
- [x] GIF panes via jgreet-prerender (docs/PANES.md)
- [x] `fit = contain | cover | stretch` for gif panes (+ jgreet-prerender --fit)
- [ ] still images (PNG) in jgreet-prerender
- [ ] per-pane aspect for clips on the 8x8 console font
- [x] doom fire (`anim = "fire"`)
- [x] matrix animation
- [x] bonsai animation
- [x] bonsai-sakura (after csakura), rainstorm, thunderstorm, fog, warp
- [x] `pulse`: plasma's keypress pulse as a per-pane effect (gif too)
- [ ] fog: 16-colour console maps some mid greys to cyan (renderer has no
      dark-grey background); keep greys on 0/7/8/15 in the matcher?
- [x] `gap`: pane spacing in cells; edge-to-edge 3x3 default grid
- [ ] password length hiding option (currently one dot per character)
