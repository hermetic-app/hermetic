#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-appkit-reference.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
helper="$repository_root/.build/Hermetic.app/Contents/Helpers/operator-bridge"
app="$repository_root/.build/Hermetic.app/Contents/MacOS/hermetic"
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

if [ ! -x "$helper" ] || [ ! -x "$app" ]; then
  echo "Build AppKit first: ./scripts/build-macos.sh" >&2
  exit 1
fi

"$helper" --ensure-service "$temporary"
python3 - "$temporary" <<'PY'
import json
import pathlib
import socket
import sys
import uuid

root = pathlib.Path(sys.argv[1])
socket_path = root / "ipc" / "operator.sock"
credential = (root / "ipc" / "operator.credential").read_text()

def call(kind, **fields):
    request_id = str(uuid.uuid4())
    request = dict(type=kind, protocol_version=2, request_id=request_id,
                   credential=credential, idempotency_key=str(uuid.uuid4()), **fields)
    with socket.socket(socket.AF_UNIX) as connection:
        connection.settimeout(8)
        connection.connect(str(socket_path))
        connection.sendall(json.dumps(request).encode() + b"\n")
        response = bytearray()
        while not response.endswith(b"\n"):
            chunk = connection.recv(65536)
            if not chunk:
                raise RuntimeError(f"service closed during {kind}")
            response.extend(chunk)
    envelope = json.loads(response)
    if envelope.get("request_id") != request_id or not envelope.get("ok"):
        raise RuntimeError(f"{kind} failed: {envelope.get('error', 'invalid response')}")
    return envelope["data"]

ids = call("bootstrap_demo")
markdown = ("# AppKit reference fixture\n\n"
            "```bash hermetic:step id=interactive\n"
            "printf 'READY FOR INPUT\\n'\n"
            "IFS= read -r answer\n"
            "printf 'RECEIVED:%s\\n' \"$answer\"\n"
            "```\n")
version = call("submit_operator_version", project_id=ids["project_id"],
               session_id=ids["session_id"], runbook_id=ids["runbook_id"],
               markdown=markdown, explanation="synthetic AppKit reference fixture",
               operator_id="fixture")["receipt"]["version_id"]
call("mark_reviewed", version_id=version, operator_id="fixture")
run = call("prepare_run", version_id=version,
           environment_revision_id=ids["environment_revision_id"],
           initial_cwd=str(root))
call("approve", run_id=run["id"], operator_id="fixture",
     scope={"scope": "one", "step_id": "interactive"},
     expected_run_revision=run["revision"])
print("fixture root:", root, flush=True)
print("interactive run:", run["id"], flush=True)
PY

"$app" &
app_pid=$!
wait "$app_pid"
