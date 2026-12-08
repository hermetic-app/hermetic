#!/usr/bin/env python3
"""Update generated versions after editing Cargo.toml workspace.package.version."""

import sys

from release_version import sync


def main() -> int:
    if len(sys.argv) != 1:
        print("usage: python3 scripts/sync-release-version.py", file=sys.stderr)
        return 2
    try:
        version = sync()
    except (KeyError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1
    print(f"Synchronized release version {version} from Cargo.toml")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
