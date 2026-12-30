#!/usr/bin/env bash
# Import the game's files into Godot. If Godot crashes on GitHub, show where, then fail.
# Godot 4.8 can corrupt its memory when it imports several text tables at once, so the project imports with one thread:
# https://github.com/godotengine/godot/issues/125712
# Usage: builds/import_game.sh <godot program>
set -euo pipefail

godot="$(realpath "$(command -v "$1")")"
cd "$(dirname "$0")/.."

if [ -n "${GITHUB_ACTIONS:-}" ]; then
  sudo sysctl -q -w kernel.core_pattern=/tmp/godot-core
  ulimit -c unlimited
fi

code=0
"$godot" --headless --path game --import || code=$?
if [ "$code" != 0 ] && [ -s /tmp/godot-core ] && [ -n "${GITHUB_ACTIONS:-}" ]; then
  echo "::group::Where Godot crashed"
  command -v gdb > /dev/null || { sudo apt-get update && sudo apt-get install -y gdb; } > /dev/null || true
  sudo gdb -batch -ex "info sharedlibrary" -ex "bt 40" -ex "thread apply all bt 25" "$godot" /tmp/godot-core 2>&1 | tail -600 || true
  echo "::endgroup::"
fi
exit "$code"
