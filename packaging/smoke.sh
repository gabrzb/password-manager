#!/usr/bin/env bash
# Usage: packaging/smoke.sh <command...>
# Starts the app, fails if it exits within 15 seconds, then stops it and its children.
# Only the command itself is watched: write `xvfb-run packaging/smoke.sh app`, not the reverse.
set -euo pipefail
[ $# -gt 0 ] || { echo "usage: packaging/smoke.sh <command...>" >&2; exit 2; }

# Job control gives the app its own process group, so that its children stop with it.
set -m
"$@" </dev/null &
app=$!
set +m

stop() {
    kill -- "-$app" 2>/dev/null || return 0
    for _ in 1 2 3 4 5; do
        sleep 1
        kill -0 -- "-$app" 2>/dev/null || return 0
    done
    kill -9 -- "-$app" 2>/dev/null || true
}
trap stop EXIT

for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
    sleep 1
    if ! kill -0 "$app" 2>/dev/null; then
        code=0
        wait "$app" || code=$?
        echo "FAILED: $1 exited early, with code $code" >&2
        exit 1
    fi
done
echo "OK: $1 stayed open for 15 seconds"
