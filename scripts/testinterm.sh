#!/bin/sh
# Run the greeter in mock mode right here, in the current terminal.
#   scripts/testinterm.sh [--config FILE] [extra greeter args]
#   JGREET_PROFILE=console scripts/testinterm.sh   # preview the console look
. "$(dirname "$0")/lib.sh"

build
cfg=$(make_config interm)
exec "$BIN" --mock --config "$cfg" "$@"
