#!/usr/bin/env bash
# Remove ASCII Saver for the current user (and restore COSMIC's screen-off
# if install changed it).
set -euo pipefail

BIN="$HOME/.local/bin/ascii-saver"
APPS="$HOME/.local/share/applications"
AUTOSTART="$HOME/.config/autostart"
CACHE="$HOME/.cache/ascii-saver"

stop() {
    local pidfile="$CACHE/$1.pid" pid
    [ -f "$pidfile" ] || return 0
    pid=$(cat "$pidfile")
    if [ -r "/proc/$pid/cmdline" ] && tr '\0' ' ' < "/proc/$pid/cmdline" | grep -q -- "ascii-saver --$1"; then
        kill "$pid" 2>/dev/null || true
        for _ in 1 2 3 4 5 6 7 8 9 10; do
            [ -e "/proc/$pid" ] || break
            sleep 0.2
        done
    fi
    rm -f "$pidfile"
}

stop daemon
stop saver

if [ -x "$BIN" ]; then
    "$BIN" --restore-screen-off
else
    echo "ascii-saver is not installed in $BIN; screen-off left as it is."
fi

rm -f "$BIN" "$APPS/ascii-saver-settings.desktop" "$AUTOSTART/ascii-saver-daemon.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" 2>/dev/null || true

echo "Removed ASCII Saver."
echo "Kept your settings in $HOME/.config/ascii-saver and the video cache in $CACHE; delete them by hand if you like."
