#!/usr/bin/env bash
# Run every check that needs Godot, and list the ones that fail.
# Usage: tools/run_godot_checks.sh <godot program>
# Build the Rust library and import the project first. See CONTRIBUTING.md.
set -uo pipefail

godot="$(realpath "$(command -v "$1")")" || exit 1
cd "$(dirname "$0")/.." || exit 1
failed=()

for check in tools/check_scripts.gd crates/bridge/tests/check_*.gd art-source/audio/check_*.gd game/scripts/tests/*_tests.gd; do
  echo "== $check"
  case "$check" in
    game/*) path="res://${check#game/}" ;;
    *) path="../$check" ;;
  esac
  output="$("$godot" --headless --path game --script "$path" 2>&1)"
  code=$?
  echo "$output"
  # Godot skips the rest of a function after a script error, and still exits with 0.
  if [ "$code" != 0 ] || [[ "$output" == *"SCRIPT ERROR"* ]]; then
    failed+=("$check")
  fi
done

if [ "${#failed[@]}" != 0 ]; then
  printf 'Failed: %s\n' "${failed[@]}"
  exit 1
fi
echo "Every check passed."
