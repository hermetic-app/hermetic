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

test "$#" -eq 0 || { echo "usage: $0" >&2; exit 2; }
command -v node >/dev/null || { echo "Node.js is required for the Tauri frontend" >&2; exit 1; }
command -v npm >/dev/null || { echo "npm is required for the Tauri frontend" >&2; exit 1; }
echo "Node.js $(node --version); npm $(npm --version)"

echo "toolchain check passed"

