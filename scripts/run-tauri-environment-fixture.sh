#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-environments.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
executable="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app/Contents/MacOS/hermetic-tauri-prototype"
app_pid=

cleanup() {
  if [ -n "$app_pid" ]; then kill "$app_pid" 2>/dev/null || true; fi
  if [ -f "$temporary/launch-agent.plist" ]; then
    label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  rm -rf "$temporary"
}
trap cleanup EXIT HUP INT TERM

cd "$repository_root/apps/tauri"
if [ "${HERMETIC_TAURI_SKIP_BUILD:-0}" != 1 ]; then
  npm run tauri build -- --bundles app
fi
"$executable" --ensure-service

python3 - "$temporary" <<'PY'
import json
import pathlib
import socket
import sys
import uuid

root = pathlib.Path(sys.argv[1])
path = root / "ipc" / "operator.sock"
credential = (root / "ipc" / "operator.credential").read_text()
request = dict(type="bootstrap_demo", protocol_version=2,
               request_id=str(uuid.uuid4()), idempotency_key=str(uuid.uuid4()),
               credential=credential)
with socket.socket(socket.AF_UNIX) as client:
    client.settimeout(8)
    client.connect(str(path))
    client.sendall(json.dumps(request).encode() + b"\n")
    response = bytearray()
    while not response.endswith(b"\n"):
        chunk = client.recv(65536)
        if not chunk:
            raise RuntimeError("service closed during fixture bootstrap")
        response.extend(chunk)
parsed = json.loads(response)
if not parsed.get("ok"):
    raise RuntimeError(parsed.get("error", "fixture bootstrap failed"))
print("environment fixture root:", root, flush=True)
print("synthetic project:", parsed["data"]["project_id"], flush=True)
PY

"$executable" &
app_pid=$!
wait "$app_pid"
