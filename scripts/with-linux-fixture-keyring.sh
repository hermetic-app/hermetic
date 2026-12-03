#!/bin/sh
set -eu

for tool in dbus-run-session gdbus gnome-keyring-daemon; do
    command -v "$tool" >/dev/null || {
        echo "$tool is required for the isolated keyring fixture" >&2
        exit 1
    }
done

fixture_manager_runtime=${XDG_RUNTIME_DIR:-}
fixture_root=$(mktemp -d /tmp/hermetic-keyring.XXXXXXXX)
cleanup() {
    # WebKitGTK portals can take a moment to release their temporary mounts.
    attempts=0
    until rm -rf --one-file-system -- "$fixture_root" 2>/dev/null; do
        attempts=$((attempts + 1))
        if [ "$attempts" -ge 30 ]; then
            echo "could not remove isolated fixture directory: $fixture_root" >&2
            return 1
        fi
        sleep 0.1
    done
}
trap cleanup EXIT
mkdir -m 700 "$fixture_root/data" "$fixture_root/runtime" "$fixture_root/control"     "$fixture_root/config" "$fixture_root/cache"
export XDG_DATA_HOME="$fixture_root/data"
export XDG_CONFIG_HOME="$fixture_root/config"
export XDG_CACHE_HOME="$fixture_root/cache"
export XDG_RUNTIME_DIR="$fixture_root/runtime"

dbus-run-session -- sh -eu -c '
    fixture_root=$1
    manager_runtime=$2
    shift 2
    printf %s hermetic-disposable-fixture |
        gnome-keyring-daemon --foreground --unlock --components=secrets \
        --control-directory="$fixture_root/control" >"$fixture_root/keyring.log" 2>&1 &
    keyring_pid=$!
    trap "kill $keyring_pid 2>/dev/null || true; wait $keyring_pid 2>/dev/null || true" EXIT
    attempts=0
    until gdbus call --session --dest org.freedesktop.DBus \
        --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.NameHasOwner org.freedesktop.secrets |
        grep -q true
    do
        attempts=$((attempts + 1))
        if [ "$attempts" -ge 50 ] || ! kill -0 "$keyring_pid" 2>/dev/null; then
            echo "isolated Secret Service did not start" >&2
            exit 1
        fi
        sleep 0.1
    done
    if [ -n "$manager_runtime" ]; then
        export XDG_RUNTIME_DIR="$manager_runtime"
    fi
    export HERMETIC_LINUX_FIXTURE_ROOT="$fixture_root"
    "$@"
' sh "$fixture_root" "$fixture_manager_runtime" "$@"
