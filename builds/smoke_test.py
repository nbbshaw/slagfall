#!/usr/bin/env python3
"""Start an exported game without a window and check that its Rust library runs.

    python3 builds/smoke_test.py "linux x86_64" dist/linux-x86_64/Slagfall
"""

import subprocess
import sys

expected, *command = sys.argv[1:]
result = subprocess.run(
    [*command, "--headless", "--quit-after", "10"],
    stdout=subprocess.PIPE,
    stderr=subprocess.STDOUT,
    timeout=120,
)
output = result.stdout.decode(errors="replace")
print(output)
ready = [line for line in output.splitlines() if line.startswith("SLAGFALL_READY ")]
if result.returncode != 0:
    sys.exit(f"The game stopped with code {result.returncode}.")
if len(ready) != 1 or f" {expected} release" not in ready[0]:
    sys.exit(f"Expected one SLAGFALL_READY line for {expected}, found {ready}.")
