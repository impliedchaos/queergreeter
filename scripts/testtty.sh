#!/bin/sh
# Bare Linux console: the greeter straight on a VT, 16 colours, block glyphs.
# Runs as you; only openvt/chvt need sudo.
#   scripts/testtty.sh            # VT 5
#   JGREET_VT=6 scripts/testtty.sh
. "$(dirname "$0")/lib.sh"

build
cfg=$(make_config tty)
run_on_vt "${JGREET_VT:-5}" sudo -u "$(id -un)" env TERM=linux "$BIN" --mock --config "$cfg"
