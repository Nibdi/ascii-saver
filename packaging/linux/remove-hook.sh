#!/bin/sh
# Installed as /usr/lib/asciiglow/remove-hook.sh. Called by the package
# pre-removal scripts with "remove" on a real removal; any other argument
# (upgrade and so on) does nothing. Best effort: always exits 0.
#
# Test overrides: HOOK_TEST_PASSWD (a passwd-format file used instead of
# getent) and HOOK_TEST_ROOT (prefix for home directories). With
# HOOK_TEST_ROOT set nothing is killed or run, and "would restore: USER"
# is printed instead.

[ "${1:-}" = "remove" ] || exit 0

BIN=/usr/bin/asciiglow

echo "If your screen-off time was not put back, run: asciiglow --restore-screen-off"

# Stop the watcher and saver of this package. A process counts only when its
# executable is /usr/bin/asciiglow and one of its arguments is exactly
# --daemon or --saver (so a copy under ~/.local/bin is left alone, and so is
# any process that merely mentions these words).
if [ -z "${HOOK_TEST_ROOT:-}" ]; then
    for dir in /proc/[0-9]*; do
        pid=${dir#/proc/}
        [ "$pid" = "$$" ] && continue
        [ "$(readlink "$dir/exe" 2>/dev/null)" = "$BIN" ] || continue
        tr '\0' '\n' < "$dir/cmdline" 2>/dev/null | grep -qx -e '--daemon' -e '--saver' || continue
        kill "$pid" 2>/dev/null || true
    done
fi

# Put the screen-off setting back for users whose only copy is this package.
if [ -n "${HOOK_TEST_PASSWD:-}" ]; then
    users=$(cat "$HOOK_TEST_PASSWD" 2>/dev/null)
else
    users=$(getent passwd 2>/dev/null)
fi
root=${HOOK_TEST_ROOT:-}

printf '%s\n' "$users" | while IFS=: read -r name _ uid _ _ home _; do
    case "$uid" in ''|*[!0-9]*) continue ;; esac
    # Any account with a saved original counts (live sessions use uid 999).
    [ "$uid" -ne 65534 ] || continue
    [ -n "$home" ] || continue
    data="$root$home/.local/share/asciiglow"
    [ -f "$data/screen_off_time.orig" ] || [ -f "$data/gnome-idle-delay.orig" ] || continue
    [ -e "$root$home/.local/bin/asciiglow" ] && continue
    if [ -n "${HOOK_TEST_ROOT:-}" ]; then
        echo "would restore: $name"
        continue
    fi
    command -v runuser >/dev/null 2>&1 || continue
    runuser -u "$name" -- env "HOME=$home" "XDG_RUNTIME_DIR=/run/user/$uid" \
        "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$uid/bus" \
        "$BIN" --restore-screen-off >/dev/null 2>&1 || true
done

exit 0
