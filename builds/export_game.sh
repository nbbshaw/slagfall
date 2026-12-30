#!/usr/bin/env bash
# Export the game into dist/, then put one file per platform in dist/downloads/.
# Usage: builds/export_game.sh <godot program> <platform>...
# The Rust libraries must already be in game/bin. See builds/README.md.
set -euo pipefail

godot="$(realpath "$(command -v "$1")")"
shift
cd "$(dirname "$0")/.."
mkdir -p dist/downloads

# Without this list, Godot 4.8 aborts at the end of its first import when a library has classes.
mkdir -p game/.godot
echo "res://slagfall.gdextension" > game/.godot/extension_list.cfg

# A build says which commit it is from, in play logs and in the phone's app details.
# Only this copy of the files changes. Builds outside GitHub keep the version as it is.
if [ -n "${GITHUB_SHA:-}" ]; then
  version="0.0.0-${GITHUB_SHA:0:7}"
  sed -i "s|^version/name=.*|version/name=\"$version\"|" game/export_presets.cfg
  sed -i "s|^config/version=.*|config/version=\"$version\"|" game/project.godot
  grep -q "^config/version=\"$version\"$" game/project.godot
  # Windows and Mac allow only numbers, and would otherwise fall back to 1.0.0.
  for option in file_version product_version short_version version; do
    sed -i "/^\[preset\..*\.options\]$/a application/$option=\"0.0.0\"" game/export_presets.cfg
  done
fi

"$godot" --headless --path game --import

export_preset() { # preset, file
  echo "::group::$1"
  rm -rf "dist/$(dirname "$2")"
  mkdir -p "dist/$(dirname "$2")"
  "$godot" --headless --path game --export-release "$1" "../dist/$2" 2>&1 | tee dist/export.log
  # Godot reports some failures, such as failed signing, only as a warning.
  if [ ! -s "dist/$2" ] || grep -q "completed with warnings" dist/export.log; then
    echo "The $1 export is not clean."
    exit 1
  fi
  echo "::endgroup::"
}

for name in "$@"; do
  download="dist/downloads/Slagfall-$name"
  rm -f "$download".*
  case "$name" in
    windows-x86_64) export_preset "Windows x86_64" "$name/Slagfall.exe" ;;
    windows-arm64) export_preset "Windows ARM" "$name/Slagfall.exe" ;;
    linux-x86_64) export_preset "Linux x86_64" "$name/Slagfall" ;;
    linux-arm64) export_preset "Linux ARM" "$name/Slagfall" ;;
    macos) export_preset "Mac" "$name/Slagfall.zip" ;;
    android-arm64) export_preset "Android" "$name/Slagfall.apk" ;;
    android-x86_64) export_preset "Android emulator" "$name/Slagfall.apk" ;;
    *) echo "Unknown platform $name" && exit 1 ;;
  esac
  case "$name" in
    windows-*) (cd "dist/$name" && zip -qr "../downloads/Slagfall-$name.zip" .) ;;
    linux-*) tar -czf "$download.tar.gz" -C "dist/$name" . ;;
    macos) cp dist/macos/Slagfall.zip "$download.zip" ;;
    android-*) cp "dist/$name/Slagfall.apk" "$download.apk" ;;
  esac
done
ls -l dist/downloads
