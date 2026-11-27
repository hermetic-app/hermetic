#!/usr/bin/env python3
"""Exercise two packaged Tauri clients against one disposable fake-secret owner."""

import concurrent.futures
import json
import os
import pathlib
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import uuid


def expect(condition, message):
    if not condition:
        raise AssertionError(message)


def wait_for(predicate, label, seconds=20):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = predicate()
        if result:
            return result
        time.sleep(0.1)
    raise AssertionError(f"timed out waiting for {label}")


def main():
    root = pathlib.Path(sys.argv[1])
    mode = sys.argv[2] if len(sys.argv) > 2 else "concurrent"
    expect(mode in ("concurrent", "--ui-reply-loss"), f"unknown fixture mode: {mode}")
    bundle = root / "apps/tauri/src-tauri/target/release/bundle/macos/Hermetic Operator Prototype.app/Contents/MacOS"
    bridge = bundle / "operator-bridge"
    frontend = bundle / "hermetic-tauri-prototype"
    fixture = pathlib.Path(tempfile.mkdtemp(prefix="hermetic-tauri-fault-", dir="/private/tmp"))
    database = fixture / "hermetic.sqlite3"
    captures = fixture / "captures"
    private = fixture / "private"
    operator_socket = private / "operator.sock"
    credential_file = private / "operator.credential"
    service = None
    windows = []
    environment = dict(os.environ, HERMETIC_OPERATOR_SOCKET=str(operator_socket),
                       HERMETIC_OPERATOR_CREDENTIAL_FILE=str(credential_file))
    if mode == "--ui-reply-loss":
        environment["HERMETIC_OPERATOR_RUNTIME_ROOT"] = str(fixture)
        environment["HERMETIC_OPERATOR_FAKE_SECRETS"] = "1"
        environment["HERMETIC_TAURI_FIXTURE_DROP_PLAN_REPLY_ONCE"] = "1"

    def socket_ready():
        if not operator_socket.is_socket() or not credential_file.is_file():
            return False
        try:
            with socket.socket(socket.AF_UNIX) as probe:
                probe.settimeout(0.2)
                probe.connect(str(operator_socket))
            return True
        except OSError:
            return False

    def start_service():
        nonlocal service
        service = subprocess.Popen([str(bridge), str(database), str(captures), "--fake-secrets",
                                    "--operator-socket", str(operator_socket),
                                    "--operator-credential-file", str(credential_file)],
                                   stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        wait_for(socket_ready, "operator socket")
        return credential_file.read_text()

    def stop_service():
        nonlocal service
        if service is not None:
            service.kill()
            service.wait(timeout=5)
            service = None

    def call(kind, *, key=None, drop_reply=False, **fields):
        request_id = str(uuid.uuid4())
        request = dict(type=kind, protocol_version=2, request_id=request_id,
                       credential=credential, idempotency_key=key or str(uuid.uuid4()), **fields)
        with socket.socket(socket.AF_UNIX) as connection:
            connection.settimeout(8)
            connection.connect(str(operator_socket))
            connection.sendall(json.dumps(request).encode() + b"\n")
            if drop_reply:
                connection.shutdown(socket.SHUT_WR)
                time.sleep(0.05)
                return None
            response = bytearray()
            while not response.endswith(b"\n"):
                chunk = connection.recv(65536)
                expect(chunk, f"operator socket closed during {kind}")
                response.extend(chunk)
        reply = json.loads(response)
        expect(reply.get("request_id") == request_id, f"mismatched {kind} reply")
        return reply

    def data(kind, **fields):
        reply = call(kind, **fields)
        expect(reply["ok"], f"{kind}: {reply.get('error')}")
        return reply["data"]

    def finished_run(version_id, environment_id):
        run = data("prepare_run", version_id=version_id,
                   environment_revision_id=environment_id, initial_cwd=str(fixture))
        data("approve", run_id=run["id"], operator_id="fixture", scope={"scope": "all"},
             expected_run_revision=run["revision"])
        wait_for(lambda: (snapshot := data("run_snapshot", run_id=run["id"]))["attempts"]
                 and snapshot["attempts"][0]["ended_at"], "completed attempt")
        snapshot = data("run_snapshot", run_id=run["id"])
        data("intent", run_id=run["id"], action="finish",
             expected_run_revision=snapshot["run"]["revision"])
        wait_for(lambda: data("run_snapshot", run_id=run["id"])["run"]["lifecycle"] == "finished",
                 "finished run")
        return run["id"]

    try:
        credential = start_service()
        ids = data("bootstrap_demo")
        receipt = data("submit_operator_version", project_id=ids["project_id"],
                       session_id=ids["session_id"], runbook_id=ids["runbook_id"],
                       markdown="# Concurrent fixture\n\n```bash hermetic:step id=one\nprintf 'fault fixture output\\n'\n```\n",
                       explanation="synthetic fault fixture", operator_id="fixture")["receipt"]
        version_id = receipt["version_id"]
        data("mark_reviewed", version_id=version_id, operator_id="fixture")

        if mode == "--ui-reply-loss":
            run_id = finished_run(version_id, ids["environment_revision_id"])
            marker = private / "tauri-plan-reply-dropped"
            windows = [subprocess.Popen([str(frontend)], env=environment)]
            print(f"reply-loss fixture root: {fixture}", flush=True)
            print(f"finished run for UI preview: {run_id}", flush=True)
            print("First window: open Retention and preview dependencies; the reply will be dropped once.", flush=True)
            windows[0].wait()
            expect(marker.is_file(), "the first UI did not exercise the one-shot reply drop")
            windows = [subprocess.Popen([str(frontend)], env=environment)]
            print("Second window: reopen Retention and retry the pending request with its original key.", flush=True)
            windows[0].wait()
            return

        windows = [subprocess.Popen([str(frontend)], env=environment) for _ in range(2)]
        time.sleep(1)
        expect(all(window.poll() is None for window in windows), "both packaged windows must open")

        run = data("prepare_run", version_id=version_id,
                   environment_revision_id=ids["environment_revision_id"], initial_cwd=str(fixture))
        approval = dict(run_id=run["id"], operator_id="fixture", scope={"scope": "all"},
                        expected_run_revision=run["revision"])
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            approvals = list(pool.map(lambda _: call("approve", **approval), range(2)))
        expect(sum(reply["ok"] for reply in approvals) == 1, f"competing approvals: {approvals}")
        expect(any("stale" in str(reply.get("error", "")).lower() or
                   "revision" in str(reply.get("error", "")).lower()
                   for reply in approvals if not reply["ok"]), "losing approval must report stale state")
        wait_for(lambda: (snapshot := data("run_snapshot", run_id=run["id"]))["attempts"]
                 and snapshot["attempts"][0]["ended_at"], "approved attempt")
        snapshot = data("run_snapshot", run_id=run["id"])
        expect(len(snapshot["attempts"]) == 1, "competing approvals dispatched twice")
        data("intent", run_id=run["id"], action="finish",
             expected_run_revision=snapshot["run"]["revision"])
        wait_for(lambda: data("run_snapshot", run_id=run["id"])["run"]["lifecycle"] == "finished",
                 "first run finish")
        print("competing approvals: one accepted, one stale, one attempt", flush=True)

        lost_key = str(uuid.uuid4())
        pair = dict(display_name="Lost reply fixture", project_ids=[ids["project_id"]])
        call("pair_client", key=lost_key, drop_reply=True, **pair)
        wait_for(lambda: len([client for client in data("clients")
                              if client["display_name"] == pair["display_name"]]) == 1,
                 "lost-reply client")
        recovered = call("pair_client", key=lost_key, **pair)
        expect(recovered["ok"], f"same-key lost-reply recovery: {recovered}")
        expect(len([client for client in data("clients")
                    if client["display_name"] == pair["display_name"]]) == 1,
               "lost reply duplicated client")
        conflicting = call("pair_client", key=lost_key, display_name="Changed request",
                           project_ids=[ids["project_id"]])
        expect(not conflicting["ok"] and "different command" in conflicting["error"],
               "changed request reused an effect key")
        print("lost reply: exact-key recovery produced one client", flush=True)

        client_id = recovered["data"]["client"]["id"]
        attempt_id = data("run_snapshot", run_id=run["id"])["attempts"][0]["id"]
        disclosure_request = {"client_id": client_id, "run_id": run["id"],
                              "selections": [{"attempt_id": attempt_id,
                                              "relative_byte_start": None,
                                              "relative_byte_end": None,
                                              "include_status_summary": True,
                                              "include_manual_intervals": False}]}
        preview = data("preview_disclosure", request=disclosure_request)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            release_future = pool.submit(call, "release_disclosure", request=disclosure_request,
                                         preview_digest=preview["preview_digest"])
            revoke_future = pool.submit(call, "revoke_client", client_id=client_id)
            release = release_future.result()
            revoke = revoke_future.result()
        expect(revoke["ok"], f"client revocation failed: {revoke}")
        expect(not release["ok"] or release["data"]["payload_sha256"] == preview["payload_sha256"],
               "racing release changed the previewed payload")
        records = data("disclosures", run_id=run["id"])
        expect(len(records) <= 1 and all(record["client_id"] == client_id and
                                         record["payload_sha256"] == preview["payload_sha256"]
                                         for record in records), "disclosure race broadened scope")
        denied = call("preview_disclosure", request=disclosure_request)
        expect(not denied["ok"], "revoked client still previews result content")
        print(f"disclosure/revocation race: {len(records)} exact snapshot(s), client revoked", flush=True)

        request = {"items": [{"run_id": run["id"], "mode": "output_only",
                              "delete_disclosures": False}]}
        first_plan = data("plan_cleanup", request=request)
        second_plan = data("plan_cleanup", request=request)
        expect(first_plan["plan_digest"] == second_plan["plan_digest"], "plans differed before change")
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            cleanups = list(pool.map(lambda _: call("confirm_cleanup", request=request,
                                                    plan_digest=first_plan["plan_digest"]), range(2)))
        expect(sum(reply["ok"] for reply in cleanups) == 1, f"competing cleanup: {cleanups}")
        expect(any("regenerate" in str(reply.get("error", "")) for reply in cleanups if not reply["ok"]),
               "losing cleanup must require a fresh plan")
        durable = data("deletion_jobs_for_plan", plan_digest=first_plan["plan_digest"])
        expect(len(durable) == 1 and durable[0]["state"] == "completed",
               f"cleanup job lookup: {durable}")
        print("competing cleanup: one completed job, one stale plan", flush=True)

        interactive = data("submit_operator_version", project_id=ids["project_id"],
                           session_id=ids["session_id"], runbook_id=ids["runbook_id"],
                           markdown="# Manual race\n\n```bash hermetic:step id=wait\n"
                                    "printf 'READY\\n'\nIFS= read -r answer\nsleep 2\n"
                                    "printf 'DONE\\n'\n```\n",
                           explanation="synthetic manual race", operator_id="fixture")["receipt"]["version_id"]
        data("mark_reviewed", version_id=interactive, operator_id="fixture")
        manual_run = data("prepare_run", version_id=interactive,
                          environment_revision_id=ids["environment_revision_id"],
                          initial_cwd=str(fixture))
        data("approve", run_id=manual_run["id"], operator_id="fixture",
             scope={"scope": "one", "step_id": "wait"},
             expected_run_revision=manual_run["revision"])
        wait_for(lambda: (snapshot := data("run_snapshot", run_id=manual_run["id"]))["attempts"]
                 and snapshot["attempts"][0]["lifecycle"] == "running", "interactive attempt")
        manual_revision = data("run_snapshot", run_id=manual_run["id"])["run"]["revision"]
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            gates = list(pool.map(lambda _: call("intent", run_id=manual_run["id"],
                                                 action="manual_on",
                                                 expected_run_revision=manual_revision), range(2)))
        expect(sum(reply["ok"] for reply in gates) == 1, f"competing manual gates: {gates}")
        enabled = data("run_snapshot", run_id=manual_run["id"])["run"]
        expect(enabled["manual_enabled"], "manual gate was not enabled")
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            off_future = pool.submit(call, "intent", run_id=manual_run["id"],
                                     action="manual_off", expected_run_revision=enabled["revision"])
            input_future = pool.submit(call, "human_input", run_id=manual_run["id"],
                                       bytes_base64="eAo=")
            off = off_future.result()
            racing_input = input_future.result()
        expect(off["ok"] and racing_input["ok"],
               f"manual gate/input race failed: {off}, {racing_input}")
        expect(not data("run_snapshot", run_id=manual_run["id"])["run"]["manual_enabled"],
               "manual gate remained open")
        blocked = call("human_input", run_id=manual_run["id"], bytes_base64="eQo=")
        expect(blocked["ok"], f"off-gate input transport failed: {blocked}")
        events = data("events_page", run_id=manual_run["id"], after_sequence=0, limit=100)["events"]
        expect(any(event["kind"] == "human_input_rejected" for event in events),
               "input after gate closure was not rejected")
        expect(sum(event["kind"] == "human_input_written" for event in events) <= 1,
               "manual race wrote more than the one in-gate input")
        print("manual gate/input race: one gate winner; later off-gate input rejected", flush=True)


        second_run = finished_run(version_id, ids["environment_revision_id"])
        second_request = {"items": [{"run_id": second_run, "mode": "output_only",
                                     "delete_disclosures": False}]}
        plan = data("plan_cleanup", request=second_request)
        expect(plan["estimated_reclaimable_bytes"] > 0, "restart plan lacks retained output")
        before = data("retention_pressure")["transcript_bytes"]
        stop_service()
        job_id = str(uuid.uuid4())
        with sqlite3.connect(database) as connection:
            connection.execute(
                "INSERT INTO deletion_jobs(id, plan_digest, plan_json, state, created_at) "
                "VALUES (?, ?, ?, 'confirmed', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                (job_id, plan["plan_digest"], json.dumps(plan)))
            connection.execute(
                "INSERT INTO deletion_job_items(job_id, ordinal, run_id, mode, delete_disclosures, state) "
                "VALUES (?, 0, ?, 'output_only', 0, 'pending')", (job_id, second_run))
        credential = start_service()
        def completed_job():
            job = data("deletion_job", job_id=job_id)
            return job if job["state"] == "completed" else None

        resumed = wait_for(completed_job, "resumed deletion job")
        after = data("retention_pressure")["transcript_bytes"]
        expect(after < before, f"restart cleanup retained bytes: {before} -> {after}")
        matches = data("deletion_jobs_for_plan", plan_digest=plan["plan_digest"])
        expect(any(job["id"] == job_id for job in matches), "plan lookup missed resumed job")
        print(f"restart: confirmed job {resumed['id']} completed; bytes {before} -> {after}", flush=True)

        print(f"fixture root: {fixture}", flush=True)
        print("two packaged windows remain open for UI reconciliation inspection", flush=True)
        while any(window.poll() is None for window in windows):
            time.sleep(0.2)
    finally:
        for window in windows:
            if window.poll() is None:
                window.terminate()
                try:
                    window.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    window.kill()
        stop_service()
        shutil.rmtree(fixture)


if __name__ == "__main__":
    main()
