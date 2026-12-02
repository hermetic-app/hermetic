import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./steps-workflow.css";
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

type Step = {
  step_id: string;
  ordinal: number;
  execution_text: string;
  execution_sha256: string;
};
type Version = {
  id: string;
  source_sha256: string;
  suggested_initial_cwd?: string | null;
  steps: Step[];
  findings: { severity: string; message: string }[];
};
type Run = {
  id: string;
  version_id: string;
  revision: number;
  lifecycle: string;
  advancement: string;
  finished_at: string | null;
  settings: Settings;
};
type Attempt = { step_id: string };
type Environment = { id: string; name: string; current_revision_id: string };
type ProjectShellSettings = {
  revision: number;
  tool_search_paths: string[];
  host_passthrough_names: string[];
};
const read = <T,>(request: object) => invoke<T>("operator_read", { request });
const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function ApprovalControls({
  version,
  reviewed,
  projectId,
  runId,
  refresh,
  onRefresh,
  onSelectRun,
  onApproved,
}: {
  version: Version;
  reviewed: boolean;
  projectId: string;
  runId: string;
  refresh: number;
  onRefresh: () => void;
  onSelectRun: (id: string) => void;
  onApproved: (id: string) => void;
}) {
  const [environments, setEnvironments] = useState<Environment[]>([]);
  const [environmentId, setEnvironmentId] = useState("");
  const [cwd, setCwd] = useState(version.suggested_initial_cwd ?? "");
  const [privateHome, setPrivateHome] = useState(false);
  const [timeout, setTimeoutValue] = useState("");
  const [shellSettings, setShellSettings] = useState<ProjectShellSettings | null>(null);
  const [selectedSteps, setSelectedSteps] = useState<string[]>(
    version.steps.map((step) => step.step_id),
  );
  const [targetRun, setTargetRun] = useState<Run | null>(null);
  const [attemptedStepIds, setAttemptedStepIds] = useState<string[]>([]);
  const [pending, setPending] = useState<Pending | null>(savedPending);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const prepareSectionRef = useRef<HTMLDivElement>(null);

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
    setShellSettings(null);
    read<ProjectShellSettings>({ type: "project_shell_settings", project_id: projectId })
      .then((settings) => {
        if (active) setShellSettings(settings);
      })
      .catch((reason) => {
        if (active) setStatus(`Project Shell settings unavailable: ${errorText(reason)}`);
      });
    return () => {
      active = false;
    };
  }, [projectId, refresh]);

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    setTargetRun(null);
    setAttemptedStepIds([]);
    async function pollRun() {
      if (!runId) return;
      let pollAgain = false;
      try {
        const snapshot = await read<{ run: Run; attempts: Attempt[] }>({
          type: "run_snapshot",
          run_id: runId,
        });
        if (active && snapshot.run.version_id === version.id) {
          setTargetRun(snapshot.run);
          setAttemptedStepIds(snapshot.attempts.map((attempt) => attempt.step_id));
          setStatus((current) => (current.startsWith("Run snapshot unavailable:") ? "" : current));
          pollAgain = !snapshot.run.finished_at;
        }
      } catch (reason) {
        if (active) {
          setStatus(`Run snapshot unavailable: ${errorText(reason)}. Retrying…`);
          pollAgain = true;
        }
      } finally {
        if (active && pollAgain) {
          timer = window.setTimeout(pollRun, 1500);
        }
      }
    }
    if (runId) void pollRun();
    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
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
  const selectedAvailableSteps = availableSteps.filter((step) =>
    selectedSteps.includes(step.step_id),
  );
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
      if (effect.request.type === "approve") onApproved(effect.request.run_id);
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
    if (!environment || !cwd.trim() || !shellSettings) return;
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
        expected_shell_settings_revision: shellSettings.revision,
      },
      "Prepare run",
    );
  }

  function approve() {
    if (!targetRun || targetRun.version_id !== version.id) return;
    const orderedSelected = selectedAvailableSteps.map((step) => step.step_id);
    if (!orderedSelected.length) {
      setStatus("Choose at least one step.");
      return;
    }
    const wholeRunbook =
      attemptedStepIds.length === 0 && orderedSelected.length === version.steps.length;
    const scope: Scope = wholeRunbook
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

  function runAgain() {
    if (!targetRun) return;
    const matchingEnvironment = environments.find(
      (item) => item.current_revision_id === targetRun.settings.environment_revision_id,
    );
    setEnvironmentId(matchingEnvironment?.id ?? "");
    setCwd(targetRun.settings.initial_cwd);
    setTimeoutValue(targetRun.settings.timeout_ms?.toString() ?? "");
    setPrivateHome(targetRun.settings.private_home);
    setSelectedSteps(version.steps.map((step) => step.step_id));
    setStatus(
      matchingEnvironment
        ? "Previous run settings copied for review. Prepare and approve the separate run explicitly."
        : "The previous environment revision is no longer current. Choose an environment, then review the copied settings before preparing.",
    );
    onSelectRun("");
    window.requestAnimationFrame(() =>
      prepareSectionRef.current?.scrollIntoView({ behavior: "smooth", block: "start" }),
    );
  }

  return (
    <section className="approval-panel" aria-label="Review and approval">
      {targetRun && ["active", "finished", "interrupted"].includes(targetRun.lifecycle) && (
        <div className="steps-run-summary">
          <div>
            <strong>Run {targetRun.id.slice(0, 8).toUpperCase()}</strong>
            <span>{targetRun.lifecycle.replaceAll("_", " ")}</span>
            {targetRun.lifecycle !== "active" && (
              <p>Review the settings below before preparing and approving a new run.</p>
            )}
          </div>
          {targetRun.lifecycle !== "active" && (
            <button disabled={busy || !!pending} onClick={runAgain}>
              Run again as new run…
            </button>
          )}
        </div>
      )}
      <div className="steps-selection">
        <div className="steps-selection-bar">
          <label>
            <input
              type="checkbox"
              checked={
                availableSteps.length > 0 && selectedAvailableSteps.length === availableSteps.length
              }
              disabled={!availableSteps.length || busy || !!pending}
              onChange={(event) =>
                setSelectedSteps(
                  event.target.checked ? availableSteps.map((step) => step.step_id) : [],
                )
              }
            />{" "}
            Select all available steps
          </label>
          <span>
            {selectedAvailableSteps.length} of {availableSteps.length} selected
          </span>
        </div>
        {version.steps.length ? (
          version.steps.map((step) => (
            <article className="step-card" key={step.step_id}>
              <div className="step-heading">
                <label className="steps-card-select">
                  <input
                    type="checkbox"
                    checked={
                      selectedSteps.includes(step.step_id) &&
                      !attemptedStepIds.includes(step.step_id)
                    }
                    disabled={busy || !!pending || attemptedStepIds.includes(step.step_id)}
                    onChange={(event) =>
                      setSelectedSteps((current) =>
                        event.target.checked
                          ? [...current, step.step_id]
                          : current.filter((id) => id !== step.step_id),
                      )
                    }
                  />{" "}
                  <span className="step-index">{String(step.ordinal + 1).padStart(2, "0")}</span>
                  <strong>{step.step_id}</strong>
                </label>
                <span>{attemptedStepIds.includes(step.step_id) ? "ATTEMPTED" : "BASH"}</span>
              </div>
              <pre>{step.execution_text}</pre>
              <footer>Execution SHA-256 {step.execution_sha256.slice(0, 20)}…</footer>
            </article>
          ))
        ) : (
          <div className="empty-panel">No executable steps in this version.</div>
        )}
        {version.findings.map((finding, index) => (
          <div className={`finding ${finding.severity}`} key={index}>
            {finding.severity}: {finding.message}
          </div>
        ))}
      </div>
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
      <div className="approval-section" ref={prepareSectionRef}>
        <h3>2. Prepare run</h3>
        <p>
          The controller uses Bash <code>/bin/bash --noprofile --norc -i</code>. Review each setting
          before preparing.
        </p>
        <label>
          Environment revision
          <select value={environmentId} onChange={(event) => setEnvironmentId(event.target.value)}>
            <option value="">Choose an environment</option>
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
        {shellSettings ? (
          <p>
            Project Shell settings · tool paths{" "}
            {shellSettings.tool_search_paths.join(", ") || "none"}
            {" · "}host passthrough names{" "}
            {shellSettings.host_passthrough_names.join(", ") || "none"}
          </p>
        ) : (
          <p>Loading project Shell settings…</p>
        )}
        <button
          disabled={busy || !!pending || !reviewed || !environment || !cwd.trim() || !shellSettings}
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
            <p>
              {selectedAvailableSteps.length} available steps selected above for this approval.
              {attemptedStepIds.length === 0 &&
                selectedAvailableSteps.length === version.steps.length &&
                " This approves the whole runbook in document order."}
            </p>
            {attemptedStepIds.length > 0 && (
              <p>
                Steps with prior attempts are omitted here. Their outcomes appear in the run details
                below.
              </p>
            )}
            {attemptedStepIds.length > 0 && !availableSteps.length && (
              <p>
                Every step has an attempt in this run. Normal approval cannot repeat it here. Retry
                a failed step from Operator controls during a failure pause, or prepare a new run
                from this version to run the steps again.
              </p>
            )}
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
                !selectedAvailableSteps.length ||
                targetRun.advancement !== "awaiting_approval" ||
                !["created", "active"].includes(targetRun.lifecycle)
              }
              onClick={approve}
            >
              Approve selected steps and run
            </button>
            <p>
              Run status: {targetRun.lifecycle.replaceAll("_", " ")}
              {!["finished", "interrupted"].includes(targetRun.lifecycle) && (
                <> · {targetRun.advancement.replaceAll("_", " ")}</>
              )}
            </p>
          </>
        ) : (
          <>
            <p>Prepare a run above to approve selected steps.</p>
            <button disabled>Approve selected steps and run</button>
          </>
        )}
      </div>
    </section>
  );
}
