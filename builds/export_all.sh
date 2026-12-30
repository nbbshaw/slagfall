#!/usr/bin/env bash
# Export the game for every platform into dist/, then pack one file per platform into dist/downloads/.
# Usage: builds/export_all.sh <godot program>
# The Rust libraries must already be in game/bin. See builds/README.md.
set -euo pipefail

godot="$(realpath "$1")"
cd "$(dirname "$0")/.."
rm -rf dist
mkdir -p dist/downloads

"$godot" --headless --path game --import

export_game() { # preset, file
  echo "::group::$1"
  mkdir -p "dist/$(dirname "$2")"
  "$godot" --headless --path game --export-release "$1" "../dist/$2" 2>&1 | tee dist/export.log
  # Godot reports some failures, such as failed signing, only as a warning.
  if [ ! -s "dist/$2" ] || grep -q "completed with warnings" dist/export.log; then
    echo "The $1 export is not clean."
    exit 1
  fi
  echo "::endgroup::"
}

export_game "Windows x86_64" windows-x86_64/Slagfall.exe
export_game "Windows ARM" windows-arm64/Slagfall.exe
export_game "Linux x86_64" linux-x86_64/Slagfall
export_game "Linux ARM" linux-arm64/Slagfall
export_game "Mac" macos/Slagfall.zip
export_game "Android" android-arm64/Slagfall.apk
export_game "Android emulator" android-x86_64/Slagfall.apk

for name in windows-x86_64 windows-arm64; do
  (cd "dist/$name" && zip -qr "../downloads/Slagfall-$name.zip" .)
done
for name in linux-x86_64 linux-arm64; do
  tar -czf "dist/downloads/Slagfall-$name.tar.gz" -C "dist/$name" .
done
mv dist/macos/Slagfall.zip dist/downloads/Slagfall-macos.zip
cp dist/android-arm64/Slagfall.apk dist/downloads/Slagfall-android.apk
cp dist/android-x86_64/Slagfall.apk dist/downloads/Slagfall-android-x86_64.apk
ls -l dist/downloads
