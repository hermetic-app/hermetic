#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
tag=${1:?usage: package-tauri-source.sh vX.Y.Z [OUTPUT_DIR]}
output=${2:-"$repository_root/.build/tauri-release"}
"${PYTHON:-python3}" "$repository_root/scripts/check-release-version.py" "$tag"
version=${tag#v}

mkdir -p "$output"
output=$(CDPATH= cd -- "$output" && pwd)
name="Hermetic-$version-source.tar.gz"
test ! -e "$output/$name"

cd "$repository_root"
git archive --format=tar.gz --prefix="Hermetic-$version/" --output="$output/$name" HEAD -- \
  Cargo.toml Cargo.lock rust-toolchain.toml LICENSE README.md \
  crates apps/tauri \
  scripts/prepare-tauri-helper.sh \
  scripts/release_version.py scripts/sync-release-version.py scripts/check-release-version.py \
  scripts/package-tauri-macos-dmg.sh scripts/verify-tauri-macos-dmg.sh \
  scripts/package-tauri-linux-deb.sh scripts/verify-tauri-linux-deb.sh \
  ':(exclude)crates/*/tests/**' ':(exclude)crates/*/examples/**'

(cd "$output" && shasum -a 256 "$name" > "$name.sha256")
printf 'Source archive: %s\n' "$output/$name"
