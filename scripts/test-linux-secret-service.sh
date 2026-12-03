#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
fixture_supervised=0
case ${1:-} in
    --supervised)
        fixture_supervised=1
        : "${XDG_RUNTIME_DIR:?A systemd user runtime directory is required}"
        env -u DBUS_SESSION_BUS_ADDRESS systemctl --user show --property=Version >/dev/null
        ;;
    "") ;;
    *) echo "usage: $0 [--supervised]" >&2; exit 2 ;;
esac

fixture_build=$(mktemp /tmp/hermetic-keyring-build.XXXXXXXX)
trap 'rm -f -- "$fixture_build"' EXIT
cargo test --locked -p hermetic-engine --test operator_socket --no-run --message-format=json >"$fixture_build"
test_binary=$(python3 -c '
import json
import sys

for line in sys.stdin:
    message = json.loads(line)
    if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "operator_socket":
        print(message["executable"])
        break
else:
    sys.exit("operator socket test binary was not found")
' <"$fixture_build")

./scripts/with-linux-fixture-keyring.sh env \
    HERMETIC_TEST_ISOLATED_KEYRING=1 HERMETIC_TEST_SYSTEMD="$fixture_supervised" "$test_binary" \
    linux_secret_service_retains_capture_across_bridge_restart --exact --ignored
