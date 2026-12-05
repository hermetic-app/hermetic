#!/bin/sh
set -eu

package=$(realpath -e -- "${1:?usage: verify-tauri-linux-deb.sh PACKAGE.deb}")
arch=$(dpkg --print-architecture)
case "$arch" in
  arm64) machine='AArch64' ;;
  amd64) machine='Advanced Micro Devices X86-64' ;;
  *) echo "unsupported package verification architecture: $arch" >&2; exit 1 ;;
esac

if [ -f "$package.sha256" ]; then
  actual=$(cd "$(dirname "$package")" && sha256sum -- "$(basename "$package")")
  if [ "$actual" != "$(cat "$package.sha256")" ]; then
    echo "Debian package checksum did not match: $package" >&2
    exit 1
  fi
  printf 'Verified SHA-256 for %s\n' "$(basename "$package")"
fi

test "$(dpkg-deb -f "$package" Package)" = hermetic
test "$(dpkg-deb -f "$package" Architecture)" = "$arch"
depends=$(dpkg-deb -f "$package" Depends)
glibc_floor=$(printf '%s\n' "$depends" | sed -nE 's/.*libc6 \(>= ([0-9.]+)\).*/\1/p')
test -n "$glibc_floor"
for dependency in 'libwebkit2gtk-4.1-0' 'libgtk-3-0' 'bash' 'dbus-user-session' 'systemd (>= 254)'; do
  printf '%s\n' "$depends" | grep -Fq -- "$dependency"
done

temporary=$(mktemp -d /tmp/hermetic-deb-verify.XXXXXXXX)
trap 'rm -rf -- "$temporary"' EXIT
dpkg-deb -x "$package" "$temporary"
cmp "$temporary/usr/share/doc/hermetic/copyright" "$(dirname "$0")/../LICENSE"
for name in hermetic-desktop hermetic-operator-bridge hermetic-mcp; do
  binary="$temporary/usr/bin/$name"
  test -x "$binary"
  test ! -L "$binary"
  test "$(stat -c %a "$binary")" = 755
  LC_ALL=C readelf -h "$binary" | grep -Fq -- "$machine"
  linked_glibc=$(LC_ALL=C readelf --version-info "$binary" |
    grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' | sed 's/^GLIBC_//' | sort -Vu | tail -1)
  if [ -z "$linked_glibc" ] || ! dpkg --compare-versions "$linked_glibc" le "$glibc_floor"; then
    echo "$name exceeds the packaged glibc compatibility floor ($glibc_floor)" >&2
    exit 1
  fi
done

set -- "$temporary/usr/share/applications/"*.desktop
test "$#" -eq 1
desktop-file-validate "$1"
grep -Eq '^Exec=(/usr/bin/)?hermetic-desktop %[uU]$' "$1"
grep -Eq '^MimeType=([^;]+;)*x-scheme-handler/hermetic(;|$)' "$1"
icon=$(sed -n 's/^Icon=//p' "$1")
test -n "$icon"
find "$temporary/usr/share/icons/hicolor" -type f -name "$icon.png" -print -quit | grep -q .
printf 'Verified Hermetic %s Debian package, desktop entry, icon, and native executables\n' "$arch"
