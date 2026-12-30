#!/usr/bin/env bash
# Start the game on a fresh Android emulator and check that its Rust library runs
# and that the simulation gives the same checksum as on every other system.
# Also run the planet tests there.
# Usage: builds/smoke_test_android.sh dist/android-x86_64/Slagfall.apk
# Needs Rust, ANDROID_HOME, ANDROID_NDK_HOME, and a computer that can run x86-64 emulators.
set -euo pipefail

apk="$1"
image="system-images;android-35;google_apis;x86_64"
checksum="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["checksum"])' \
  "$(dirname "$0")/../crates/sim/tests/platform_check.json")"
package=io.github.nbbshaw.slagfall
tools="$ANDROID_HOME/cmdline-tools/latest/bin"
adb="$ANDROID_HOME/platform-tools/adb"

# Both tools must agree on where virtual devices live. Their defaults differ on GitHub's machines.
export ANDROID_AVD_HOME="$HOME/.android/avd"
mkdir -p "$ANDROID_AVD_HOME"

(yes 2> /dev/null || true) | "$tools/sdkmanager" --install emulator "$image" > /dev/null
echo no | "$tools/avdmanager" create avd --force --name slagfall --package "$image" --device pixel_6
"$ANDROID_HOME/emulator/emulator" -avd slagfall -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect > emulator.log 2>&1 &
emulator=$!

finish() {
  code=$?
  if [ "$code" != 0 ]; then
    echo "::group::Emulator log"
    tail -100 emulator.log
    echo "::endgroup::"
  fi
  "$adb" emu kill > /dev/null 2>&1 || true
}
trap finish EXIT

# A newer build with the same key and version number must install over this one and keep the player's files.
check_update() {
  local files="/data/data/$package/files" before after
  "$adb" root
  "$adb" wait-for-device
  "$adb" shell am force-stop "$package"
  before="$("$adb" shell "cd $files && find . -type f | sort | xargs md5sum")"
  [ -n "$before" ] || { echo "The game kept no files, so this check proves nothing."; exit 1; }
  timeout 120 "$adb" install -r "$apk"
  after="$("$adb" shell "cd $files && find . -type f | sort | xargs md5sum")"
  echo "The game's files after the update, without its shader cache:"
  grep -v shader_cache <<< "$after" || true
  [ "$before" = "$after" ] || { echo "The update changed the player's files. Before it:"; echo "$before"; exit 1; }
}

SECONDS=0
until [ "$("$adb" shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ]; do
  kill -0 "$emulator" 2> /dev/null || { echo "The emulator stopped."; exit 1; }
  [ "$SECONDS" -lt 300 ] || { echo "Android did not start within 5 minutes."; exit 1; }
  sleep 2
done
echo "Android started after $SECONDS seconds."
echo "::group::Planet tests"
ADB="$adb" python3 "$(dirname "$0")/test_on_android.py" slagfall-planet
echo "::endgroup::"

timeout 120 "$adb" install "$apk"
"$adb" logcat -c
"$adb" shell monkey -p "$package" -c android.intent.category.LAUNCHER 1

for _ in $(seq 60); do
  if "$adb" logcat -d | grep "SLAGFALL_READY .* android x86_64 release $checksum"; then
    sleep 10
    "$adb" exec-out screencap -p > android-screen.png
    if "$adb" logcat -d | grep "SCRIPT ERROR"; then
      echo "The game has a script error."
      exit 1
    fi
    # The game must still be running, not only have started.
    "$adb" shell pidof "$package"
    check_update
    exit 0
  fi
  sleep 2
done
echo "The game never reported that its Rust library was ready with checksum $checksum."
echo "The game's process: $("$adb" shell pidof "$package" || echo none)"
# The first lines show whether the game opened or crashed. Other apps fill the end of the log.
"$adb" logcat -d | grep -E "godot|AndroidRuntime| F DEBUG|$package" | grep -v ApkAssets | head -150 || true
exit 1
