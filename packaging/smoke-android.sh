#!/usr/bin/env bash
# Usage: packaging/smoke-android.sh <apk>
# Opens the app for 15 seconds, updates it in place and opens it again with its data intact.
# Needs one emulator with root: a release APK is not debuggable, so `run-as` cannot see its data.
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: packaging/smoke-android.sh <apk>" >&2; exit 2; }
apk=$1
app=app.keepo
marker=/data/data/$app/files/smoke

fail() {
    adb logcat -d -t 300 -b main,system,crash >&2 || true
    echo "FAILED: $*" >&2
    exit 1
}

opens() {
    local pid crashes log errors
    adb logcat -b crash -c
    adb shell am start -W -n "$app/dev.rune.RuneActivity"
    pid=$(adb shell pidof "$app") || fail "$app did not start"
    sleep 15
    # Java exceptions, "Fatal signal" and tombstones all go to this log, with the app's name.
    crashes=$(adb logcat -d -b crash)
    [[ $crashes != *"$app"* ]] || fail "$app crashed"
    # Rune catches panics and render failures: the process lives on, and only its log tells.
    # Its other messages, such as falling back to the CPU renderer, are harmless.
    log=$(adb logcat -d --pid="$pid" -s Rune)
    errors=$(grep -E 'panic: |android render failed: |failed to bind |ANativeWindow_fromSurface returned null' <<<"$log") || true
    [ -z "$errors" ] || fail "$app is open but broken: $errors"
    [ "$(adb shell pidof "$app")" = "$pid" ] || fail "$app closed or restarted within 15 seconds"
    echo "OK: $app stayed open for 15 seconds"
}

# Right after booting, the emulator can drop the connection.
for attempt in 1 2 3 4 5; do
    adb wait-for-device
    ! adb root || break
    [ "$attempt" -lt 5 ] || fail "adb could not become root"
    sleep 3
done
adb wait-for-device
# The default size can lose the first lines within 15 seconds.
adb logcat -b main -G 16M
adb install "$apk"
opens
adb shell "echo kept > $marker"
adb install -r "$apk"
[ "$(adb shell cat "$marker")" = kept ] || fail "the update lost the data of $app"
opens
