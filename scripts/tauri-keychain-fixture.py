#!/usr/bin/env python3
"""Inspect a disposable supervised helper using a fixture-only real Keychain namespace."""

import json
import os
import pathlib
import plistlib
import socket
import stat
import sys
import time
import uuid


root = pathlib.Path(sys.argv[1])
mode = sys.argv[2]
assert mode in ("seed", "verify")
socket_path = root / "ipc/operator.sock"
credential_path = root / "ipc/operator.credential"
credential = credential_path.read_text()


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
            part = connection.recv(65536)
            if not part:
                raise AssertionError(f"service closed during {kind}")
            response.extend(part)
    parsed = json.loads(response)
    assert parsed.get("request_id") == request_id and parsed.get("ok"), parsed.get("error")
    return parsed["data"]


def wait_for(predicate, label):
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        result = predicate()
        if result:
            return result
        time.sleep(.2)
    raise AssertionError(f"timed out waiting for {label}")


def private(path, expected):
    metadata = path.lstat()
    assert metadata.st_uid == os.getuid(), path
    assert stat.S_IMODE(metadata.st_mode) == expected, (path, oct(stat.S_IMODE(metadata.st_mode)))


if mode == "seed":
    with (root / "Hermetic Keychain Fixture.app/Contents/Info.plist").open("rb") as file:
        app_info = plistlib.load(file)
    assert app_info["CFBundleIdentifier"].startswith("com.hermetic.operator.keychainfixture.")
    assert app_info["LSEnvironment"]["HERMETIC_OPERATOR_RUNTIME_ROOT"] == str(root)
    assert app_info["LSEnvironment"]["HERMETIC_OPERATOR_SOCKET"] == str(socket_path)
    assert app_info["LSEnvironment"]["HERMETIC_OPERATOR_CREDENTIAL_FILE"] == str(credential_path)
    private(root, 0o700)
    private(root / "ipc", 0o700)
    private(root / "helpers", 0o700)
    private(root / "launch-agent.plist", 0o600)
    private(credential_path, 0o600)
    with (root / "launch-agent.plist").open("rb") as file:
        agent = plistlib.load(file)
    arguments = agent["ProgramArguments"]
    assert "--fixture-keychain-service" in arguments
    assert "--fake-secrets" not in arguments
    helper = pathlib.Path(arguments[0])
    private(helper, 0o700)
    assert socket_path.is_socket()

    ids = call("bootstrap_demo")
    receipt = call("submit_operator_version", project_id=ids["project_id"],
                   session_id=ids["session_id"], runbook_id=ids["runbook_id"],
                   markdown="# Real Keychain fixture\n\n```bash hermetic:step id=one\n"
                            "printf 'keychain fixture output\\n'\n```\n",
                   explanation="disposable real-Keychain check", operator_id="fixture")["receipt"]
    version_id = receipt["version_id"]
    call("mark_reviewed", version_id=version_id, operator_id="fixture")
    run = call("prepare_run", version_id=version_id,
               environment_revision_id=ids["environment_revision_id"], initial_cwd=str(root))
    call("approve", run_id=run["id"], operator_id="fixture", scope={"scope": "all"},
         expected_run_revision=run["revision"])
    wait_for(lambda: (snapshot := call("run_snapshot", run_id=run["id"]))["attempts"]
             and snapshot["attempts"][0]["ended_at"], "completed real-Keychain attempt")
    detail = call("run_snapshot", run_id=run["id"])
    assert detail["attempts"][0]["reported_status"] == 0
    tail = call("masked_transcript_tail", run_id=run["id"])
    assert "keychain fixture output" in tail["text"]
    call("intent", run_id=run["id"], action="finish",
         expected_run_revision=detail["run"]["revision"])
    wait_for(lambda: call("run_snapshot", run_id=run["id"])["run"]["lifecycle"] == "finished",
             "finished real-Keychain run")
    (root / "fixture-ids.json").write_text(json.dumps({"run_id": run["id"],
                                                        "version_id": version_id,
                                                        "environment_revision_id": ids["environment_revision_id"]}))
    print("real-Keychain run and encrypted transcript created", flush=True)
else:
    ids = json.loads((root / "fixture-ids.json").read_text())
    tail = call("masked_transcript_tail", run_id=ids["run_id"])
    assert "keychain fixture output" in tail["text"]
    assert call("run_snapshot", run_id=ids["run_id"])["run"]["lifecycle"] == "finished"
    next_run = call("prepare_run", version_id=ids["version_id"],
                    environment_revision_id=ids["environment_revision_id"],
                    initial_cwd=str(root))
    assert next_run["id"] != ids["run_id"]
    print("restart recovered encrypted transcript and prepared a new run", flush=True)
