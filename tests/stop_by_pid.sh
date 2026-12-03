#!/usr/bin/env bash
# uninstall.sh must stop only the process its pid file names, and only if
# that process is still the right ascii-saver mode. Run: tests/stop_by_pid.sh
set -u
cd "$(dirname "$0")/.."
fake_home=$(mktemp -d)
mkdir -p "$fake_home/.cache/ascii-saver"
fail=0

(exec -a '/x/ascii-saver --settings' sleep 30) & decoy=$!
sleep 0.3
echo "$decoy" > "$fake_home/.cache/ascii-saver/daemon.pid"
HOME=$fake_home ./uninstall.sh > /dev/null 2>&1
sleep 0.3
if [ -e "/proc/$decoy" ]; then echo "ok: settings window left alone"; kill "$decoy"; else echo "FAIL: killed a settings window"; fail=1; fi

(exec -a '/x/ascii-saver --daemon' sleep 30) & daemon=$!
sleep 0.3
echo "$daemon" > "$fake_home/.cache/ascii-saver/daemon.pid"
HOME=$fake_home ./uninstall.sh > /dev/null 2>&1
sleep 0.3
if [ -e "/proc/$daemon" ]; then echo "FAIL: daemon not stopped"; kill "$daemon"; fail=1; else echo "ok: daemon stopped"; fi

rm -rf "$fake_home"
exit $fail
