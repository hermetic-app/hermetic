#!/usr/bin/env python3
"""Check that a release tag matches the workspace and generated build manifests."""

import sys

from release_version import check


def main() -> int:
    if len(sys.argv) != 2:
        print("expected a release tag like v1.2.3", file=sys.stderr)
        return 2
    try:
        errors = check(tag=sys.argv[1])
    except (KeyError, ValueError) as error:
        errors = [str(error)]
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"Release version {sys.argv[1][1:]} matches all build manifests and lockfiles")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
