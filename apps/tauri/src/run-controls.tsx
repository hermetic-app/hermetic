import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  pendingStoragePrefix,
  savedPending,
  type EffectEnvelope,
  type IntentAction,
  type OperatorEffect,
  type PendingOperatorEffect,
} from "./operator-effects";
import "./run-controls.css";

type Run = {
  id: string;
  revision: number;
  lifecycle: string;
  advancement: string;
  controller_readiness: string;
  manual_enabled: boolean;
};
type Attempt = { step_id: string; lifecycle: string; outcome: string | null };

const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function RunControls({
  run,
  attempts,
  offline,
  onRestart,
}: {
  run: Run;
  attempts: Attempt[];
  offline: boolean;
  onRestart: () => void;
}) {
  const [pending, setPending] = useState<PendingOperatorEffect | null>(savedPending);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  useEffect(() => {
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(pendingStoragePrefix)) setPending(savedPending());
    };
    window.addEventListener("storage", update);
    return () => window.removeEventListener("storage", update);
  }, []);

  useEffect(() => {
    if (run.lifecycle === "finished") setStatus("Run finished.");
    if (run.lifecycle === "interrupted")
      setStatus("Run interrupted; inspect its attempts and retained output.");
  }, [run.lifecycle]);

  const active = run.lifecycle === "active";
  const ready = ["ready", "executing"].includes(run.controller_readiness);
  const attemptRunning = attempts.some((attempt) => attempt.lifecycle === "running");
  const failedStep = [...attempts]
    .reverse()
    .find((attempt) =>
      ["failed", "cancelled", "timed_out"].includes(attempt.outcome ?? ""),
    )?.step_id;
  const canAct = active && !offline && !busy && !pending;
  const pausedManual = run.advancement === "paused_manual";
  const pausedFailure = run.advancement === "paused_failure";
  const canResume =
    (pausedManual && !run.manual_enabled) ||
    (run.advancement === "paused_unknown" &&
      run.controller_readiness === "ready" &&
      !run.manual_enabled);
  const runPending = pending && "run_id" in pending.request && pending.request.run_id === run.id;

  async function send(effect: PendingOperatorEffect) {
    setBusy(true);
    setStatus(`${effect.label}…`);
    try {
      const response = await invoke<EffectEnvelope>("operator_effect", {
        request: effect.request,
        idempotencyKey: effect.key,
      });
      if (!response.ok) {
        setStatus(
          `${response.error ?? "Operator action was rejected"}. Inspect durable state before making a new request; the effect may have acted.`,
        );
        return;
      }
      window.localStorage.removeItem(pendingStoragePrefix + effect.key);
      setPending(savedPending());
      setStatus(`${effect.label} accepted. Waiting for the next run snapshot…`);
    } catch (reason) {
      setStatus(
        `${effect.label} response unavailable: ${errorText(reason)}. Retry the same request or inspect durable state.`,
      );
    } finally {
      setBusy(false);
    }
  }

  function begin(request: OperatorEffect, label: string) {
    if (!canAct) return;
    const existing = savedPending();
    if (existing) {
      setPending(existing);
      return;
    }
    const effect = { key: crypto.randomUUID(), label, request };
    try {
      window.localStorage.setItem(pendingStoragePrefix + effect.key, JSON.stringify(effect));
      setPending(effect);
      void send(effect);
    } catch (reason) {
      setStatus(`Could not save the effect key: ${errorText(reason)}`);
    }
  }

  function intent(action: IntentAction, label: string, confirm?: string) {
    if (confirm && !window.confirm(confirm)) return;
    begin({ type: "intent", run_id: run.id, expected_run_revision: run.revision, action }, label);
  }

  function clearAfterInspection() {
    if (
      !pending ||
      !window.confirm(
        "Inspect the current run state before clearing this request. A new key could repeat an effect whose reply was lost. Continue?",
      )
    )
      return;
    window.localStorage.removeItem(pendingStoragePrefix + pending.key);
    setPending(savedPending());
    setStatus(
      "Pending request cleared after inspection. Refresh durable state before acting again.",
    );
  }

  return (
    <section className="run-controls" aria-label="Run controls">
      <div className="run-controls-heading">
        <strong>Operator controls</strong>
        <span>
          Revision {run.revision} · {run.controller_readiness.replaceAll("_", " ")}
        </span>
      </div>
      <p className="run-controls-state">
        {run.manual_enabled
          ? "Manual input enabled · off script"
          : pausedManual
            ? "Manual input off · explicit resume required"
            : run.advancement.replaceAll("_", " ")}
      </p>
      {pending && (
        <div className="observation-alert">
          <strong>{pending.label} has an unresolved request.</strong>{" "}
          {runPending
            ? "Retry its original key or inspect this run before clearing it."
            : "It belongs to another version or run. Resolve it before another operator action."}
          <div className="run-control-buttons">
            <button disabled={busy || offline} onClick={() => void send(pending)}>
              Retry same request
            </button>
            <button disabled={busy} onClick={clearAfterInspection}>
              Clear after inspection
            </button>
          </div>
        </div>
      )}
      {status && (
        <div className="observation-note" role="status">
          {status}
        </div>
      )}
      <label className="manual-toggle">
        <input
          type="checkbox"
          checked={run.manual_enabled}
          disabled={!canAct || !ready}
          onChange={(event) =>
            intent(
              event.target.checked ? "manual_on" : "manual_off",
              event.target.checked ? "Enable manual input" : "Disable manual input",
            )
          }
        />{" "}
        Enable off-script keyboard and paste input
      </label>
      <p className="run-controls-help">
        The service controls the gate. Turning it off pauses advancement until you choose Continue
        automated run. The terminal sends only direct keyboard and paste input through the
        human-input path.
      </p>
      <div className="run-control-buttons">
        {canResume && (
          <button disabled={!canAct} onClick={() => intent("resume", "Continue automated run")}>
            Continue automated run
          </button>
        )}
        {attemptRunning && (
          <button disabled={!canAct} onClick={() => intent("cancel", "Cancel active step")}>
            Cancel step
          </button>
        )}
        {pausedFailure && (
          <>
            <button
              disabled={!canAct || !failedStep}
              onClick={() =>
                failedStep &&
                begin(
                  {
                    type: "retry",
                    run_id: run.id,
                    expected_run_revision: run.revision,
                    step_id: failedStep,
                  },
                  `Retry ${failedStep}`,
                )
              }
            >
              Retry failed step
            </button>
            <button disabled={!canAct} onClick={() => intent("continue", "Continue after failure")}>
              Continue
            </button>
            <button disabled={!canAct} onClick={() => intent("skip", "Skip next step")}>
              Skip next step
            </button>
          </>
        )}
        {active && run.advancement === "awaiting_approval" && !attemptRunning && (
          <button disabled={!canAct} onClick={() => intent("finish", "Finish run")}>
            Finish run
          </button>
        )}
        {active && (
          <button disabled={offline || busy || !!pending} onClick={onRestart}>
            Restart as new run…
          </button>
        )}
        {active && (
          <button
            disabled={!canAct}
            onClick={() =>
              intent(
                "terminate",
                "Terminate shell",
                "Terminate this run's shell? Its current attempt may be interrupted.",
              )
            }
          >
            Terminate shell
          </button>
        )}
        {active && (
          <button
            className="danger"
            disabled={!canAct}
            onClick={() =>
              intent(
                "force_kill",
                "Force kill shell",
                "Force kill this run's shell? Use this only when normal termination cannot complete.",
              )
            }
          >
            Force kill
          </button>
        )}
      </div>
      {active && (
        <p className="run-controls-help">
          Restart opens Steps to prepare a separate run from the inspected version. Review its
          settings before preparing; it never retries this run in place.
        </p>
      )}
    </section>
  );
}
