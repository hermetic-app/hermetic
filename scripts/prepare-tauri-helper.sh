#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
target_triple=$(rustc --print host-tuple)
case "$target_triple" in
  *-apple-darwin) bridge_name=operator-bridge ;;
  *-unknown-linux-gnu) bridge_name=hermetic-operator-bridge ;;
  *) echo "Tauri operator helper requires macOS or Linux with glibc" >&2; exit 1 ;;
esac

cd "$repository_root"
cargo build --locked --release --package hermetic-engine --package hermetic-mcp \
  --bin operator-bridge --bin hermetic-mcp
destination="$repository_root/apps/tauri/src-tauri/binaries/$bridge_name-$target_triple"
mkdir -p "$(dirname "$destination")"
cp "$repository_root/target/release/operator-bridge" "$destination"
chmod 755 "$destination"
mcp_destination="$repository_root/apps/tauri/src-tauri/binaries/hermetic-mcp-$target_triple"
cp "$repository_root/target/release/hermetic-mcp" "$mcp_destination"
chmod 755 "$mcp_destination"
