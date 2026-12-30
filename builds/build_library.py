#!/usr/bin/env python3
"""Build the Rust library and put it where Godot looks for it.

    python3 builds/build_library.py                       # for this computer, debug
    python3 builds/build_library.py --release android.arm64

Android needs ANDROID_NDK_HOME. Mac and iPhone libraries need a Mac.
"""

import argparse
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ANDROID_API = 24  # The oldest Android version that Godot 4.8 supports.

TARGETS = {
    "windows.x86_64": ["x86_64-pc-windows-msvc"],
    "windows.arm64": ["aarch64-pc-windows-msvc"],
    "linux.x86_64": ["x86_64-unknown-linux-gnu"],
    "linux.arm64": ["aarch64-unknown-linux-gnu"],
    "macos.universal": ["x86_64-apple-darwin", "aarch64-apple-darwin"],
    "android.arm64": ["aarch64-linux-android"],
    "android.x86_64": ["x86_64-linux-android"],
    "ios.arm64": ["aarch64-apple-ios"],
}


def this_computer() -> str:
    system = {"Windows": "windows", "Linux": "linux", "Darwin": "macos"}[platform.system()]
    if system == "macos":
        return "macos.universal"
    arm = platform.machine().lower() in ("arm64", "aarch64")
    return f"{system}.{'arm64' if arm else 'x86_64'}"


def library_name(name: str) -> str:
    if name.startswith("windows"):
        return "slagfall.dll"
    if name.startswith(("macos", "ios")):
        return "libslagfall.dylib"
    return "libslagfall.so"


def android_environment(triple: str) -> dict[str, str]:
    ndk = os.environ.get("ANDROID_NDK_HOME")
    if not ndk:
        sys.exit("Set ANDROID_NDK_HOME to an Android NDK folder first.")
    linkers = sorted(Path(ndk).glob(f"toolchains/llvm/prebuilt/*/bin/{triple}{ANDROID_API}-clang"))
    if not linkers:
        sys.exit(f"No linker for {triple} in {ndk}")
    key = "CARGO_TARGET_" + triple.upper().replace("-", "_")
    return {f"{key}_LINKER": str(linkers[0])}


def compiler_flags(name: str) -> list[str]:
    # Leave this computer's folders out of the library, so that the same code gives the same file anywhere.
    # F-Droid checks that. Later rules win, so the inner folder comes last.
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    flags = [f"--remap-path-prefix={cargo_home}=/cargo", f"--remap-path-prefix={ROOT}=/slagfall"]
    if name.startswith("windows"):
        # Include the C runtime, so that players need not install it.
        flags.append("-Ctarget-feature=+crt-static")
    if name.startswith("android"):
        # Newer phones use 16 KB memory pages, and Google Play requires support for them.
        flags.append("-Clink-arg=-Wl,-z,max-page-size=16384")
    return flags


def build_name() -> str:
    """The commit, because only the build that made a saved run may open it.

    It comes from Git and not from the build service, so that F-Droid gets the same file.
    """

    def git(*arguments: str) -> str:
        return subprocess.run(["git", *arguments], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()

    if not (ROOT / ".git").exists():
        return "local"
    try:
        changed = git("status", "--porcelain", "--", "crates", "Cargo.toml", "Cargo.lock")
        return git("rev-parse", "HEAD") + ("-changed" if changed else "")
    except (OSError, subprocess.CalledProcessError) as error:
        # Two builds that are both called "local" would open each other's saves.
        sys.exit(f"Git cannot name the commit: {getattr(error, 'stderr', None) or error}")


def build(name: str, release: bool) -> None:
    target_folder = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")
    built = []
    for triple in TARGETS[name]:
        subprocess.run(["rustup", "target", "add", triple], cwd=ROOT, check=True)
        environment = dict(os.environ) | {"SLAGFALL_BUILD": build_name()}
        if name.startswith("android"):
            environment |= android_environment(triple)
        # This replaces every other way to set flags, and allows spaces in folder names.
        environment["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(compiler_flags(name))
        if name.startswith("macos"):
            environment.setdefault("MACOSX_DEPLOYMENT_TARGET", "11.0")
        command = ["cargo", "build", "--locked", "-p", "slagfall-bridge", "--target", triple]
        if release:
            command.append("--release")
        subprocess.run(command, cwd=ROOT, env=environment, check=True)
        built.append(target_folder / triple / ("release" if release else "debug") / library_name(name))

    output = ROOT / "game" / "bin" / name / library_name(name)
    output.parent.mkdir(parents=True, exist_ok=True)
    # Replace the file in one step. Writing over it would crash a Godot that has it open.
    new = output.with_name("new-" + output.name)
    if len(built) == 1:
        shutil.copyfile(built[0], new)
    else:
        subprocess.run(["lipo", "-create", "-output", new, *built], check=True)
    os.replace(new, output)
    print(f"Wrote {output.relative_to(ROOT)}")

    # Without this list, Godot 4.8 aborts at the end of its first import when a library has classes.
    extensions = ROOT / "game" / ".godot" / "extension_list.cfg"
    if not extensions.exists():
        extensions.parent.mkdir(exist_ok=True)
        extensions.write_text("res://slagfall.gdextension\n")


def main() -> None:
    parser = argparse.ArgumentParser(description="Build the Rust library that Godot loads.")
    parser.add_argument("platforms", nargs="*", metavar="platform", help=", ".join(TARGETS))
    parser.add_argument("--release", action="store_true")
    arguments = parser.parse_args()
    for name in arguments.platforms:
        if name not in TARGETS:
            parser.error(f"unknown platform {name}. Choose from: {', '.join(TARGETS)}")
    for name in arguments.platforms or [this_computer()]:
        build(name, arguments.release)


if __name__ == "__main__":
    main()
