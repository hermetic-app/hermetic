#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
prototype="$repository_root/prototypes/macos-terminal"
export HERMETIC_SHELL_BRIDGE="$repository_root/target/debug/shell-bridge"
exec "$prototype/.build/Hermetic Terminal Prototype.app/Contents/MacOS/HermeticTerminalPrototype"
