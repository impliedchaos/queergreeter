#!/bin/sh
# X11: a fresh X server on a spare VT running contrib/x11-session.sh (monitors
# from [display] in the config, kiosk i3, alacritty + greeter). Runs as root
# for the test; under greetd it would be _greetd via logind.
#   scripts/testx11.sh            # VT 3
#   JGREET_VT=4 scripts/testx11.sh
. "$(dirname "$0")/lib.sh"

build
cfg=$(make_config x11-root)
log=/tmp/jgreet-x11-root.log
vt=${JGREET_VT:-3}

# First free X display number from :2 up, so we never touch your :0.
d=2
while [ -e "/tmp/.X11-unix/X$d" ] || [ -e "/tmp/.X$d-lock" ]; do d=$((d + 1)); done

# Same pointer handling as contrib/jojessgreet-x11 ([display] hide_pointer).
extra=$("$BIN" --config "$cfg" --xorg-args 2>/dev/null) || extra=

run_on_vt "$vt" env -u DISPLAY -u WAYLAND_DISPLAY \
    JGREET_BIN="$BIN" JGREET_CONFIG="$cfg" JGREET_ARGS=--mock \
    sh -c "exec xinit '$ROOT/contrib/x11-session.sh' -- :$d vt$vt -keeptty $extra > '$log' 2>&1" || true
show_log "$log"
say "X server log: /var/log/Xorg.$d.log"
