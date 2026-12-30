#!/usr/bin/env bash
# Install Godot on an x86-64 Linux build machine as $RUNNER_TEMP/godot.
# With --templates, also install what it needs to export the game.
set -euo pipefail

version=4.8
release="${version}-stable"
editor_sha512=3b56f9fe8f0ea24c9af9ed820d6f7897664aef4aa0fba5fa8cfc2ed6022782bba1a7a1ca69b940e680b0e942b3e154c651db1609c9eb9c96f31f2fad8352193b
templates_sha512=1a9f118018565249d83751c9278940b08c1c00bf5c02951a55741a122cefed497fe7178832ec3818b3887f7adab03b0e4f07b0526080325292d2a08679f7e307
downloads="https://github.com/godotengine/godot/releases/download/${release}"

cd "$RUNNER_TEMP"
curl -fsSL --retry 3 -o godot.zip "${downloads}/Godot_v${release}_linux.x86_64.zip"
echo "${editor_sha512}  godot.zip" | sha512sum --check
unzip -q godot.zip
mv "Godot_v${release}_linux.x86_64" godot
rm godot.zip

if [ "${1:-}" = --templates ]; then
  curl -fsSL --retry 3 -o templates.zip "${downloads}/Godot_v${release}_export_templates.tpz"
  echo "${templates_sha512}  templates.zip" | sha512sum --check
  folder="$HOME/.local/share/godot/export_templates/${version}.stable"
  mkdir -p "$folder"
  unzip -q -j templates.zip templates/version.txt templates/icudt_godot.dat templates/macos.zip \
    'templates/android_*.apk' 'templates/linux_release*' 'templates/windows_release*' -d "$folder"
  rm templates.zip
fi
