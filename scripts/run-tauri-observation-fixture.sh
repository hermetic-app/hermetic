#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-observations.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
executable="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app/Contents/MacOS/hermetic-tauri-prototype"
first_pid=
second_pid=

cleanup() {
  if [ -n "$first_pid" ]; then kill "$first_pid" 2>/dev/null || true; fi
  if [ -n "$second_pid" ]; then kill "$second_pid" 2>/dev/null || true; fi
  if [ -f "$temporary/launch-agent.plist" ]; then
    label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  rm -rf "$temporary"
}
trap cleanup EXIT HUP INT TERM

cd "$repository_root/apps/tauri"
npm run tauri build -- --bundles app
"$executable" --ensure-service

python3 - "$temporary" <<'PY'
import json
import pathlib
import socket
import sys
import time
import uuid

root = pathlib.Path(sys.argv[1])
path = root / "ipc" / "operator.sock"
credential = (root / "ipc" / "operator.credential").read_text()

def call(kind, **fields):
    request_id = str(uuid.uuid4())
    request = dict(type=kind, protocol_version=1, request_id=request_id,
                   credential=credential, **fields)
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(5)
        client.connect(str(path))
        client.sendall(json.dumps(request).encode() + b"\n")
        response = bytearray()
        while not response.endswith(b"\n"):
            chunk = client.recv(65536)
            if not chunk:
                raise AssertionError("service closed before a response")
            response.extend(chunk)
    parsed = json.loads(response)
    assert parsed["request_id"] == request_id and parsed["ok"], parsed.get("error")
    return parsed["data"]

ids = call("bootstrap_demo")
receipt = call("submit_operator_version", project_id=ids["project_id"],
               session_id=ids["session_id"], runbook_id=ids["runbook_id"],
               markdown="# Observation fixture\n\n```bash hermetic:step id=observe\nprintf 'started\\n'\nsleep 1\nprintf 'finished\\n'\n```\n",
               explanation="synthetic observation fixture", operator_id="fixture")["receipt"]
version_id = receipt["version_id"]
call("mark_reviewed", version_id=version_id, operator_id="fixture")
run = call("prepare_run", version_id=version_id,
           environment_revision_id=ids["environment_revision_id"],
           initial_cwd=str(root))
call("approve", run_id=run["id"], operator_id="fixture",
     scope={"scope": "one", "step_id": "observe"})
time.sleep(2)
detail = call("run_snapshot", run_id=run["id"])
assert detail["attempts"][0]["reported_status"] == 0, detail
print("synthetic run ready:", run["id"], flush=True)
PY

label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
echo "fixture root: $temporary"
echo "service label: $label"
"$executable" &
first_pid=$!
"$executable" &
second_pid=$!
wait "$first_pid"
wait "$second_pid"
