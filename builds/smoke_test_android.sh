#!/usr/bin/env bash
# Start the game on a fresh Android emulator and check that its Rust library runs
# and that the simulation gives the same checksum as on every other system.
# Usage: builds/smoke_test_android.sh dist/android-x86_64/Slagfall.apk
# Needs ANDROID_HOME, and a computer that can run x86-64 emulators.
set -euo pipefail

apk="$1"
image="system-images;android-35;google_apis;x86_64"
checksum="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["checksum"])' \
  "$(dirname "$0")/../crates/sim/tests/platform_check.json")"
package=io.github.nbbshaw.slagfall
tools="$ANDROID_HOME/cmdline-tools/latest/bin"
adb="$ANDROID_HOME/platform-tools/adb"

(yes || true) | "$tools/sdkmanager" --install emulator "$image" > /dev/null
echo no | "$tools/avdmanager" create avd --force --name slagfall --package "$image" --device pixel_6
"$ANDROID_HOME/emulator/emulator" -avd slagfall -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect > emulator.log 2>&1 &
trap '"$adb" emu kill > /dev/null 2>&1 || true' EXIT

timeout 300 "$adb" wait-for-device shell 'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 2; done'
timeout 120 "$adb" install "$apk"
"$adb" logcat -c
"$adb" shell monkey -p "$package" -c android.intent.category.LAUNCHER 1

for _ in $(seq 60); do
  if "$adb" logcat -d | grep "SLAGFALL_READY .* android x86_64 release $checksum"; then
    sleep 10
    "$adb" exec-out screencap -p > android-screen.png
    # The game must still be running, not only have started.
    "$adb" shell pidof "$package"
    exit 0
  fi
  sleep 2
done
echo "The game never reported that its Rust library was ready with checksum $checksum."
"$adb" logcat -d | grep -iE "godot|slagfall|AndroidRuntime|DEBUG" | tail -100
exit 1
