#!/bin/sh
# The X client for the greeter's own X server (run by xinit): set up the
# monitors, then a kiosk i3 that runs $JGREET_CMD fullscreen and exits with it.
#
#   JGREET_CMD      command to run (required), e.g.
#                   "alacritty -e /usr/local/bin/jojessgreet"
#   JGREET_PRIMARY  xrandr output name (default DisplayPort-2)
#   JGREET_MODE     wanted mode (default 1920x1080)
#   JGREET_MIRROR   1 = same picture on every display that has JGREET_MODE,
#                   0 = primary only (default 1)
#
# xrandr names differ from the kernel's: DisplayPort-2 here is DRM's DP-3.
set -u

PRIMARY=${JGREET_PRIMARY:-DisplayPort-2}
MODE=${JGREET_MODE:-1920x1080}
MIRROR=${JGREET_MIRROR:-1}
HERE=$(dirname "$(readlink -f "$0")")

query=$(xrandr --query)

# Modes offered by output $1.
modes_of() {
    printf '%s\n' "$query" | awk -v o="$1" '
        $1 == o { on = 1; next }
        /^[^ ]/ { on = 0 }
        on      { print $1 }'
}

has_mode() { modes_of "$1" | grep -qx "$2"; }

connected=$(printf '%s\n' "$query" | awk '/ connected/ { print $1 }')

# Primary missing? Use the first connected output instead.
printf '%s\n' "$connected" | grep -qx "$PRIMARY" || PRIMARY=$(printf '%s\n' "$connected" | head -n1)

if has_mode "$PRIMARY" "$MODE"; then
    set -- --output "$PRIMARY" --primary --mode "$MODE" --pos 0x0
else
    set -- --output "$PRIMARY" --primary --auto --pos 0x0
    MODE=""
fi

for o in $connected; do
    [ "$o" = "$PRIMARY" ] && continue
    if [ "$MIRROR" = 1 ] && [ -n "$MODE" ] && has_mode "$o" "$MODE"; then
        set -- "$@" --output "$o" --mode "$MODE" --same-as "$PRIMARY"
    else
        set -- "$@" --output "$o" --off
    fi
done

xrandr "$@" || echo "jojessgreet: xrandr failed; continuing with current layout" >&2

export JGREET_CMD
exec i3 -c "$HERE/i3-greeter.conf"
