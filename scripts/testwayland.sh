#!/bin/sh
# Wayland: cage (kiosk compositor) + contrib/cage-session.sh (alacritty +
# greeter) on a spare VT, the same client the installed greeter uses.
#   scripts/testwayland.sh              # alacritty as a native Wayland app
#   scripts/testwayland.sh --xwayland   # alacritty as an X11 app via Xwayland
# Knobs:
#   JGREET_VT          VT (default 4)
#   JGREET_OUTPUT      monitor to keep, by KERNEL name (default DP-3, which
#                      xrandr calls DisplayPort-2). Needs wlr-randr.
#   JGREET_MODE        its mode (default 1920x1080)
#   JGREET_SPAN=1      stretch across every monitor instead (off by default)
#   JGREET_DRM_DEVICE  default /dev/dri/card0
# Font size etc.: contrib/alacritty.toml. cage can't mirror. Runs as root for
# the test (cage's builtin seat backend needs it); under greetd, logind
# provides the seat.
. "$(dirname "$0")/lib.sh"

xwayland=
log=/tmp/jgreet-wayland-root.log
case "${1:-}" in
    --xwayland) xwayland=1; log=/tmp/jgreet-xwayland-root.log ;;
    "") ;;
    *) die "usage: ${0##*/} [--xwayland]" ;;
esac

build
cfg=$(make_config wayland-root)
command -v wlr-randr >/dev/null 2>&1 ||
    say "wlr-randr not installed: cage will stay stretched across every monitor"

say "killing any stale cage from an earlier run"
sudo pkill -x cage 2>/dev/null || true

run_on_vt "${JGREET_VT:-4}" env -u DISPLAY -u WAYLAND_DISPLAY \
    XDG_RUNTIME_DIR=/tmp/jgreet-xdg LIBSEAT_BACKEND=builtin \
    WLR_BACKENDS=drm,libinput WLR_DRM_DEVICES="${JGREET_DRM_DEVICE:-/dev/dri/card0}" \
    JGREET_BIN="$BIN" JGREET_CONFIG="$cfg" JGREET_ARGS=--mock \
    JGREET_OUTPUT="${JGREET_OUTPUT:-DP-3}" JGREET_MODE="${JGREET_MODE:-1920x1080}" \
    JGREET_SPAN="${JGREET_SPAN:-}" JGREET_XWAYLAND="$xwayland" \
    sh -c "mkdir -p -m 700 \"\$XDG_RUNTIME_DIR\" && exec cage -D -s -m extend -- '$ROOT/contrib/cage-session.sh' > '$log' 2>&1" || true
show_log "$log"
if [ -n "$xwayland" ]; then
    if grep -qi 'Starting Xwayland' "$log"; then say "Xwayland was started"; else say "no sign of Xwayland in the log"; fi
fi
