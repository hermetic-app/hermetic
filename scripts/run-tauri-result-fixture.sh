#!/bin/sh
set -eu

case "${1:-}" in
  '') history_extra_runs=0; long_output=0 ;;
  --history) history_extra_runs=6; long_output=0 ;;
  --long-output) history_extra_runs=0; long_output=1 ;;
  *) echo "usage: $0 [--history|--long-output]" >&2; exit 2 ;;
esac

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-results.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
source_bundle="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app"
bundle="$temporary/Hermetic Result Fixture.app"
executable="$bundle/Contents/MacOS/hermetic-tauri-prototype"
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
ditto "$source_bundle" "$bundle"
python3 - "$bundle/Contents/Info.plist" "$temporary" <<'PY'
import pathlib
import plistlib
import sys

info_path = pathlib.Path(sys.argv[1])
root = pathlib.Path(sys.argv[2])
with info_path.open("rb") as file:
    info = plistlib.load(file)
info["CFBundleIdentifier"] = f"com.hermetic.operator.resultfixture.{root.name.rsplit('.', 1)[1]}"
info["CFBundleName"] = "Hermetic Result Fixture"
info["CFBundleDisplayName"] = "Hermetic Result Fixture"
info["LSEnvironment"] = {
    "HERMETIC_OPERATOR_RUNTIME_ROOT": str(root),
    "HERMETIC_OPERATOR_FAKE_SECRETS": "1",
    "HERMETIC_OPERATOR_SOCKET": str(root / "ipc/operator.sock"),
    "HERMETIC_OPERATOR_CREDENTIAL_FILE": str(root / "ipc/operator.credential"),
}
with info_path.open("wb") as file:
    plistlib.dump(info, file)
PY
"$executable" --ensure-service

python3 - "$temporary" "$history_extra_runs" "$long_output" <<'PY'
import json
import pathlib
import socket
import sys
import time
import uuid

root = pathlib.Path(sys.argv[1])
history_extra_runs = int(sys.argv[2])
long_output = bool(int(sys.argv[3]))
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
paired = call("pair_client", display_name="Fixture client", project_ids=[ids["project_id"]])
assert paired["client"]["id"]
receipt = call("submit_operator_version", project_id=ids["project_id"],
               session_id=ids["session_id"], runbook_id=ids["runbook_id"],
               markdown=("# Result fixture\n\n```bash hermetic:step id=first\n"
                         + ("printf '%050000d' 0\n" if long_output else "printf 'fixture first\\n'\n")
                         + "```\n"),
               explanation="synthetic result fixture", operator_id="fixture")["receipt"]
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
for _ in range(history_extra_runs):
    call("prepare_run", version_id=version_id,
         environment_revision_id=ids["environment_revision_id"], initial_cwd=str(root))
print("result fixture root:", root, flush=True)
print("result fixture app:", root / "Hermetic Result Fixture.app", flush=True)
print("synthetic run:", run["id"], flush=True)
print("history run count:", history_extra_runs + 1, flush=True)
PY

"$executable" &
app_pid=$!
wait "$app_pid"
