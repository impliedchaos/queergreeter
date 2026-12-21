# TODO

## Install
- [ ] `install.sh`: install to **/opt/jojessgreet**, config in **/etc/jojessgreet**
  - /opt/jojessgreet/bin/jojessgreet
  - /opt/jojessgreet/share/ (x11-session.sh, i3-greeter.conf, alacritty config)
  - /etc/jojessgreet/config.toml (from sample.config.toml; never overwrite an existing one)
  - /var/cache/jojessgreet owned by the greeter user (`_greetd`), 0750
  - uninstall path; never touch /etc/greetd without asking
  - requires greetd; per-path packages in docs/PACKAGES.md (keep in sync)
- [ ] alacritty config for the greeter (font size, no padding/decorations)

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
- [ ] GIF/still-image panes via an offline pre-render tool (see docs/PANES.md)
- [ ] matrix + doom fire animations for the bottom pane slots
- [ ] password length hiding option (currently one dot per character)
