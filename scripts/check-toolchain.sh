#!/bin/sh
set -eu

require_exact() {
  label=$1
  expected=$2
  actual=$3

  if [ "$actual" != "$expected" ]; then
    echo "$label mismatch" >&2
    echo "  expected: $expected" >&2
    echo "  actual:   $actual" >&2
    exit 1
  fi
}

require_exact "rustc" "rustc 1.100.1 (20ddd0171 2026-11-25)" "$(rustc --version)"
require_exact "cargo" "cargo 1.100.1 (3acc79c0c 2026-11-05)" "$(cargo --version)"

case ${1:-} in
  '')
    command -v node >/dev/null || { echo "Node.js is required for the Tauri frontend" >&2; exit 1; }
    command -v npm >/dev/null || { echo "npm is required for the Tauri frontend" >&2; exit 1; }
    echo "Node.js $(node --version); npm $(npm --version)"
    ;;
  --appkit)
    require_exact "Swift" \
      "swift-driver version: 1.148.6 Apple Swift version 6.3.3 (swiftlang-6.3.3.1.3 clang-2100.1.1.101)" \
      "$(swift --version 2>&1 | sed -n '1p')"
    require_exact "Xcode" "Xcode 26.6" "$(xcodebuild -version | sed -n '1p')"
    require_exact "swift-format" "6.3.0" "$(swift format --version)"
    ;;
  *)
    echo "usage: $0 [--appkit]" >&2
    exit 2
    ;;
esac

echo "toolchain check passed"

