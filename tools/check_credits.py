#!/usr/bin/env python3
"""Check that every art and audio file is credited under an accepted licence."""

import csv
import sys
from fnmatch import fnmatchcase
from pathlib import Path

COLUMNS = ["file", "title", "author", "source", "licence", "ai_made"]
LICENCES = {"CC0-1.0", "CC-BY-3.0", "CC-BY-4.0", "OFL-1.1", "MPL-2.0"}
# Godot writes these next to assets, and .gitkeep holds empty folders.
IGNORED_SUFFIXES = {".import", ".uid"}
IGNORED_NAMES = {".gitkeep"}


def check(game: Path) -> list[str]:
    problems = []
    with (game / "CREDITS.csv").open(encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle)
        if reader.fieldnames != COLUMNS:
            return [f"CREDITS.csv must have the columns {','.join(COLUMNS)}"]
        rows = list(reader)

    for number, row in enumerate(rows, start=2):
        empty = [name for name in COLUMNS if not (row[name] or "").strip()]
        if empty:
            problems.append(f"CREDITS.csv line {number}: missing {', '.join(empty)}")
            continue
        if row["licence"] not in LICENCES:
            problems.append(f"CREDITS.csv line {number}: licence {row['licence']} is not accepted")
        if row["ai_made"] not in {"yes", "no"}:
            problems.append(f"CREDITS.csv line {number}: ai_made must be yes or no")

    files = [
        path.relative_to(game).as_posix()
        for folder in ("art", "audio")
        for path in sorted((game / folder).rglob("*"))
        if path.is_file() and path.suffix not in IGNORED_SUFFIXES and path.name not in IGNORED_NAMES
    ]
    patterns = [row["file"] for row in rows if row["file"]]
    for name in files:
        if not any(fnmatchcase(name, pattern) for pattern in patterns):
            problems.append(f"{name} is not listed in CREDITS.csv")
    for pattern in patterns:
        if not any(fnmatchcase(name, pattern) for name in files):
            problems.append(f"CREDITS.csv lists {pattern}, but no such file exists")
    return problems


if __name__ == "__main__":
    found = check(Path(__file__).resolve().parent.parent / "game")
    print("\n".join(found) or "All art and audio files are credited.")
    sys.exit(1 if found else 0)
