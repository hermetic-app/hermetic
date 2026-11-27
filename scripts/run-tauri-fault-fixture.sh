#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
if [ "${HERMETIC_TAURI_SKIP_BUILD:-0}" != 1 ]; then
  cd "$repository_root/apps/tauri"
  npm run tauri build -- --bundles app
fi
python3 "$repository_root/scripts/tauri-fault-fixture.py" "$repository_root" "$@"
