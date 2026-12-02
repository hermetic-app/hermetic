import { useEffect, useRef, useState, type KeyboardEvent } from "react";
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
import "./client-confirmation.css";

type Run = {
  id: string;
  revision: number;
  lifecycle: string;
  advancement: string;
  controller_readiness: string;
  manual_enabled: boolean;
};
type Attempt = { step_id: string; lifecycle: string; outcome: string | null };
type Confirmation = {
  action: "terminate" | "force_kill";
  runId: string;
  revision: number;
};

const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function RunControls({
  run,
  attempts,
  offline,
}: {
  run: Run;
  attempts: Attempt[];
  offline: boolean;
}) {
  const [pending, setPending] = useState<PendingOperatorEffect | null>(savedPending);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
  const confirmCancelRef = useRef<HTMLButtonElement>(null);
  const confirmActionRef = useRef<HTMLButtonElement>(null);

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

  useEffect(() => {
    if (!confirmation) return;
    const previousFocus = document.activeElement;
    confirmCancelRef.current?.focus();
    return () => {
      if (previousFocus instanceof HTMLElement) previousFocus.focus();
    };
  }, [confirmation]);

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
  const finishAvailable =
    active &&
    run.controller_readiness === "ready" &&
    !attemptRunning &&
    ["awaiting_approval", "paused_failure"].includes(run.advancement);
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

  function intent(action: IntentAction, label: string) {
    begin({ type: "intent", run_id: run.id, expected_run_revision: run.revision, action }, label);
  }

  function handleConfirmationKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      setConfirmation(null);
    } else if (event.key === "Tab") {
      if (confirmActionRef.current?.disabled) {
        event.preventDefault();
        confirmCancelRef.current?.focus();
      } else if (event.shiftKey && document.activeElement === confirmCancelRef.current) {
        event.preventDefault();
        confirmActionRef.current?.focus();
      } else if (!event.shiftKey && document.activeElement === confirmActionRef.current) {
        event.preventDefault();
        confirmCancelRef.current?.focus();
      }
    }
  }

  function confirmTermination() {
    const selected = confirmation;
    setConfirmation(null);
    if (
      !selected ||
      !canAct ||
      !attemptRunning ||
      selected.runId !== run.id ||
      selected.revision !== run.revision
    )
      return;
    intent(
      selected.action,
      selected.action === "terminate" ? "Terminate foreground job" : "Force kill shell",
    );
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
        {["finished", "interrupted"].includes(run.lifecycle)
          ? `Run ${run.lifecycle}`
          : run.manual_enabled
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
      {run.advancement === "paused_unknown" && canResume && (
        <p className="run-controls-help">
          Continue automated run clears this cancellation pause without starting another step. You
          can then Finish run to leave later steps unattempted.
        </p>
      )}
      {finishAvailable && (
        <p className="run-controls-help">
          {run.manual_enabled
            ? "Turn off manual input before finishing this run."
            : "Finish run closes this shell now. Steps that have not run remain unattempted."}
        </p>
      )}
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
        {finishAvailable && (
          <button
            disabled={!canAct || run.manual_enabled}
            onClick={() => intent("finish", "Finish run")}
          >
            Finish run
          </button>
        )}
        {active && attemptRunning && (
          <button
            disabled={!canAct}
            onClick={() =>
              setConfirmation({ action: "terminate", runId: run.id, revision: run.revision })
            }
          >
            Terminate foreground job
          </button>
        )}
        {active && attemptRunning && (
          <button
            className="danger"
            disabled={!canAct}
            onClick={() =>
              setConfirmation({ action: "force_kill", runId: run.id, revision: run.revision })
            }
          >
            Force kill
          </button>
        )}
      </div>
      {confirmation && (
        <div className="client-confirm-backdrop">
          <div
            className="client-confirm-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="run-confirm-title"
            aria-describedby="run-confirm-description"
            onKeyDown={handleConfirmationKeyDown}
          >
            <h3 id="run-confirm-title">
              {confirmation.action === "terminate"
                ? "Terminate foreground job?"
                : "Force kill shell?"}
            </h3>
            <p id="run-confirm-description">
              {confirmation.action === "terminate"
                ? "Send SIGTERM to the active step's foreground process group. Some commands may keep running; use Force kill if it does not stop. If the shell remains open, Finish run closes it without running more steps."
                : "Send SIGKILL to the foreground job and shell. The run will be interrupted; use this only if ordinary cancellation or termination cannot complete."}
            </p>
            <div className="run-control-buttons client-actions">
              <button ref={confirmCancelRef} onClick={() => setConfirmation(null)}>
                Cancel
              </button>
              <button
                ref={confirmActionRef}
                className="danger"
                disabled={
                  !canAct ||
                  !attemptRunning ||
                  confirmation.runId !== run.id ||
                  confirmation.revision !== run.revision
                }
                onClick={confirmTermination}
              >
                {confirmation.action === "terminate" ? "Terminate job" : "Force kill shell"}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
