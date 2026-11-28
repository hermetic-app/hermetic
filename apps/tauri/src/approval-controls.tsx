import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  pendingStoragePrefix,
  savedPending,
  type ApprovalScope as Scope,
  type EffectEnvelope as Envelope,
  type OperatorEffect as Effect,
  type PendingOperatorEffect as Pending,
  type RunSettings as Settings,
  type VersionBinding as Binding,
} from "./operator-effects";

type Step = { step_id: string; execution_sha256: string };
type Version = {
  id: string;
  source_sha256: string;
  suggested_initial_cwd?: string | null;
  steps: Step[];
};
type Run = {
  id: string;
  version_id: string;
  revision: number;
  lifecycle: string;
  advancement: string;
  settings: Settings;
};
type Attempt = { step_id: string };
type Environment = { id: string; name: string; current_revision_id: string };
const read = <T,>(request: object) => invoke<T>("operator_read", { request });
const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));
const splitNames = (text: string) =>
  text
    .split(/[,\n]/)
    .map((part) => part.trim())
    .filter(Boolean);

export function ApprovalControls({
  version,
  reviewed,
  projectId,
  runId,
  refresh,
  onRefresh,
  onSelectRun,
}: {
  version: Version;
  reviewed: boolean;
  projectId: string;
  runId: string;
  refresh: number;
  onRefresh: () => void;
  onSelectRun: (id: string) => void;
}) {
  const [environments, setEnvironments] = useState<Environment[]>([]);
  const [environmentId, setEnvironmentId] = useState("");
  const [cwd, setCwd] = useState(version.suggested_initial_cwd ?? "");
  const [privateHome, setPrivateHome] = useState(true);
  const [timeout, setTimeoutValue] = useState("");
  const [toolPaths, setToolPaths] = useState("");
  const [hostNames, setHostNames] = useState("");
  const [scopeKind, setScopeKind] = useState<"selected" | "all">("selected");
  const [selectedSteps, setSelectedSteps] = useState<string[]>(
    version.steps[0] ? [version.steps[0].step_id] : [],
  );
  const [targetRun, setTargetRun] = useState<Run | null>(null);
  const [attemptedStepIds, setAttemptedStepIds] = useState<string[]>([]);
  const [pending, setPending] = useState<Pending | null>(savedPending);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  useEffect(() => {
    let active = true;
    read<Environment[]>({ type: "environment_choices", project_id: projectId })
      .then((items) => {
        if (active) {
          setEnvironments(items);
          setEnvironmentId((current) =>
            items.some((item) => item.id === current) ? current : (items[0]?.id ?? ""),
          );
        }
      })
      .catch((reason) => {
        if (active) setStatus(`Environment list unavailable: ${errorText(reason)}`);
      });
    return () => {
      active = false;
    };
  }, [projectId]);

  useEffect(() => {
    let active = true;
    setTargetRun(null);
    setAttemptedStepIds([]);
    if (runId)
      read<{ run: Run; attempts: Attempt[] }>({ type: "run_snapshot", run_id: runId })
        .then((snapshot) => {
          if (active && snapshot.run.version_id === version.id) {
            setTargetRun(snapshot.run);
            setAttemptedStepIds(snapshot.attempts.map((attempt) => attempt.step_id));
          }
        })
        .catch((reason) => {
          if (active) setStatus(`Run snapshot unavailable: ${errorText(reason)}`);
        });
    return () => {
      active = false;
    };
  }, [runId, version.id, refresh]);

  useEffect(() => {
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(pendingStoragePrefix)) setPending(savedPending());
    };
    window.addEventListener("storage", update);
    return () => window.removeEventListener("storage", update);
  }, []);

  const binding: Binding = {
    source_sha256: version.source_sha256,
    ordered_steps: version.steps.map((step) => ({
      step_id: step.step_id,
      execution_sha256: step.execution_sha256,
    })),
  };
  const environment = environments.find((item) => item.id === environmentId);
  const availableSteps = version.steps.filter((step) => !attemptedStepIds.includes(step.step_id));
  const pendingOtherVersion =
    pending && "version_id" in pending.request && pending.request.version_id !== version.id;

  async function send(effect: Pending) {
    setBusy(true);
    setStatus(`${effect.label}…`);
    try {
      const response = await invoke<Envelope>("operator_effect", {
        request: effect.request,
        idempotencyKey: effect.key,
      });
      if (!response.ok) {
        const message = response.error ?? "Operator action was rejected";
        setStatus(
          `${message} Inspect durable state before creating another request; a reported error can follow a partial effect.`,
        );
        return;
      }
      window.localStorage.removeItem(pendingStoragePrefix + effect.key);
      setPending(savedPending());
      setStatus(`${effect.label} completed.`);
      if (effect.request.type === "prepare_run") {
        const run = response.data as Run;
        setTargetRun(run);
        setAttemptedStepIds([]);
        onSelectRun(run.id);
      }
      onRefresh();
    } catch (reason) {
      setStatus(
        `${effect.label} response unavailable: ${errorText(reason)}. Retry this same request or inspect durable state; do not create a new effect key automatically.`,
      );
    } finally {
      setBusy(false);
    }
  }

  function begin(request: Effect, label: string) {
    if (pending || busy) return;
    const effect = { key: crypto.randomUUID(), label, request };
    try {
      window.localStorage.setItem(pendingStoragePrefix + effect.key, JSON.stringify(effect));
      setPending(effect);
      void send(effect);
    } catch (reason) {
      setStatus(`Could not persist the effect key: ${errorText(reason)}`);
    }
  }

  function clearAfterInspection() {
    if (
      !window.confirm(
        "Only clear this request after inspecting the current version and run history. A new key could repeat an effect whose reply was lost. Continue?",
      )
    )
      return;
    if (!pending) return;
    window.localStorage.removeItem(pendingStoragePrefix + pending.key);
    setPending(savedPending());
    setStatus(
      "Pending request cleared after inspection. Refresh durable state before acting again.",
    );
    onRefresh();
  }

  function prepare() {
    if (!environment || !cwd.trim()) return;
    const parsedTimeout = timeout.trim() ? Number(timeout) : null;
    if (parsedTimeout !== null && (!Number.isSafeInteger(parsedTimeout) || parsedTimeout <= 0)) {
      setStatus("Timeout must be a positive number of milliseconds.");
      return;
    }
    begin(
      {
        type: "prepare_run",
        version_id: version.id,
        expected_version: binding,
        environment_revision_id: environment.current_revision_id,
        initial_cwd: cwd.trim(),
        timeout_ms: parsedTimeout,
        private_home: privateHome,
        tool_search_paths: splitNames(toolPaths),
        host_passthrough_names: splitNames(hostNames),
      },
      "Prepare run",
    );
  }

  function approve() {
    if (!targetRun || targetRun.version_id !== version.id) return;
    const orderedSelected = availableSteps
      .filter((step) => selectedSteps.includes(step.step_id))
      .map((step) => step.step_id);
    if (scopeKind === "selected" && !orderedSelected.length) {
      setStatus("Choose at least one step.");
      return;
    }
    const scope: Scope =
      scopeKind === "all"
        ? { scope: "all" }
        : orderedSelected.length === 1
          ? { scope: "one", step_id: orderedSelected[0] }
          : { scope: "selected", step_ids: orderedSelected };
    begin(
      {
        type: "approve",
        run_id: targetRun.id,
        expected_run_revision: targetRun.revision,
        expected_version_id: version.id,
        expected_settings: targetRun.settings,
        scope,
      },
      "Approve exact scope",
    );
  }

  return (
    <section className="approval-panel" aria-label="Review and approval">
      <div className="content-note">
        Operator actions use the inspected immutable source and ordered execution hashes. Every
        effect keeps one request key through retries.
      </div>
      {pending && (
        <div className="observation-alert">
          <strong>{pending.label} has an unresolved request.</strong>{" "}
          {pendingOtherVersion
            ? "It belongs to another selected version. Return there or inspect its durable state."
            : "Retry with the same key or inspect the current state."}
          <div className="approval-actions">
            <button disabled={busy} onClick={() => void send(pending)}>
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
      <div className="approval-section">
        <h3>1. Review immutable version</h3>
        <p>
          Source SHA-256 <code>{version.source_sha256}</code> · {version.steps.length} executable
          steps
        </p>
        <button
          disabled={busy || !!pending || reviewed}
          onClick={() =>
            begin(
              { type: "mark_reviewed", version_id: version.id, expected_version: binding },
              "Mark reviewed",
            )
          }
        >
          {reviewed ? "Reviewed" : "Mark inspected version reviewed"}
        </button>
      </div>
      <div className="approval-section">
        <h3>2. Prepare run</h3>
        <p>
          The controller uses Bash <code>/bin/bash --noprofile --norc -i</code>. Review each setting
          before preparing.
        </p>
        <label>
          Environment revision
          <select value={environmentId} onChange={(event) => setEnvironmentId(event.target.value)}>
            {environments.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name} · {item.current_revision_id.slice(0, 8)}
              </option>
            ))}
          </select>
        </label>
        {environment && (
          <p>
            Exact revision: <code>{environment.current_revision_id}</code>
          </p>
        )}
        {!environments.length && (
          <p>
            No environment is available for this project. Open Environments in the sidebar to create
            one.
          </p>
        )}
        <label>
          Initial working directory
          <input
            value={cwd}
            onChange={(event) => setCwd(event.target.value)}
            placeholder="Absolute path"
          />
        </label>
        <label>
          Timeout in milliseconds, optional
          <input
            value={timeout}
            onChange={(event) => setTimeoutValue(event.target.value)}
            inputMode="numeric"
          />
        </label>
        <label className="approval-check">
          <input
            type="checkbox"
            checked={privateHome}
            onChange={(event) => setPrivateHome(event.target.checked)}
          />{" "}
          Private home
        </label>
        <label>
          Tool search paths, comma or newline separated
          <textarea
            value={toolPaths}
            onChange={(event) => setToolPaths(event.target.value)}
            rows={2}
          />
        </label>
        <label>
          Host passthrough names, comma or newline separated
          <textarea
            value={hostNames}
            onChange={(event) => setHostNames(event.target.value)}
            rows={2}
          />
        </label>
        <button
          disabled={busy || !!pending || !reviewed || !environment || !cwd.trim()}
          onClick={prepare}
        >
          Prepare inspected version
        </button>
      </div>
      <div className="approval-section">
        <h3>3. Approve exact scope</h3>
        {targetRun ? (
          <>
            <p>
              Run <code>{targetRun.id}</code> · revision {targetRun.revision} ·{" "}
              {targetRun.lifecycle}
            </p>
            <p>
              Version <code>{targetRun.version_id}</code> · environment{" "}
              <code>{targetRun.settings.environment_revision_id}</code>
            </p>
            <p>
              Shell{" "}
              <code>
                {targetRun.settings.shell_path} {targetRun.settings.shell_flags.join(" ")}
              </code>{" "}
              · observed {targetRun.settings.shell_version}
            </p>
            <p>
              Cwd <code>{targetRun.settings.initial_cwd}</code> · timeout{" "}
              {targetRun.settings.timeout_ms ?? "none"} · private home{" "}
              {String(targetRun.settings.private_home)}
            </p>
            <p>
              Tool paths {targetRun.settings.tool_search_paths.join(", ") || "none"} · host names{" "}
              {targetRun.settings.host_passthrough_names.join(", ") || "none"}
            </p>
            <label className="approval-check">
              <input
                type="radio"
                name="approval-scope"
                checked={scopeKind === "selected"}
                onChange={() => setScopeKind("selected")}
              />{" "}
              Selected steps
            </label>
            {availableSteps.map((step) => (
              <label className="approval-check" key={step.step_id}>
                <input
                  type="checkbox"
                  disabled={scopeKind !== "selected"}
                  checked={selectedSteps.includes(step.step_id)}
                  onChange={(event) =>
                    setSelectedSteps((current) =>
                      event.target.checked
                        ? [...current, step.step_id]
                        : current.filter((id) => id !== step.step_id),
                    )
                  }
                />{" "}
                {step.step_id} · {step.execution_sha256.slice(0, 16)}…
              </label>
            ))}
            {attemptedStepIds.length > 0 && (
              <p>
                Steps with prior attempts are omitted here. Inspect Run history for their outcomes.
              </p>
            )}
            <label className="approval-check">
              <input
                type="radio"
                name="approval-scope"
                disabled={attemptedStepIds.length > 0}
                checked={scopeKind === "all"}
                onChange={() => setScopeKind("all")}
              />{" "}
              Whole runbook in document order
            </label>
            <p>
              Host <code>{targetRun.settings.host_id}</code> · disposable{" "}
              {String(targetRun.settings.synthetic_disposable)}
            </p>
            <button
              disabled={
                busy ||
                !!pending ||
                !reviewed ||
                !availableSteps.length ||
                (scopeKind === "all" && attemptedStepIds.length > 0) ||
                targetRun.advancement !== "awaiting_approval" ||
                !["created", "active"].includes(targetRun.lifecycle)
              }
              onClick={approve}
            >
              Approve exact scope
            </button>
          </>
        ) : (
          <p>Select a prepared run from Run history, or prepare one above.</p>
        )}
      </div>
    </section>
  );
}
