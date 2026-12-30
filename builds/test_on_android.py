#!/usr/bin/env python3
"""Run a crate's Rust tests on the connected Android device or emulator.

    python3 builds/test_on_android.py slagfall-planet

Needs ANDROID_NDK_HOME, and adb on the PATH or in ADB. The tests cannot read files from the repository.
"""

import os
import subprocess
import sys

from build_library import ROOT, android_environment

TRIPLES = {"x86_64": "x86_64-linux-android", "aarch64": "aarch64-linux-android"}


def run_on_device(adb: str, program: str, arguments: list[str]) -> int:
    """Cargo calls this script again for each test program."""
    remote = "/data/local/tmp/" + os.path.basename(program)
    subprocess.run([adb, "push", program, remote], check=True, stdout=subprocess.DEVNULL)
    code = subprocess.run([adb, "shell", f"chmod 755 {remote} && {remote}", *arguments]).returncode
    subprocess.run([adb, "shell", "rm", remote], check=True)
    return code


def main() -> int:
    adb = os.environ.get("ADB", "adb")
    if sys.argv[1] == "--run":
        return run_on_device(adb, sys.argv[2], sys.argv[3:])
    machine = subprocess.run([adb, "shell", "uname", "-m"], check=True, capture_output=True, text=True)
    triple = TRIPLES[machine.stdout.strip()]
    subprocess.run(["rustup", "target", "add", triple], cwd=ROOT, check=True)
    environment = os.environ | android_environment(triple)
    environment[f"CARGO_TARGET_{triple.upper().replace('-', '_')}_RUNNER"] = f"{sys.executable} {os.path.abspath(__file__)} --run"
    packages = [argument for name in sys.argv[1:] for argument in ("-p", name)]
    # Documentation tests cannot run on another device.
    command = ["cargo", "test", "--release", "--locked", "--lib", "--tests", "--target", triple, *packages]
    return subprocess.run(command, cwd=ROOT, env=environment).returncode


if __name__ == "__main__":
    sys.exit(main())
