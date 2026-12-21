#!/bin/sh
# The X client for the greeter's own X server (run by xinit): set up the
# monitors from the [display] section of the config, then a kiosk i3 that runs
# the greeter in alacritty, fullscreen, and quits X when it exits.
#
#   JGREET_BIN     greeter binary   (default /usr/local/bin/jojessgreet)
#   JGREET_CONFIG  config file      (default /etc/jojessgreet/config.toml)
#   JGREET_ARGS    extra greeter arguments, e.g. --mock
#   JGREET_CMD     full command to run instead of alacritty + greeter
set -u

JGREET_BIN=${JGREET_BIN:-/usr/local/bin/jojessgreet}
JGREET_CONFIG=${JGREET_CONFIG:-/etc/jojessgreet/config.toml}
JGREET_ARGS=${JGREET_ARGS:-}
JGREET_CMD=${JGREET_CMD:-"alacritty -e '$JGREET_BIN' --config '$JGREET_CONFIG' $JGREET_ARGS"}
HERE=$(dirname "$(readlink -f "$0")")

# Monitors: jojessgreet prints one xrandr argument per line (names and modes
# never contain whitespace). On any failure keep X's own layout and go on.
if args=$(xrandr --query | "$JGREET_BIN" --config "$JGREET_CONFIG" --xrandr-plan); then
    # shellcheck disable=SC2086  # word splitting is the point here
    xrandr $args || echo "jojessgreet: xrandr failed; keeping current layout" >&2
else
    echo "jojessgreet: no monitor plan; keeping current layout" >&2
fi

export JGREET_CMD
exec i3 -c "$HERE/i3-greeter.conf"
