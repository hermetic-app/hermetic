#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
checkout="$repository_root/prototypes/macos-terminal/.build/vendor/SwiftTerm"
expected_commit=2dad6a1e516f755bed77cf9bbd09455062f54758

if [ ! -d "$checkout/.git" ]; then
    mkdir -p "$(dirname "$checkout")"
    git clone --filter=blob:none https://github.com/migueldeicaza/SwiftTerm.git "$checkout"
fi

git -C "$checkout" fetch --tags origin
git -C "$checkout" checkout --detach "$expected_commit"
actual_commit=$(git -C "$checkout" rev-parse HEAD)
test "$actual_commit" = "$expected_commit"

patch="$repository_root/prototypes/macos-terminal/patches/swiftterm-human-input.patch"
if git -C "$checkout" apply --reverse --check "$patch" 2>/dev/null; then
    : # The single expected prototype patch is already applied.
elif git -C "$checkout" diff --quiet; then
    git -C "$checkout" apply "$patch"
else
    printf 'SwiftTerm checkout has unexpected local changes: %s\n' "$checkout" >&2
    exit 1
fi
git -C "$checkout" diff --check
printf 'SwiftTerm prototype dependency ready at %s\n' "$actual_commit"
