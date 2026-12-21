#!/bin/sh
# The X client for the greeter's own X server (run by xinit): set up the
# monitors from the [display] section of the config, then a kiosk i3 that runs
# the greeter in alacritty, fullscreen, and quits X when it exits.
#
#   JGREET_BIN     greeter binary   (default /opt/jojessgreet/bin/jojessgreet)
#   JGREET_CONFIG  config file      (default /etc/jojessgreet/config.toml)
#   JGREET_ARGS    extra greeter arguments, e.g. --mock
#   JGREET_CMD     full command to run instead of alacritty + greeter
set -u

HERE=$(dirname "$(readlink -f "$0")")
JGREET_BIN=${JGREET_BIN:-/opt/jojessgreet/bin/jojessgreet}
JGREET_CONFIG=${JGREET_CONFIG:-/etc/jojessgreet/config.toml}
JGREET_ARGS=${JGREET_ARGS:-}
JGREET_CMD=${JGREET_CMD:-"alacritty --config-file '$HERE/alacritty.toml' -e '$JGREET_BIN' --config '$JGREET_CONFIG' $JGREET_ARGS"}

# Monitors: jojessgreet prints one xrandr argument per line (names and modes
# never contain whitespace). On any failure keep X's own layout and go on.
if args=$(xrandr --query | "$JGREET_BIN" --config "$JGREET_CONFIG" --xrandr-plan); then
    # shellcheck disable=SC2086  # word splitting is the point here
    xrandr $args || echo "jojessgreet: xrandr failed; keeping current layout" >&2
else
    echo "jojessgreet: no monitor plan; keeping current layout" >&2
fi

# alacritty otherwise scales its font by the primary display's pixel density
# (a 14" 1080p laptop panel makes 10pt look like ~17pt). Pin it so font.size
# in alacritty.toml means the same cell size on every machine.
export WINIT_X11_SCALE_FACTOR=${WINIT_X11_SCALE_FACTOR:-1}
export JGREET_CMD
exec i3 -c "$HERE/i3-greeter.conf"
