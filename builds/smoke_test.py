#!/usr/bin/env python3
"""Start an exported game without a window. Check that its Rust library runs and that the
simulation gives the same checksum as on every other system.

    python3 builds/smoke_test.py "linux x86_64" dist/linux-x86_64/Slagfall
"""

import json
import subprocess
import sys
from pathlib import Path

expected, *command = sys.argv[1:]
reference = Path(__file__).resolve().parent.parent / "crates/sim/tests/platform_check.json"
checksum = json.loads(reference.read_text(encoding="utf-8"))["checksum"]
result = subprocess.run(
    [*command, "--headless", "--quit-after", "10"],
    stdout=subprocess.PIPE,
    stderr=subprocess.STDOUT,
    timeout=120,
)
output = result.stdout.decode(errors="replace")
print(output)
if "SCRIPT ERROR" in output:
    sys.exit("The game has a script error.")
ready = [line for line in output.splitlines() if line.startswith("SLAGFALL_READY ")]
if result.returncode != 0:
    sys.exit(f"The game stopped with code {result.returncode}.")
if len(ready) != 1 or not ready[0].endswith(f" {expected} release {checksum}"):
    sys.exit(f"Expected one SLAGFALL_READY line for {expected} with checksum {checksum}, found {ready}.")
