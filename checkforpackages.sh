#!/bin/sh
# Which packages does this machine need for jojessgreet? Read-only: installs
# nothing, prints an `apt install` line per display path for what's missing.
#
#   ./checkforpackages.sh          # all paths
#   ./checkforpackages.sh x11      # just one: tty | x11 | wayland
#
# The lists mirror docs/PACKAGES.md; keep them in sync. On systems without
# dpkg it checks for the programs instead of the package names.
set -u

only=${1:-all}
case "$only" in
    all | tty | x11 | wayland) ;;
    -h | --help) sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "usage: ${0##*/} [tty|x11|wayland]" >&2; exit 2 ;;
esac

if [ -t 1 ]; then
    OK=$(printf '\033[32m'); NO=$(printf '\033[31m'); MAYBE=$(printf '\033[33m')
    DIM=$(printf '\033[2m'); B=$(printf '\033[1m'); R=$(printf '\033[0m')
else
    OK=; NO=; MAYBE=; DIM=; B=; R=
fi

have_dpkg=; command -v dpkg-query >/dev/null 2>&1 && have_dpkg=1

# installed PKG PROGRAM: true if the package (or, without dpkg, the program)
# is there.
installed() {
    if [ -n "$have_dpkg" ]; then
        dpkg-query -W -f='${Status}' "$1" 2>/dev/null | grep -q 'install ok installed'
    else
        [ -n "$2" ] && command -v "$2" >/dev/null 2>&1
    fi
}

# GPU vendors on the DRM devices, for the X driver hint.
vendors=$(cat /sys/class/drm/card*/device/vendor 2>/dev/null | sort -u | tr '\n' ' ')
gpu_driver=
case "$vendors" in
    *0x1002*) gpu_driver="xserver-xorg-video-amdgpu" ;;   # AMD
esac

missing_required=0
want=
# check LEVEL PKG PROGRAM WHY
#   LEVEL: required | recommended | maybe | optional
check() {
    level=$1 pkg=$2 prog=$3 why=$4
    if installed "$pkg" "$prog"; then
        printf '  %s✔%s %-28s %s%s%s\n' "$OK" "$R" "$pkg" "$DIM" "$why" "$R"
        return
    fi
    case "$level" in
        required) mark="${NO}✘${R}"; missing_required=$((missing_required + 1)); want="$want $pkg" ;;
        recommended) mark="${MAYBE}◦${R}"; want="$want $pkg" ;;
        *) mark="${DIM}·${R}" ;;
    esac
    printf '  %s %-28s %s (%s)\n' "$mark" "$pkg" "$why" "$level"
}

# section NAME: header, reset the per-section install list.
section() { printf '\n%s%s%s\n' "$B" "$1" "$R"; want=; }

# suggest: print the apt line for this section's missing required+recommended.
suggest() {
    if [ -n "$want" ]; then
        printf '  %s→ sudo apt install%s%s\n' "$B" "$want" "$R"
    else
        printf '  %s→ nothing to install%s\n' "$OK" "$R"
    fi
}

echo "${B}jojessgreet package check${R}  ${DIM}(✔ installed, ✘ missing required, ◦ missing recommended, · optional)${R}"
[ -n "$have_dpkg" ] || echo "${MAYBE}no dpkg: checking for programs instead; package names are Debian's${R}"

section "All paths / TTY"
check required greetd greetd "runs the greeter (PAM, sessions, VTs)"
check recommended kbd setfont "console fonts, openvt/chvt for the test scripts"
check recommended console-setup setupcon "VGA8x8 console font: a 240x67 grid at 1080p"
suggest
all_want=$want

if [ "$only" = all ] || [ "$only" = x11 ]; then
    section "X11 (jojessgreet-x11: mirrored to every monitor)"
    check required xserver-xorg-core Xorg "the X server"
    if [ -n "$gpu_driver" ]; then
        check required "$gpu_driver" "" "X driver for your GPU"
    else
        printf '  %s· no AMD GPU seen: X uses its built-in modesetting driver%s\n' "$DIM" "$R"
    fi
    check required xinit xinit "starts the greeter's X server"
    check required x11-xserver-utils xrandr "xrandr: monitor layout/mirroring"
    check required i3-wm i3 "kiosk window manager"
    check required alacritty alacritty "the terminal the greeter runs in"
    check recommended fonts-dejavu-core "" "monospace font for alacritty"
    check maybe xserver-xorg-legacy Xorg.wrap "only if rootless X fails for the greeter user"
    check optional picom picom "compositor, only if animations tear"
    suggest
    all_want="$all_want$want"
fi

if [ "$only" = all ] || [ "$only" = wayland ]; then
    section "Wayland / XWayland (jojessgreet-cage: one monitor)"
    check required cage cage "kiosk compositor"
    check required alacritty alacritty "the terminal the greeter runs in"
    check required xwayland Xwayland "Debian's cage needs it; also the XWayland path"
    check recommended wlr-randr wlr-randr "keep one chosen monitor (cage can't pick)"
    check recommended fonts-dejavu-core "" "monospace font for alacritty"
    suggest
    all_want="$all_want$want"
fi

if [ "$only" = all ]; then
    section "Building and testing (optional)"
    if command -v cargo >/dev/null 2>&1; then
        printf '  %s✔%s %-28s %s%s%s\n' "$OK" "$R" "cargo" "$DIM" "$(cargo --version 2>/dev/null)" "$R"
    else
        printf '  %s◦%s %-28s %s\n' "$MAYBE" "$R" "cargo" "needed to build: install Rust with rustup (as yourself)"
    fi
    check optional sudo sudo "the test scripts use it"
    check optional util-linux script "script(1), for smoke tests"
fi

# One line for everything, without repeats.
if [ "$only" = all ]; then
    uniq=$(printf '%s\n' $all_want | awk 'NF && !seen[$0]++' | tr '\n' ' ')
    printf '\n%sEverything missing (required + recommended):%s\n' "$B" "$R"
    if [ -n "$uniq" ]; then echo "  sudo apt install $uniq"; else echo "  ${OK}nothing${R}"; fi
fi
if [ "$missing_required" -gt 0 ]; then
    printf '\n%s%d required package(s) missing for the paths checked.%s\n' "$NO" "$missing_required" "$R"
    exit 1
fi
