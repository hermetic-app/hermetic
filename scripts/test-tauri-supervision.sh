#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-supervision.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
bundle="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app"
executable="$bundle/Contents/MacOS/hermetic-tauri-prototype"
label=

cleanup() {
  if [ -n "$label" ]; then
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  rm -rf "$temporary"
}
trap cleanup EXIT HUP INT TERM

"$executable" --ensure-service
label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
"$executable" --ensure-service
launchctl print "gui/$(id -u)/$label" >/dev/null
test -S "$temporary/agent-service.sock"
chmod 644 "$temporary/launch-agent.plist"
if "$executable" --ensure-service >/dev/null 2>&1; then
  echo "a connected service bypassed its insecure launch agent configuration" >&2
  exit 1
fi
chmod 600 "$temporary/launch-agent.plist"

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
               markdown="# Service continuity\n\n```bash hermetic:step id=wait\nsleep 1\nprintf 'done\\n'\n```\n",
               explanation="synthetic supervised run", operator_id="supervision-test")["receipt"]
version_id = receipt["version_id"]
call("mark_reviewed", version_id=version_id, operator_id="supervision-test")
run = call("prepare_run", version_id=version_id,
           environment_revision_id=ids["environment_revision_id"],
           initial_cwd=str(root))
call("approve", run_id=run["id"], operator_id="supervision-test",
     scope={"scope": "one", "step_id": "wait"},
     expected_run_revision=run["revision"])
# The Tauri process that bootstrapped the LaunchAgent has already exited.
# No socket client remains connected while this approved step executes.
time.sleep(2)
detail = call("run_snapshot", run_id=run["id"])
assert detail["attempts"][0]["reported_status"] == 0, detail
print("supervised service retained and completed a run after frontend exit")
PY

launchctl kill SIGKILL "gui/$(id -u)/$label"
attempt=0
while ! "$executable" --ensure-service >/dev/null 2>&1; do
  attempt=$((attempt + 1))
  if [ "$attempt" -ge 30 ]; then
    echo "supervised service did not recover after a forced crash" >&2
    exit 1
  fi
  sleep 1
done
echo "supervised service restarted after a forced crash"

launchctl bootout "gui/$(id -u)/$label"
chmod 644 "$temporary/launch-agent.plist"
if "$executable" --ensure-service >/dev/null 2>&1; then
  echo "insecure launch agent configuration was accepted" >&2
  exit 1
fi
echo "insecure launch agent configuration was rejected"
