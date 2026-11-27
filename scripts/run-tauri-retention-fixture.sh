#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-retention.XXXXXX)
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
import time
import uuid

root = pathlib.Path(sys.argv[1])
path = root / "ipc" / "operator.sock"
credential = (root / "ipc" / "operator.credential").read_text()

def call(kind, **fields):
    request_id = str(uuid.uuid4())
    request = dict(type=kind, protocol_version=2, request_id=request_id,
                   credential=credential, idempotency_key=str(uuid.uuid4()), **fields)
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(8)
        client.connect(str(path))
        client.sendall(json.dumps(request).encode() + b"\n")
        response = bytearray()
        while not response.endswith(b"\n"):
            chunk = client.recv(65536)
            if not chunk:
                raise RuntimeError(f"service closed during {kind}")
            response.extend(chunk)
    parsed = json.loads(response)
    if parsed.get("request_id") != request_id or not parsed.get("ok"):
        raise RuntimeError(f"{kind}: {parsed.get('error', 'invalid response')}")
    return parsed["data"]

ids = call("bootstrap_demo")
receipt = call("submit_operator_version", project_id=ids["project_id"],
               session_id=ids["session_id"], runbook_id=ids["runbook_id"],
               markdown="# Retention fixture\n\n```bash hermetic:step id=first\nprintf 'fixture first\\n'\n```\n",
               explanation="synthetic retention fixture", operator_id="fixture")["receipt"]
version_id = receipt["version_id"]
call("mark_reviewed", version_id=version_id, operator_id="fixture")
run = call("prepare_run", version_id=version_id,
           environment_revision_id=ids["environment_revision_id"], initial_cwd=str(root))
call("approve", run_id=run["id"], operator_id="fixture",
     scope={"scope": "all"}, expected_run_revision=run["revision"])
deadline = time.monotonic() + 20
while time.monotonic() < deadline:
    snapshot = call("run_snapshot", run_id=run["id"])
    if len(snapshot["attempts"]) == 1 and snapshot["attempts"][0]["ended_at"]:
        break
    time.sleep(.2)
else:
    raise RuntimeError("synthetic attempt did not finish")
snapshot = call("run_snapshot", run_id=run["id"])
call("intent", run_id=run["id"], action="finish",
     expected_run_revision=snapshot["run"]["revision"])
finished = call("run_snapshot", run_id=run["id"])
deadline = time.monotonic() + 20
while finished["run"]["lifecycle"] != "finished" and time.monotonic() < deadline:
    time.sleep(.2)
    finished = call("run_snapshot", run_id=run["id"])
assert finished["run"]["lifecycle"] == "finished", finished["run"]["lifecycle"]
active = call("prepare_run", version_id=version_id,
              environment_revision_id=ids["environment_revision_id"], initial_cwd=str(root))
print("retention fixture root:", root, flush=True)
print("finished run:", run["id"], flush=True)
print("active-protected run:", active["id"], flush=True)
PY

"$executable" &
app_pid=$!
wait "$app_pid"
