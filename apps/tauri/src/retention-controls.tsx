import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./retention-controls.css";
import {
  bytesToMegabytes,
  formatMegabytes,
  policyBytesFromMegabytes,
  stepMegabytes,
} from "./retention-size";

type Run = { id: string; lifecycle: string; created_at: string; capture_state: string };
type Settings = {
  maximum_age_days: number | null;
  transcript_soft_limit_bytes: number;
  per_run_warning_bytes: number;
  free_space_warning_bytes: number;
  max_attempt_output_bytes: number;
};
type Pressure = {
  transcript_bytes: number;
  over_soft_limit: boolean;
  oversized_run_count: number;
  free_space_available_bytes: number | null;
  below_free_space_warning: boolean;
  cleanup_required: boolean;
  automatic_deletion: boolean;
};
type CleanupItem = {
  run_id: string;
  mode: "output_only" | "full_record";
  delete_disclosures: boolean;
};
type CleanupRequest = { items: CleanupItem[] };
type ItemPreview = CleanupItem & {
  active_protected: boolean;
  run_revision: number;
  version_id: string;
  version_preserved: boolean;
  transcript_chunks: number;
  transcript_bytes: number;
  disclosure_count: number;
  disclosure_bytes: number;
  secure_reference_count: number;
  keychain_entries_may_be_shared: boolean;
  external_keychain_entries_deleted: boolean;
  estimated_reclaimable_bytes: number;
};
type Plan = { items: ItemPreview[]; estimated_reclaimable_bytes: number; plan_digest: string };
type Job = { id: string; plan_digest: string; state: string; error: string | null };
type Effect =
  | { type: "update_retention_settings"; settings: Settings }
  | { type: "plan_cleanup"; request: CleanupRequest }
  | { type: "confirm_cleanup"; request: CleanupRequest; plan_digest: string };
type Pending = { key: string; label: string; project_id?: string; request: Effect };
type Envelope = { ok: boolean; data?: unknown; error?: string };

const prefix = "hermetic.pendingRetentionEffect.v1:";
const jobKey = (projectId: string) => `hermetic.lastDeletionJob.v1:${projectId}`;
const read = <T,>(request: object) => invoke<T>("operator_read", { request });
const errorText = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason));

function savedPending(): Pending | null {
  try {
    for (let index = 0; index < localStorage.length; index++) {
      const key = localStorage.key(index);
      if (key?.startsWith(prefix)) {
        const raw = localStorage.getItem(key);
        if (raw) return JSON.parse(raw) as Pending;
      }
    }
  } catch {
    return null;
  }
  return null;
}

function positive(text: string): number | null {
  const value = Number(text);
  return /^\d+$/.test(text.trim()) && Number.isSafeInteger(value) && value > 0 ? value : null;
}

function MegabyteField({
  label,
  value,
  onChange,
  disabled,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}) {
  const lower = stepMegabytes(value, -1);
  const higher = stepMegabytes(value, 1);
  return (
    <label>
      {label}
      <div className="retention-size-control">
        <input
          type="text"
          inputMode="numeric"
          value={value}
          disabled={disabled}
          onChange={(event) => onChange(event.target.value)}
        />
        <span className="retention-size-unit">MB</span>
        <div className="retention-stepper">
          <button
            type="button"
            aria-label={`Decrease ${label} by 1 MB`}
            disabled={disabled || lower === null}
            onClick={() => lower !== null && onChange(lower)}
          >
            −
          </button>
          <button
            type="button"
            aria-label={`Increase ${label} by 1 MB`}
            disabled={disabled || higher === null}
            onClick={() => higher !== null && onChange(higher)}
          >
            +
          </button>
        </div>
      </div>
    </label>
  );
}

function DisclosureLimitField({
  value,
  onChange,
  disabled,
}: {
  value: string;
  onChange: (value: string) => void;
  disabled: boolean;
}) {
  const amount = /^[1-4]$/.test(value) ? Number(value) : null;
  return (
    <label>
      Maximum step output per disclosure
      <div className="retention-size-control">
        <input
          type="text"
          inputMode="numeric"
          value={value}
          disabled={disabled}
          onChange={(event) => onChange(event.target.value)}
        />
        <span className="retention-size-unit">MiB</span>
        <div className="retention-stepper">
          <button
            type="button"
            aria-label="Decrease maximum step output per disclosure by 1 MiB"
            disabled={disabled || amount === null || amount <= 1}
            onClick={() => amount !== null && onChange(String(amount - 1))}
          >
            −
          </button>
          <button
            type="button"
            aria-label="Increase maximum step output per disclosure by 1 MiB"
            disabled={disabled || amount === null || amount >= 4}
            onClick={() => amount !== null && onChange(String(amount + 1))}
          >
            +
          </button>
        </div>
      </div>
    </label>
  );
}

type RetentionView = { view: "settings" } | { view: "cleanup"; projectId: string; runId: string };

export function RetentionControls(props: RetentionView) {
  const isCleanup = props.view === "cleanup";
  const projectId = isCleanup ? props.projectId : "";
  const runId = isCleanup ? props.runId : "";
  const [runs, setRuns] = useState<Run[]>([]);
  const [runsLoadState, setRunsLoadState] = useState<"loading" | "loaded" | "failed">("loading");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [pressure, setPressure] = useState<Pressure | null>(null);
  const [age, setAge] = useState("");
  const [softLimit, setSoftLimit] = useState("");
  const [perRun, setPerRun] = useState("");
  const [freeSpace, setFreeSpace] = useState("");
  const [disclosureLimit, setDisclosureLimit] = useState("");
  const [mode, setMode] = useState<CleanupItem["mode"]>("output_only");
  const [deleteDisclosures, setDeleteDisclosures] = useState(false);
  const [planned, setPlanned] = useState<{ request: CleanupRequest; plan: Plan } | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [job, setJob] = useState<Job | null>(null);
  const [matchingJobs, setMatchingJobs] = useState<Job[]>([]);
  const [pending, setPending] = useState<Pending | null>(savedPending);
  const [inspectedPending, setInspectedPending] = useState(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  const locked = busy || !!pending;
  const pendingRunId =
    pending?.request.type === "plan_cleanup" || pending?.request.type === "confirm_cleanup"
      ? pending.request.request.items[0]?.run_id
      : undefined;
  const pendingElsewhere =
    !!pending &&
    (pending.request.type === "update_retention_settings"
      ? isCleanup
      : !isCleanup || pending.project_id !== projectId);
  const item = planned?.plan.items[0];
  const ageNumber = age.trim() ? positive(age) : null;
  const softBytes = policyBytesFromMegabytes(
    softLimit,
    settings?.transcript_soft_limit_bytes ?? null,
  );
  const perRunBytes = policyBytesFromMegabytes(perRun, settings?.per_run_warning_bytes ?? null);
  const freeSpaceBytes = policyBytesFromMegabytes(
    freeSpace,
    settings?.free_space_warning_bytes ?? null,
  );
  const candidate: Settings | null =
    (age.trim() && ageNumber === null) ||
    softBytes === null ||
    perRunBytes === null ||
    freeSpaceBytes === null ||
    !/^[1-4]$/.test(disclosureLimit)
      ? null
      : {
          maximum_age_days: ageNumber,
          transcript_soft_limit_bytes: softBytes,
          per_run_warning_bytes: perRunBytes,
          free_space_warning_bytes: freeSpaceBytes,
          max_attempt_output_bytes: Number(disclosureLimit) * 1024 * 1024,
        };
  const settingsChanged =
    !!candidate &&
    !!settings &&
    (candidate.maximum_age_days !== settings.maximum_age_days ||
      candidate.transcript_soft_limit_bytes !== settings.transcript_soft_limit_bytes ||
      candidate.per_run_warning_bytes !== settings.per_run_warning_bytes ||
      candidate.free_space_warning_bytes !== settings.free_space_warning_bytes ||
      candidate.max_attempt_output_bytes !== settings.max_attempt_output_bytes);

  async function load() {
    if (isCleanup) setRunsLoadState("loading");
    try {
      const [nextRuns, nextSettings, nextPressure] = await Promise.all([
        isCleanup
          ? read<Run[]>({ type: "runs", project_id: projectId, session_id: null })
          : Promise.resolve([]),
        read<Settings>({ type: "retention_settings" }),
        read<Pressure>({ type: "retention_pressure" }),
      ]);
      setRuns(nextRuns);
      if (isCleanup) setRunsLoadState("loaded");
      setSettings(nextSettings);
      setPressure(nextPressure);
      setAge(nextSettings.maximum_age_days?.toString() ?? "");
      setSoftLimit(bytesToMegabytes(nextSettings.transcript_soft_limit_bytes));
      setPerRun(bytesToMegabytes(nextSettings.per_run_warning_bytes));
      setFreeSpace(bytesToMegabytes(nextSettings.free_space_warning_bytes));
      setDisclosureLimit(String(nextSettings.max_attempt_output_bytes / (1024 * 1024)));
      return true;
    } catch (reason) {
      if (isCleanup) setRunsLoadState("failed");
      setStatus(`Retention state unavailable: ${errorText(reason)}`);
      return false;
    }
  }

  async function loadJob(id: string) {
    try {
      setJob(await read<Job>({ type: "deletion_job", job_id: id }));
    } catch (reason) {
      setStatus(`Deletion job unavailable: ${errorText(reason)}`);
    }
  }

  useEffect(() => {
    void load();
    if (isCleanup) {
      const last = localStorage.getItem(jobKey(projectId));
      if (last) void loadJob(last);
    }
  }, [isCleanup, projectId, runId]);
  useEffect(() => {
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(prefix)) setPending(savedPending());
    };
    addEventListener("storage", update);
    return () => removeEventListener("storage", update);
  }, []);

  async function send(effect: Pending) {
    setBusy(true);
    setStatus(`${effect.label}…`);
    try {
      const reply = await invoke<Envelope>("operator_effect", {
        request: effect.request,
        idempotencyKey: effect.key,
      });
      if (!reply.ok) {
        setStatus(
          `${reply.error ?? "Retention action was rejected"}. Inspect durable state before starting another request.`,
        );
        return;
      }
      localStorage.removeItem(prefix + effect.key);
      setPending(savedPending());
      setInspectedPending(false);
      if (effect.request.type === "plan_cleanup") {
        setPlanned({ request: effect.request.request, plan: reply.data as Plan });
        setConfirmed(false);
        setStatus("Cleanup dependency plan loaded. Review every field before confirmation.");
      } else if (effect.request.type === "confirm_cleanup") {
        const next = reply.data as Job;
        localStorage.setItem(jobKey(projectId), next.id);
        setJob(next);
        setMatchingJobs([]);
        setPlanned(null);
        setConfirmed(false);
        setStatus(`Confirmed cleanup job ${next.id}: ${next.state}.`);
        await load();
      } else {
        setStatus("Retention policy saved. Limits do not automatically delete data.");
        await load();
      }
    } catch (reason) {
      setStatus(
        `${effect.label} response unavailable: ${errorText(reason)}. Retry this exact key or inspect durable state before clearing it.`,
      );
    } finally {
      setBusy(false);
    }
  }

  function begin(request: Effect, label: string) {
    if (locked) return;
    const existing = savedPending();
    if (existing) {
      setPending(existing);
      return;
    }
    const effect = { key: crypto.randomUUID(), label, project_id: projectId, request };
    try {
      localStorage.setItem(prefix + effect.key, JSON.stringify(effect));
      setPending(effect);
      setInspectedPending(false);
      void send(effect);
    } catch (reason) {
      setStatus(`Could not save effect identity: ${errorText(reason)}`);
    }
  }

  async function inspectPending() {
    if (pendingElsewhere) {
      setStatus("Open the view for the unresolved request before reconciling it.");
      return;
    }
    if (!pending || !(await load())) return;
    try {
      if (job) await loadJob(job.id);
      if (pending.request.type === "confirm_cleanup") {
        const matches = await read<Job[]>({
          type: "deletion_jobs_for_plan",
          plan_digest: pending.request.plan_digest,
        });
        setMatchingJobs(matches);
        if (matches[0]) {
          setJob(matches[0]);
          localStorage.setItem(jobKey(projectId), matches[0].id);
        }
        setStatus(
          matches.length
            ? `${matches.length} durable job(s) match this exact cleanup plan. Inspect their states before clearing the unresolved request.`
            : "No job matches this cleanup plan. The request outcome remains uncertain; compare current run data before clearing it.",
        );
      } else {
        setStatus(
          isCleanup
            ? "Current run, policy, pressure, and known job loaded. Compare the target before clearing an uncertain request."
            : "Current policy and pressure loaded. Compare the settings before clearing an uncertain request.",
        );
      }
      setInspectedPending(true);
    } catch (reason) {
      setStatus(`Retention reconciliation unavailable: ${errorText(reason)}`);
    }
  }

  function clearAfterInspection() {
    if (
      !pending ||
      !inspectedPending ||
      !window.confirm(
        "You inspected current retention state. A lost reply may already have changed data. Clear this request and permit a new one?",
      )
    )
      return;
    localStorage.removeItem(prefix + pending.key);
    setPending(savedPending());
    setInspectedPending(false);
    setMatchingJobs([]);
    setPlanned(null);
    setConfirmed(false);
    setStatus(
      "Unresolved retention request cleared after inspection. Preview a new plan before deletion.",
    );
  }

  function planCleanup() {
    if (!runId) return;
    setPlanned(null);
    setConfirmed(false);
    begin(
      {
        type: "plan_cleanup",
        request: { items: [{ run_id: runId, mode, delete_disclosures: deleteDisclosures }] },
      },
      "Preview cleanup plan",
    );
  }

  const selectedRun = runs.find((run) => run.id === runId);
  return (
    <section
      className="retention-panel"
      aria-label={isCleanup ? "Run cleanup" : "Retention settings"}
    >
      <p>
        {isCleanup
          ? "Cleanup needs a fresh dependency plan and a separate confirmation. Active runs are protected."
          : "Policy limits show pressure and may pause new work; they never delete automatically."}
      </p>
      {pending && (
        <div className="observation-alert">
          <strong>{pending.label} has an unresolved request.</strong>{" "}
          {pendingElsewhere
            ? pending.request.type === "update_retention_settings"
              ? "Open Retention in Management to reconcile it."
              : `Open Cleanup for run ${pendingRunId ?? "unknown"} to reconcile it.`
            : pendingRunId
              ? `The request targets run ${pendingRunId}. Retry the same key or inspect durable state before clearing it.`
              : "Retry the same key or inspect durable state before clearing it."}
          <div className="retention-actions">
            <button disabled={busy || pendingElsewhere} onClick={() => void send(pending)}>
              Retry same request
            </button>
            <button disabled={busy || pendingElsewhere} onClick={() => void inspectPending()}>
              Inspect current state
            </button>
            <button
              disabled={busy || pendingElsewhere || !inspectedPending}
              onClick={clearAfterInspection}
            >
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
      {!isCleanup && (
        <div className="retention-section">
          <h3>Pressure and policy</h3>
          {pressure && (
            <p>
              Stored transcript: {formatMegabytes(pressure.transcript_bytes)} · over soft limit:{" "}
              {pressure.over_soft_limit ? "yes" : "no"} · oversized runs:{" "}
              {pressure.oversized_run_count} · free space:{" "}
              {formatMegabytes(pressure.free_space_available_bytes)} · below free-space warning:{" "}
              {pressure.below_free_space_warning ? "yes" : "no"} · cleanup required:{" "}
              {pressure.cleanup_required ? "yes" : "no"} · automatic deletion:{" "}
              {pressure.automatic_deletion ? "yes" : "no"}
            </p>
          )}
          <div className="retention-fields">
            <label>
              Maximum age in days, blank for none
              <input
                value={age}
                disabled={locked}
                inputMode="numeric"
                onChange={(event) => setAge(event.target.value)}
              />
            </label>
            <MegabyteField
              label="Transcript soft limit"
              value={softLimit}
              onChange={setSoftLimit}
              disabled={locked}
            />
            <MegabyteField
              label="Per-run warning"
              value={perRun}
              onChange={setPerRun}
              disabled={locked}
            />
            <MegabyteField
              label="Free-space warning"
              value={freeSpace}
              onChange={setFreeSpace}
              disabled={locked}
            />
            <DisclosureLimitField
              value={disclosureLimit}
              onChange={setDisclosureLimit}
              disabled={locked}
            />
          </div>
          <p>
            Full captured output above this limit cannot be disclosed. Encrypted captures are not
            truncated. Complete snapshots remain limited to 6 MiB.
          </p>
          {!candidate && (
            <p className="retention-error">
              Enter positive whole MB values, a disclosure limit of 1–4 MiB, and a positive age or
              leave age blank.
            </p>
          )}
          <div className="retention-actions">
            <button
              disabled={locked || !settingsChanged}
              onClick={() =>
                candidate &&
                begin(
                  { type: "update_retention_settings", settings: candidate },
                  "Save retention policy",
                )
              }
            >
              Save policy
            </button>
            <button disabled={busy} onClick={() => void load()}>
              Refresh pressure
            </button>
          </div>
        </div>
      )}
      {isCleanup && (
        <div className="retention-section">
          <h3>Plan cleanup for one run</h3>
          {selectedRun && (
            <p>
              Selected run <code>{selectedRun.id}</code> · {selectedRun.lifecycle} · created{" "}
              {selectedRun.created_at}
            </p>
          )}
          <label>
            Cleanup mode
            <select
              value={mode}
              disabled={locked}
              onChange={(event) => {
                setMode(event.target.value as CleanupItem["mode"]);
                setPlanned(null);
                setConfirmed(false);
              }}
            >
              <option value="output_only">Output only: keep run metadata</option>
              <option value="full_record">Full run record: keep immutable runbook version</option>
            </select>
          </label>
          <label className="retention-check">
            <input
              type="checkbox"
              checked={deleteDisclosures}
              disabled={locked}
              onChange={(event) => {
                setDeleteDisclosures(event.target.checked);
                setPlanned(null);
                setConfirmed(false);
              }}
            />{" "}
            Delete disclosed snapshot content too
          </label>
          <div className="retention-actions">
            <button disabled={locked || !selectedRun} onClick={planCleanup}>
              Preview dependencies
            </button>
          </div>
          {planned && item && (
            <div className="retention-plan">
              <h4>Exact cleanup plan</h4>
              <p>
                Run <code>{item.run_id}</code> · revision {item.run_revision} · mode {item.mode} ·
                active protected: {item.active_protected ? "yes" : "no"}
              </p>
              <p>
                Transcript chunks: {item.transcript_chunks} · transcript:{" "}
                {formatMegabytes(item.transcript_bytes)} · disclosed snapshots:{" "}
                {item.disclosure_count} · disclosure content:{" "}
                {formatMegabytes(item.disclosure_bytes)}
              </p>
              <p>
                Delete disclosure content: {item.delete_disclosures ? "yes" : "no"} · secure
                references preserved: {item.secure_reference_count} · references may be shared:{" "}
                {item.keychain_entries_may_be_shared ? "yes" : "no"} · external Keychain entries
                deleted: {item.external_keychain_entries_deleted ? "yes" : "no"}
              </p>
              <p>
                Runbook version <code>{item.version_id}</code> preserved:{" "}
                {item.version_preserved ? "yes" : "no"}. Estimated reclaimable:{" "}
                {formatMegabytes(planned.plan.estimated_reclaimable_bytes)}.
              </p>
              <p>
                Plan digest <code>{planned.plan.plan_digest}</code>
              </p>
              <p>
                Deletion is not secure physical erasure and does not remove backups. Confirmed jobs
                may resume after a service restart; partial failures remain visible.
              </p>
              <label className="retention-check">
                <input
                  type="checkbox"
                  checked={confirmed}
                  disabled={locked || item.active_protected}
                  onChange={(event) => setConfirmed(event.target.checked)}
                />{" "}
                I reviewed this exact plan and confirm deletion
              </label>
              <div className="retention-actions">
                <button
                  className="danger"
                  disabled={locked || item.active_protected || !confirmed}
                  onClick={() =>
                    begin(
                      {
                        type: "confirm_cleanup",
                        request: planned.request,
                        plan_digest: planned.plan.plan_digest,
                      },
                      "Confirm cleanup",
                    )
                  }
                >
                  Confirm this cleanup
                </button>
                <button
                  disabled={busy}
                  onClick={() => {
                    setPlanned(null);
                    setConfirmed(false);
                    setStatus("Cleanup cancelled. No deletion was requested.");
                  }}
                >
                  Keep everything
                </button>
              </div>
            </div>
          )}
          {!runId && !planned && !pending && <p>Select a run above to preview cleanup.</p>}
          {runId && !selectedRun && runsLoadState === "loading" && <p>Loading selected run…</p>}
          {runId && !selectedRun && runsLoadState === "loaded" && (
            <p>This run is no longer listed in the project.</p>
          )}
        </div>
      )}
      {isCleanup && job && (
        <div className="retention-section">
          <h3>Last known project deletion job</h3>
          <p>
            Job <code>{job.id}</code> · state {job.state} · digest <code>{job.plan_digest}</code>
          </p>
          {job.error && <p className="retention-error">{job.error}</p>}
          <button disabled={busy} onClick={() => void loadJob(job.id)}>
            Refresh job status
          </button>
        </div>
      )}
      {isCleanup && matchingJobs.length > 1 && (
        <div className="retention-section">
          <h3>Jobs matching the unresolved plan</h3>
          {matchingJobs.map((match) => (
            <p key={match.id}>
              Job <code>{match.id}</code> · {match.state}
              {match.error ? ` · ${match.error}` : ""}
            </p>
          ))}
        </div>
      )}
    </section>
  );
}
