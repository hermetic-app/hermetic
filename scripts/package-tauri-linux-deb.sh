#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
test "$(uname -s)" = Linux
arch=$(dpkg --print-architecture)
case "$arch" in
  arm64|amd64) ;;
  *) echo "unsupported Debian package architecture: $arch" >&2; exit 1 ;;
esac
cd "$repository_root/apps/tauri"
version=$(node -p 'require("./src-tauri/tauri.conf.json").version')
npm ci
npm run tauri build -- --bundles deb -- --locked

set -- src-tauri/target/release/bundle/deb/*_"$version"_"$arch".deb
if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
  echo "expected one Tauri Debian package for version $version and architecture $arch" >&2
  exit 1
fi
"$repository_root/scripts/verify-tauri-linux-deb.sh" "$1"

output="$repository_root/.build/tauri-release"
name="Hermetic_${version}_${arch}.deb"
mkdir -p "$output"
cp "$1" "$output/$name"
(cd "$output" && sha256sum "$name" >"$name.sha256")
printf 'Debian package: %s\n' "$output/$name"
