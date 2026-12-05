#!/usr/bin/env python3
"""Check that a release tag matches every versioned build manifest."""

import json
import re
import sys
import tomllib
from pathlib import Path


def main() -> int:
    if len(sys.argv) != 2 or not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", sys.argv[1]):
        print("expected a release tag like v1.2.3", file=sys.stderr)
        return 2
    root = Path(__file__).resolve().parent.parent
    expected = sys.argv[1][1:]
    files = {
        "Cargo.toml": tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"],
        "apps/tauri/src-tauri/Cargo.toml": tomllib.loads((root / "apps/tauri/src-tauri/Cargo.toml").read_text())["package"]["version"],
        "apps/tauri/src-tauri/tauri.conf.json": json.loads((root / "apps/tauri/src-tauri/tauri.conf.json").read_text())["version"],
        "apps/tauri/package.json": json.loads((root / "apps/tauri/package.json").read_text())["version"],
        "apps/tauri/package-lock.json": json.loads((root / "apps/tauri/package-lock.json").read_text())["packages"][""]["version"],
    }
    mismatches = {name: value for name, value in files.items() if value != expected}
    if mismatches:
        for name, value in mismatches.items():
            print(f"{name}: {value}; tag requires {expected}", file=sys.stderr)
        return 1
    print(f"Release version {expected} matches all build manifests")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
