#!/bin/sh
# Preview a GIF (or .jgclip) the way a jojessgreet pane will draw it.
#   ./gif-prerender.sh gif/jojessaria.gif
#   ./gif-prerender.sh jojessaria                 # = gif/jojessaria.gif
#   ./gif-prerender.sh cat.gif --profile console --glyphs console --size 60x16
# Extra options go straight to jgreet-prerender (see --help). Builds it first
# if needed. Writes nothing.
set -eu
ROOT=$(cd "$(dirname "$0")" && pwd)
BIN="$ROOT/target/release/jgreet-prerender"

[ $# -ge 1 ] || { sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
file=$1; shift
# A bare name means gif/<name>.gif.
if [ ! -e "$file" ] && [ -e "$ROOT/gif/$file.gif" ]; then file="$ROOT/gif/$file.gif"; fi
[ -e "$file" ] || { echo "gif-prerender.sh: no such file: $file" >&2; exit 1; }

if [ ! -x "$BIN" ] || [ -n "$(find "$ROOT/crates" -newer "$BIN" -name '*.rs' -print -quit)" ]; then
    echo "gif-prerender.sh: building jgreet-prerender" >&2
    (cd "$ROOT" && cargo build --release -q -p jgreet-prerender)
fi
exec "$BIN" --preview "$file" "$@"
