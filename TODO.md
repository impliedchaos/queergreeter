# TODO

## Install
- [x] `install.sh` (--dry-run, --with-config, --no-build, --uninstall [--purge])
  - /opt/jojessgreet/bin: jojessgreet, jojessgreet-x11, jojessgreet-cage
  - /opt/jojessgreet/share: x11-session.sh, cage-session.sh, i3-greeter.conf,
    alacritty.toml, sample.config.toml, doc/
  - /etc/jojessgreet/config.toml only with --with-config, never overwritten
  - /var/cache/jojessgreet owned by greetd's user, 0750
  - never edits /etc/greetd; prints the [default_session] lines; uninstall
    refuses while greetd still points at /opt/jojessgreet
- [x] alacritty config for the greeter (contrib/alacritty.toml)
- [ ] first real install + greetd run (check TERM on the TTY path, rootless
  Xorg as _greetd, cage seat via logind)

## Launch modes
jojessgreet is a **greetd greeter only**: greetd is a required dependency
(it does PAM, logind sessions, VT ownership and privilege drop). No standalone
display-manager mode (decided 2026-12-20).

Display paths, all launched by greetd:
- [ ] **TTY**: `jojessgreet` directly on greetd's VT (16-colour console)
- [ ] **X11**: xinit + contrib/x11-session.sh + kiosk i3 + alacritty (tested)
- [ ] **XWayland**: X apps under a small Wayland compositor (e.g. cage)
- [ ] greetd changeover is ON HOLD until JojessF says go (GREET.N, 2026-12-20)
- [ ] install.sh checks greetd is installed and prints the greetd
      `[default_session]` snippet for each path instead of editing
      /etc/greetd itself

## Graphics
- [x] GIF panes via jgreet-prerender (docs/PANES.md)
- [ ] still images (PNG) in jgreet-prerender
- [ ] per-pane aspect for clips on the 8x8 console font
- [x] doom fire (`anim = "fire"`)
- [x] matrix animation
- [ ] password length hiding option (currently one dot per character)
