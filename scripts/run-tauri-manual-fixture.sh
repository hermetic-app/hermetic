#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-manual.XXXXXX)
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

if [ "${HERMETIC_TAURI_SKIP_BUILD:-0}" != 1 ]; then
  cd "$repository_root/apps/tauri"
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
        raise RuntimeError(f"{kind} failed: {parsed.get('error', 'invalid response')}")
    return parsed["data"]

ids = call("bootstrap_demo")
markdown = ("# Tauri manual fixture\n\n"
            "```bash hermetic:step id=interactive\n"
            "printf 'READY FOR INPUT\\n'\n"
            "IFS= read -r answer\n"
            "printf 'RECEIVED:%s\\n' \"$answer\"\n"
            "```\n\n"
            "```bash hermetic:step id=failure\nfalse\n```\n\n"
            "```bash hermetic:step id=after-failure\nprintf 'AFTER FAILURE\\n'\n```\n")
version = call("submit_operator_version", project_id=ids["project_id"],
               session_id=ids["session_id"], runbook_id=ids["runbook_id"],
               markdown=markdown, explanation="synthetic Tauri manual fixture",
               operator_id="fixture")["receipt"]["version_id"]
call("mark_reviewed", version_id=version, operator_id="fixture")
run = call("prepare_run", version_id=version,
           environment_revision_id=ids["environment_revision_id"],
           initial_cwd=str(root))
call("approve", run_id=run["id"], operator_id="fixture",
     scope={"scope": "all"}, expected_run_revision=run["revision"])
print("fixture root:", root, flush=True)
print("interactive run:", run["id"], flush=True)
PY

"$executable" &
app_pid=$!
wait "$app_pid"
