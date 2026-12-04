#!/usr/bin/env bash
# uninstall.sh must stop only the process its pid file names, and only if
# that process is still the right asciiglow mode. Run: tests/stop_by_pid.sh
set -u
cd "$(dirname "$0")/.."
fake_home=$(mktemp -d)
mkdir -p "$fake_home/.cache/asciiglow"
fail=0

(exec -a '/x/asciiglow --settings' sleep 30) & decoy=$!
sleep 0.3
echo "$decoy" > "$fake_home/.cache/asciiglow/daemon.pid"
HOME=$fake_home ./uninstall.sh > /dev/null 2>&1
sleep 0.3
if [ -e "/proc/$decoy" ]; then echo "ok: settings window left alone"; kill "$decoy"; else echo "FAIL: killed a settings window"; fail=1; fi

(exec -a '/x/asciiglow --daemon' sleep 30) & daemon=$!
sleep 0.3
echo "$daemon" > "$fake_home/.cache/asciiglow/daemon.pid"
HOME=$fake_home ./uninstall.sh > /dev/null 2>&1
sleep 0.3
if [ -e "/proc/$daemon" ]; then echo "FAIL: daemon not stopped"; kill "$daemon"; fail=1; else echo "ok: daemon stopped"; fi

rm -rf "$fake_home"
exit $fail
