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
    local pid crashes
    adb logcat -b crash -c
    adb shell am start -W -n "$app/dev.rune.RuneActivity"
    pid=$(adb shell pidof "$app") || fail "$app did not start"
    sleep 15
    # Java exceptions, "Fatal signal" and tombstones all go to this log, with the app's name.
    crashes=$(adb logcat -d -b crash)
    [[ $crashes != *"$app"* ]] || fail "$app crashed"
    [ "$(adb shell pidof "$app")" = "$pid" ] || fail "$app closed or restarted within 15 seconds"
    echo "OK: $app stayed open for 15 seconds"
}

adb root
adb wait-for-device
adb install "$apk"
opens
adb shell "echo kept > $marker"
adb install -r "$apk"
[ "$(adb shell cat "$marker")" = kept ] || fail "the update lost the data of $app"
opens
