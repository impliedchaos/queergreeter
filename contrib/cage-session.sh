#!/bin/sh
# The client cage runs for the Wayland / XWayland paths: keep one monitor on
# (cage can't mirror), then alacritty + greeter.
#
#   JGREET_BIN       greeter binary   (default /opt/jojessgreet/bin/jojessgreet)
#   JGREET_CONFIG    config file      (default /etc/jojessgreet/config.toml)
#   JGREET_ARGS      extra greeter arguments, e.g. --mock
#   JGREET_OUTPUT    monitor to keep, by KERNEL name (default DP-3, which
#                    xrandr calls DisplayPort-2). Needs wlr-randr.
#   JGREET_MODE      its mode (default 1920x1080)
#   JGREET_SPAN=1    don't pick: stay stretched across every monitor
#   JGREET_XWAYLAND=1  run alacritty as an X11 client through Xwayland
set -u

HERE=$(dirname "$(readlink -f "$0")")
JGREET_BIN=${JGREET_BIN:-/opt/jojessgreet/bin/jojessgreet}
JGREET_CONFIG=${JGREET_CONFIG:-/etc/jojessgreet/config.toml}
JGREET_ARGS=${JGREET_ARGS:-}
out=${JGREET_OUTPUT:-DP-3}
mode=${JGREET_MODE:-1920x1080}

# Every output except ours off, ours on at our mode.
pick() {
    for o in $(wlr-randr | awk '/^[^ ]/ {print $1}'); do
        [ "$o" = "$out" ] || wlr-randr --output "$o" --off
    done
    wlr-randr --output "$out" --on --mode "$mode" --pos 0,0
}

# True if any monitor other than ours is switched on.
stray() {
    wlr-randr | awk -v want="$out" '/^[^ ]/ { name = $1 } /Enabled: yes/ && name != want { s = 1 } END { exit !s }'
}

if [ -z "${JGREET_SPAN:-}" ] && command -v wlr-randr >/dev/null 2>&1; then
    pick || echo "jojessgreet: wlr-randr could not set $out; keeping cage's layout" >&2
    # cage switches on every newly connected monitor (e.g. one changing
    # inputs): re-pick when that happens; stops once cage is gone.
    ( while sleep 2 && wlr-randr >/dev/null 2>&1; do stray && pick >/dev/null 2>&1; done ) &
fi

# Without WAYLAND_DISPLAY alacritty falls back to X11, i.e. Xwayland.
[ -n "${JGREET_XWAYLAND:-}" ] && unset WAYLAND_DISPLAY
# shellcheck disable=SC2086  # JGREET_ARGS is a list of words
exec alacritty --config-file "$HERE/alacritty.toml" -e "$JGREET_BIN" --config "$JGREET_CONFIG" $JGREET_ARGS
