#!/bin/sh
set -eu

repository_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
temporary=$(mktemp -d /private/tmp/hermetic-tauri-observations.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$temporary"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
if [ "${1:-normal}" = "--stress" ]; then export HERMETIC_FIXTURE_LIVE_RING_BYTES=65536; fi
source_bundle="$repository_root/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app"
bundle="$temporary/Hermetic Observation Fixture.app"
executable="$bundle/Contents/MacOS/hermetic-tauri-prototype"
first_pid=
second_pid=

cleanup() {
  result=$?
  if [ -n "$first_pid" ]; then kill "$first_pid" 2>/dev/null || true; fi
  if [ -n "$second_pid" ]; then kill "$second_pid" 2>/dev/null || true; fi
  if [ -f "$temporary/launch-agent.plist" ]; then
    label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
    if [ "$result" -ne 0 ]; then
      launchctl print "gui/$(id -u)/$label" 2>/dev/null | rg 'state =|pid =|last exit code|runs =' || true
    fi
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
info["CFBundleIdentifier"] = f"com.hermetic.operator.observationfixture.{root.name.rsplit('.', 1)[1]}"
info["CFBundleName"] = "Hermetic Observation Fixture"
info["CFBundleDisplayName"] = "Hermetic Observation Fixture"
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

python3 - "$temporary" "${1:-normal}" <<'PY'
import json
import pathlib
import socket
import sys
import time
import uuid

root = pathlib.Path(sys.argv[1])
mode = sys.argv[2]
assert mode in ("normal", "--stress", "--approval", "--termination"), mode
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
                raise AssertionError(f"service closed before a {kind} response")
            response.extend(chunk)
    parsed = json.loads(response)
    assert parsed["request_id"] == request_id and parsed["ok"], parsed.get("error")
    return parsed["data"]

ids = call("bootstrap_demo")
script = ("printf 'READY FOR TERMINATION\\n'\nIFS= read -r answer" if mode == "--termination" else
          "head -c 262144 /dev/zero\nsleep 15\nyes x | head -c 131072\nprintf '\\033]8;;https://example.invalid\\007untrusted-link\\033]8;;\\007\\n'\nprintf '<script>untrusted text</script>\\n'\nsleep 15" if mode == "--stress" else
          "printf 'started\\n'\nsleep 1\nprintf 'finished\\n'")
receipt = call("submit_operator_version", project_id=ids["project_id"],
               session_id=ids["session_id"], runbook_id=ids["runbook_id"],
               markdown=f"# Observation fixture\n\n```bash hermetic:step id=observe\n{script}\n```\n",
               explanation="synthetic observation fixture", operator_id="fixture")["receipt"]
version_id = receipt["version_id"]
if mode == "--approval":
    print("unreviewed version ready:", version_id, "cwd:", root, flush=True)
else:
    call("mark_reviewed", version_id=version_id, operator_id="fixture")
    run = call("prepare_run", version_id=version_id,
               environment_revision_id=ids["environment_revision_id"],
               initial_cwd=str(root))
    call("approve", run_id=run["id"], operator_id="fixture",
         scope={"scope": "one", "step_id": "observe"},
         expected_run_revision=run["revision"])
if mode == "normal":
    time.sleep(2)
    detail = call("run_snapshot", run_id=run["id"])
    assert detail["attempts"][0]["reported_status"] == 0, detail
elif mode == "--stress":
    deadline = time.monotonic() + 45
    while time.monotonic() < deadline:
        page = call("live_output_page", run_id=run["id"], stream_id=None,
                    after_sequence=0, max_bytes=16384)
        if page["gap"]:
            print("fixture live output eviction gap observed", flush=True)
            break
        time.sleep(.2)
    else:
        detail = call("run_snapshot", run_id=run["id"])
        raise AssertionError(f"fixture live ring did not evict output: first={page['first_available_sequence']} latest={page['latest_sequence']} lifecycle={detail['run']['lifecycle']} capture={detail['run']['capture_state']} attempts={detail['attempts']}")
elif mode == "--termination":
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        detail = call("run_snapshot", run_id=run["id"])
        if detail["attempts"] and detail["attempts"][0]["lifecycle"] == "running":
            break
        time.sleep(.1)
    else:
        raise AssertionError("termination fixture attempt did not start")
if mode != "--approval":
    print("synthetic run ready:", run["id"], flush=True)
PY

label=$(plutil -extract Label raw -o - "$temporary/launch-agent.plist")
echo "fixture root: $temporary"
echo "fixture app: $bundle"
echo "service label: $label"
"$executable" &
first_pid=$!
"$executable" &
second_pid=$!
wait "$first_pid"
wait "$second_pid"
