import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { getCurrent, onOpenUrl } from "@tauri-apps/plugin-deep-link";
import "./style.css";
import "./management-layout.css";
import "./selects.css";
import "./sidebar.css";
import "./runbook-tabs.css";
import "./run-observations.css";
import "./approval-controls.css";
import {
  ApprovalControls,
  type PreparedRunSummary,
  type StepSelectionSummary,
} from "./approval-controls";
import { RunControls } from "./run-controls";
import { EnvironmentControls } from "./environment-controls";
import { ShellSettingsControls } from "./shell-settings-controls";
import { ResultControls } from "./result-controls";
import { ClientControls } from "./client-controls";
import { RetentionControls } from "./retention-controls";
import { SourceHighlight } from "./source-highlight";
import { ReviewStateAction } from "./review-state-action";
import { reviewVersionId } from "./review-links";
import appIcon from "../src-tauri/icons/icon.png";

type Project = { id: string; name: string };
type ProjectDeletionPlan = {
  project_id: string;
  project_name: string;
  sessions: number;
  runbooks: number;
  versions: number;
  environments: number;
  runs: number;
  capture_chunks: number;
  transcript_bytes: number;
  disclosures: number;
  client_grants: number;
  active_runs: number;
  unfinished_cleanup_jobs: number;
  plan_digest: string;
};
type Session = { id: string; title: string };
type Runbook = { id: string; title: string; head_version_id: string };
type VersionSummary = {
  id: string;
  created_at: string;
  reviewed: boolean;
  valid: boolean;
  parent_version_id: string | null;
};
type Step = { step_id: string; ordinal: number; execution_text: string; execution_sha256: string };
type Finding = { severity: string; message: string };
type Version = {
  id: string;
  runbook_id: string;
  source: string;
  source_sha256: string;
  parser_version: string;
  created_at: string;
  author: { kind: string; display_name: string | null };
  revision_explanation: string | null;
  suggested_initial_cwd: string | null;
  steps: Step[];
  findings: Finding[];
  parent_version_id: string | null;
};
type DiffLine = { kind: "equal" | "added" | "removed"; text: string };
type Comparison = {
  source_diff: DiffLine[];
  commands_changed: boolean;
  prose_only_change: boolean;
  steps: { step_id: string; presence: string; execution_changed: boolean }[];
};
type Run = {
  id: string;
  version_id: string;
  revision: number;
  lifecycle: string;
  controller_readiness: string;
  advancement: string;
  manual_enabled: boolean;
  created_at: string;
  finished_at: string | null;
  capture_state: string;
};
type Attempt = {
  step_id: string;
  attempt_number: number;
  lifecycle: string;
  outcome: string | null;
  reported_status: number | null;
};
type RunSnapshot = { run: Run; attempts: Attempt[] };
type RunEvent = { sequence: number; kind: string; observed_at: string };
type EventsPage = { run: Run; events: RunEvent[]; next_sequence: number; has_more: boolean };
type ReadRequest =
  | { type: "projects" }
  | { type: "plan_delete_project"; project_id: string }
  | { type: "navigation_revision" }
  | { type: "watch_navigation"; after_revision: number }
  | { type: "sessions"; project_id: string }
  | { type: "runbooks"; session_id: string }
  | { type: "versions"; runbook_id: string }
  | { type: "version"; version_id: string }
  | { type: "compare"; before_id: string; after_id: string }
  | { type: "runs"; project_id: string; session_id: string | null }
  | { type: "run_snapshot"; run_id: string }
  | { type: "events_page"; run_id: string; after_sequence: number; limit: number }
  | { type: "masked_transcript_page"; run_id: string; after_byte: number };

const read = <T,>(request: ReadRequest) => invoke<T>("operator_read", { request });
const short = (id: string) => id.slice(0, 8).toUpperCase();
const date = (value: string | null) => (value ? new Date(value).toLocaleString() : "—");
const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));
const inFlight = (run: Run) => ["active", "finishing"].includes(run.lifecycle);

async function reviewLocation(versionId: string) {
  const version = await read<Version>({ type: "version", version_id: versionId });
  if (version.id !== versionId) throw new Error("The version response did not match the link.");
  const projects = await read<Project[]>({ type: "projects" });
  for (const project of projects) {
    const sessions = await read<Session[]>({ type: "sessions", project_id: project.id });
    for (const session of sessions) {
      const runbooks = await read<Runbook[]>({ type: "runbooks", session_id: session.id });
      if (runbooks.some((runbook) => runbook.id === version.runbook_id)) {
        const versions = await read<VersionSummary[]>({
          type: "versions",
          runbook_id: version.runbook_id,
        });
        if (!versions.some((item) => item.id === versionId)) {
          throw new Error("The linked version is no longer available in this runbook.");
        }
        return {
          projectId: project.id,
          sessionId: session.id,
          runbookId: version.runbook_id,
          projects,
          sessions,
          runbooks,
          versions,
        };
      }
    }
  }
  throw new Error("The linked runbook is no longer available in this installation.");
}

const TerminalView = React.lazy(() =>
  import("./terminal-view").then((module) => ({ default: module.TerminalView })),
);

type TranscriptPage = { bytes_base64: string; next_byte: number; total_bytes: number };

function neutralizeControls(value: string) {
  return Array.from(value, (character) => {
    if (character === "\n" || character === "\t" || !/\p{Cc}/u.test(character)) {
      return character;
    }
    return `\\u{${character.codePointAt(0)!.toString(16).toUpperCase().padStart(4, "0")}}`;
  }).join("");
}

function HistoricalTranscript({ runId }: { runId: string }) {
  const [visible, setVisible] = useState(false);
  const [text, setText] = useState("");
  const [nextByte, setNextByte] = useState<number | null>(null);
  const [totalBytes, setTotalBytes] = useState(0);
  const [status, setStatus] = useState("");
  const decoder = useRef(new TextDecoder());
  const pending = useRef(false);
  const generation = useRef(0);
  const output = useRef<HTMLPreElement>(null);

  async function loadPage(afterByte: number) {
    if (pending.current) return;
    pending.current = true;
    const requestGeneration = generation.current;
    setStatus("Loading retained output…");
    try {
      const page = await read<TranscriptPage>({
        type: "masked_transcript_page",
        run_id: runId,
        after_byte: afterByte,
      });
      if (requestGeneration !== generation.current) return;
      const bytes = Uint8Array.from(atob(page.bytes_base64), (character) =>
        character.charCodeAt(0),
      );
      const decoded = decoder.current.decode(bytes, { stream: page.next_byte < page.total_bytes });
      setText((current) => current + neutralizeControls(decoded));
      setNextByte(page.next_byte);
      setTotalBytes(page.total_bytes);
      setStatus("");
    } catch (reason) {
      if (requestGeneration === generation.current) {
        setStatus(`Retained output unavailable: ${errorText(reason)}`);
      }
    } finally {
      if (requestGeneration === generation.current) pending.current = false;
    }
  }

  function toggle(open: boolean) {
    if (!open) {
      generation.current += 1;
      pending.current = false;
      decoder.current = new TextDecoder();
      setVisible(false);
      setText("");
      setNextByte(null);
      setTotalBytes(0);
      setStatus("");
    } else {
      setVisible(true);
      void loadPage(0);
    }
  }

  function loadAtBottom() {
    const element = output.current;
    if (
      element &&
      nextByte !== null &&
      nextByte < totalBytes &&
      element.scrollTop + element.clientHeight >= element.scrollHeight - 120
    ) {
      void loadPage(nextByte);
    }
  }

  useEffect(() => {
    if (visible) loadAtBottom();
  }, [visible, text, nextByte, totalBytes]);

  return (
    <details
      className="retained-transcript historical-transcript"
      onToggle={(event) => toggle(event.currentTarget.open)}
    >
      <summary className="timeline-heading">
        <strong>Retained output</strong>
        <span>{totalBytes ? `${totalBytes.toLocaleString()} bytes` : "View capture"}</span>
      </summary>
      {visible && (
        <>
          <p>
            Plain text from encrypted capture · known secrets masked on a best-effort basis ·
            terminal controls shown as text
          </p>
          {nextByte !== null && totalBytes > 0 && (
            <p>
              Showing {nextByte.toLocaleString()} of {totalBytes.toLocaleString()} retained bytes
            </p>
          )}
          {status && (
            <div className="observation-note">
              {status}
              {status.startsWith("Retained output unavailable:") && (
                <button type="button" onClick={() => void loadPage(nextByte ?? 0)}>
                  Retry
                </button>
              )}
            </div>
          )}
          {nextByte !== null && (
            <pre className="retained-text" ref={output} onScroll={loadAtBottom}>
              {text || "(No retained output)"}
            </pre>
          )}
        </>
      )}
    </details>
  );
}

function RunObservations({
  runId,
  projectId,
  refresh,
  onConnectionChange,
  onRunUpdate,
  showOperatorControls,
}: {
  runId: string;
  projectId: string;
  refresh: number;
  onConnectionChange: (offline: boolean) => void;
  onRunUpdate: React.Dispatch<React.SetStateAction<Run[]>>;
  showOperatorControls: boolean;
}) {
  const [snapshot, setSnapshot] = useState<RunSnapshot | null>(null);
  const [events, setEvents] = useState<RunEvent[]>([]);
  const [connection, setConnection] = useState("Connecting to run observations…");
  const [olderHidden, setOlderHidden] = useState(false);

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    let eventCursor = 0;
    let eventCount = 0;
    setSnapshot(null);
    setEvents([]);
    setConnection("Connecting to run observations…");
    setOlderHidden(false);

    async function poll() {
      try {
        const nextSnapshot = await read<RunSnapshot>({ type: "run_snapshot", run_id: runId });
        if (!active) return;
        setSnapshot(nextSnapshot);
        onRunUpdate((current) => current.map((run) => (run.id === runId ? nextSnapshot.run : run)));
        for (let pageCount = 0; pageCount < 5; pageCount++) {
          const page = await read<EventsPage>({
            type: "events_page",
            run_id: runId,
            after_sequence: eventCursor,
            limit: 100,
          });
          if (!active) return;
          eventCursor = page.next_sequence;
          setSnapshot((current) => (current ? { ...current, run: page.run } : nextSnapshot));
          onRunUpdate((current) => current.map((run) => (run.id === runId ? page.run : run)));
          if (page.events.length) {
            eventCount += page.events.length;
            if (eventCount > 200) setOlderHidden(true);
            setEvents((current) => [...current, ...page.events].slice(-200));
          }
          if (!page.has_more) break;
        }
        setConnection("");
        onConnectionChange(false);
      } catch (reason) {
        if (active) {
          setConnection(`Service connection lost. Retrying… ${errorText(reason)}`);
          onConnectionChange(true);
        }
      } finally {
        if (active) timer = window.setTimeout(poll, 1500);
      }
    }
    void poll();
    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
      onConnectionChange(false);
    };
  }, [runId, refresh, onConnectionChange, onRunUpdate]);

  return (
    <>
      <div className="run-detail">
        <div className="eyebrow">RUN {short(runId)} · SUPERVISED SERVICE</div>
        {snapshot ? (
          <>
            <h3>{snapshot.run.lifecycle}</h3>
            <p>
              Version {short(snapshot.run.version_id)} · Started {date(snapshot.run.created_at)} ·
              Finished {date(snapshot.run.finished_at)} · Capture {snapshot.run.capture_state}
            </p>
            <div className="attempts">
              {snapshot.attempts.map((item) => (
                <div key={`${item.step_id}-${item.attempt_number}`}>
                  <strong>{item.step_id}</strong>
                  <span>Attempt {item.attempt_number}</span>
                  <span>{item.outcome ?? item.lifecycle}</span>
                  <span>
                    {item.reported_status === null ? "—" : `exit ${item.reported_status}`}
                  </span>
                </div>
              ))}
            </div>
          </>
        ) : (
          <p>Loading durable run state…</p>
        )}
        {connection && (
          <div className="observation-alert">
            {connection} Last displayed state is retained for inspection; run status is unconfirmed
            until reconnection.
          </div>
        )}
        {showOperatorControls && snapshot?.run.finished_at === null && (
          <div className="active-terminal-panel">
            <React.Suspense
              fallback={<div className="observation-note">Loading live terminal…</div>}
            >
              <TerminalView
                runId={runId}
                inputEnabled={
                  snapshot.run.lifecycle === "active" && snapshot.run.manual_enabled && !connection
                }
              />
            </React.Suspense>
            <RunControls run={snapshot.run} attempts={snapshot.attempts} offline={!!connection} />
          </div>
        )}
        {snapshot?.run.finished_at && (
          <div className="observation-note">
            The live terminal has ended. Only retained output is available.
          </div>
        )}
        {snapshot &&
          (!showOperatorControls ||
            (snapshot.run.lifecycle === "finished" && snapshot.run.finished_at !== null)) && (
            <HistoricalTranscript key={runId} runId={runId} />
          )}
        <details className="event-timeline">
          <summary className="timeline-heading">
            <strong>Event timeline</strong>
            <span>
              {events.length
                ? `Through #${events[events.length - 1].sequence}`
                : "Waiting for events"}
            </span>
          </summary>
          {olderHidden && (
            <div className="observation-note">Showing the latest 200 events in this window.</div>
          )}
          {events.length ? (
            <div className="event-list">
              {events.map((event) => (
                <div className="event-row" key={event.sequence}>
                  <span>#{event.sequence}</span>
                  <strong>{event.kind.replaceAll("_", " ")}</strong>
                  <time>{date(event.observed_at)}</time>
                </div>
              ))}
            </div>
          ) : (
            <p>No events loaded yet.</p>
          )}
        </details>
      </div>
      {snapshot && (
        <ResultControls
          runId={runId}
          projectId={projectId}
          showExistingSnapshots={!showOperatorControls}
        />
      )}
    </>
  );
}

function serviceProgressText(phase: string, longHelperWait: boolean): string {
  switch (phase) {
    case "helper_install_or_verify":
      return "Verifying the operator helper…";
    case "old_helper_verify":
    case "loaded_program_verify":
    case "launch_agent_verify":
    case "launchctl_print":
      return "Checking the installed service…";
    case "quiescence_check":
    case "quiescence_recheck":
      return "Checking for unfinished runs and jobs before updating…";
    case "launchctl_bootout":
      return "Stopping the previous operator service…";
    case "state_backup":
    case "backup_database":
    case "backup_captures":
    case "backup_clients":
      return "Backing up service state for recovery…";
    case "installing_service":
      return "Installing the updated operator service…";
    case "launchctl_bootstrap":
      return "Starting the operator service…";
    case "socket_ready_wait":
      return longHelperWait
        ? "Waiting for the operator service to start. If macOS requests Keychain access, please respond to its prompt."
        : "Waiting for the operator service to start…";
    case "new_service_probe":
      return "Checking that the updated service is ready…";
    case "helper_prune":
      return "Removing older operator helpers…";
    case "restoring_service":
      return "The update failed. Restoring the previous service…";
    default:
      return "Checking the operator service…";
  }
}

function App() {
  const [refresh, setRefresh] = useState(0);
  const [error, setError] = useState("");
  const [updateNotice, setUpdateNotice] = useState("");
  const [reviewLinkMessage, setReviewLinkMessage] = useState("");
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectMenu, setProjectMenu] = useState<{ project: Project; x: number; y: number } | null>(
    null,
  );
  const [deleteTarget, setDeleteTarget] = useState<Project | null>(null);
  const [deletePlan, setDeletePlan] = useState<ProjectDeletionPlan | null>(null);
  const [deleteName, setDeleteName] = useState("");
  const [deleteError, setDeleteError] = useState("");
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [loadingProjects, setLoadingProjects] = useState(true);
  const [slowServiceStart, setSlowServiceStart] = useState(false);
  const [serviceStage, setServiceStage] = useState("");
  const [longHelperWait, setLongHelperWait] = useState(false);
  const [projectId, setProjectId] = useState("");
  const [sessions, setSessions] = useState<Session[]>([]);
  const [sessionId, setSessionId] = useState("");
  const [runbooks, setRunbooks] = useState<Runbook[]>([]);
  const [runbookId, setRunbookId] = useState("");
  const [versions, setVersions] = useState<VersionSummary[]>([]);
  const [versionId, setVersionId] = useState("");
  const [version, setVersion] = useState<Version | null>(null);
  const [stepSelection, setStepSelection] = useState<StepSelectionSummary | null>(null);
  const [preparedRun, setPreparedRun] = useState<PreparedRunSummary | null>(null);
  const [comparison, setComparison] = useState<Comparison | null>(null);
  const [runs, setRuns] = useState<Run[]>([]);
  const [runId, setRunId] = useState("");
  const [activeRunId, setActiveRunId] = useState("");
  const [newRunVersionId, setNewRunVersionId] = useState("");
  const [runOffline, setRunOffline] = useState(false);
  const [sourceView, setSourceView] = useState<"current" | "changes">("current");
  const [tab, setTab] = useState<
    | "source"
    | "steps"
    | "active"
    | "runs"
    | "cleanup"
    | "environments"
    | "shell_settings"
    | "clients"
    | "retention"
  >("source");

  useEffect(() => {
    if (!projectMenu) return;
    const close = () => setProjectMenu(null);
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    const dismissOutside = (event: PointerEvent) => {
      if (!(event.target instanceof Element && event.target.closest(".project-context-menu"))) {
        close();
      }
    };
    window.addEventListener("pointerdown", dismissOutside);
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("pointerdown", dismissOutside);
      window.removeEventListener("keydown", escape);
    };
  }, [projectMenu]);

  async function planProjectDeletion(project: Project) {
    setProjectMenu(null);
    setDeleteTarget(project);
    setDeletePlan(null);
    setDeleteName("");
    setDeleteError("");
    setDeleteBusy(true);
    try {
      const plan = await read<ProjectDeletionPlan>({
        type: "plan_delete_project",
        project_id: project.id,
      });
      setDeletePlan(plan);
    } catch (reason) {
      setDeleteError(errorText(reason));
    } finally {
      setDeleteBusy(false);
    }
  }

  async function confirmProjectDeletion() {
    if (!deleteTarget || !deletePlan || deleteName !== deletePlan.project_name) return;
    setDeleteBusy(true);
    setDeleteError("");
    try {
      const reply = await invoke<{ ok: boolean; error?: string }>("operator_effect", {
        request: {
          type: "confirm_delete_project",
          project_id: deleteTarget.id,
          plan_digest: deletePlan.plan_digest,
        },
        idempotencyKey: crypto.randomUUID(),
      });
      if (!reply.ok) throw new Error(reply.error ?? "Project deletion failed.");
      if (projectId === deleteTarget.id) {
        setProjectId("");
        setSessionId("");
        setRunbookId("");
        setVersionId("");
        setVersion(null);
        setComparison(null);
        setRunId("");
        setActiveRunId("");
      }
      setDeleteTarget(null);
      setDeletePlan(null);
      setRefresh((value) => value + 1);
    } catch (reason) {
      setDeleteError(`${errorText(reason)} Refresh the project list before trying again.`);
    } finally {
      setDeleteBusy(false);
    }
  }

  useEffect(() => {
    if (!loadingProjects) {
      setSlowServiceStart(false);
      setServiceStage("");
      return;
    }
    const timer = window.setTimeout(() => setSlowServiceStart(true), 3000);
    return () => window.clearTimeout(timer);
  }, [loadingProjects]);

  useEffect(() => {
    if (!loadingProjects) return;
    let active = true;
    async function refreshProgress() {
      try {
        const phase = await invoke<string | null>("operator_service_progress");
        if (active) setServiceStage(phase ?? "");
      } catch {
        // Service errors are displayed by the normal read path.
      }
    }
    void refreshProgress();
    const timer = window.setInterval(() => void refreshProgress(), 150);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [loadingProjects]);

  useEffect(() => {
    setLongHelperWait(false);
    if (serviceStage !== "socket_ready_wait") return;
    const timer = window.setTimeout(() => setLongHelperWait(true), 1500);
    return () => window.clearTimeout(timer);
  }, [serviceStage]);

  useEffect(() => {
    let active = true;
    let revision: number | null = null;

    async function checkOnFocus() {
      try {
        const current = await read<{ revision: number }>({ type: "navigation_revision" });
        if (!active) return;
        if (revision === null) return;
        if (revision !== current.revision) {
          revision = current.revision;
          setRefresh((value) => value + 1);
        }
      } catch {
        // The watch loop handles service reconnection.
      }
    }

    window.addEventListener("focus", checkOnFocus);

    async function watch() {
      while (active) {
        try {
          if (revision === null) {
            const current = await read<{ revision: number }>({ type: "navigation_revision" });
            if (!active) return;
            revision = current.revision;
            // Close the startup race between the first list reads and watch setup.
            setRefresh((value) => value + 1);
          }
          const update = await read<{ revision: number; changed: boolean }>({
            type: "watch_navigation",
            after_revision: revision,
          });
          if (!active) return;
          if (update.changed && revision !== update.revision) {
            revision = update.revision;
            setRefresh((value) => value + 1);
          }
        } catch {
          // A helper replacement can close the socket. Reconnect and reload
          // navigation, since revisions from separate databases are incomparable.
          if (!active) return;
          revision = null;
          await new Promise<void>((resolve) => window.setTimeout(resolve, 3000));
        }
      }
    }

    void watch();
    return () => {
      active = false;
      window.removeEventListener("focus", checkOnFocus);
    };
  }, []);

  useEffect(() => {
    let active = true;
    let openedDuringStartup = false;
    let requestNumber = 0;
    let unlisten: (() => void) | undefined;

    async function openReviewLink(urls: string[]) {
      const versionId = urls.map(reviewVersionId).find((id) => id !== null);
      if (!versionId) {
        setReviewLinkMessage(
          "The review link is invalid. Expected hermetic://review/version/<version-id>.",
        );
        return;
      }
      const request = ++requestNumber;
      setReviewLinkMessage("");
      try {
        const location = await reviewLocation(versionId);
        if (!active || request !== requestNumber) return;
        setProjects(location.projects);
        setSessions(location.sessions);
        setRunbooks(location.runbooks);
        setVersions(location.versions);
        setProjectId(location.projectId);
        setSessionId(location.sessionId);
        setRunbookId(location.runbookId);
        setVersionId(versionId);
        setVersion(null);
        setComparison(null);
        setRunId("");
        setActiveRunId("");
        setNewRunVersionId("");
        setTab("source");
        setError("");
        setRefresh((value) => value + 1);
      } catch (reason) {
        if (active && request === requestNumber) {
          setReviewLinkMessage(`Could not open the review link: ${errorText(reason)}`);
        }
      }
    }

    void onOpenUrl((urls) => {
      openedDuringStartup = true;
      void openReviewLink(urls);
    })
      .then((stop) => {
        if (!active) {
          stop();
          return;
        }
        unlisten = stop;
        return getCurrent();
      })
      .then((urls) => {
        if (active && !openedDuringStartup && urls?.length) void openReviewLink(urls);
      })
      .catch((reason) => {
        if (active) setReviewLinkMessage(`Review links are unavailable: ${errorText(reason)}`);
      });
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    setSourceView("current");
  }, [versionId]);

  useEffect(() => {
    if (runbookId) setTab("source");
  }, [runbookId]);

  useEffect(() => {
    let active = true;
    invoke<string | null>("operator_service_update_status")
      .then((pending) => {
        if (active) setUpdateNotice(pending ?? "");
      })
      .catch((reason) => {
        if (active) setError(errorText(reason));
      });
    return () => {
      active = false;
    };
  }, [refresh]);

  useEffect(() => {
    if (!updateNotice.startsWith("service update waiting:")) return;
    const timer = window.setInterval(() => {
      invoke<string | null>("operator_service_update_status")
        .then((pending) => setUpdateNotice(pending ?? ""))
        .catch((reason) => setError(errorText(reason)));
    }, 5000);
    return () => window.clearInterval(timer);
  }, [updateNotice]);

  useEffect(() => {
    let active = true;
    setLoadingProjects(true);
    read<Project[]>({ type: "projects" })
      .then((items) => {
        if (!active) return;
        setProjects(items);
        setProjectId((current) =>
          items.some((item) => item.id === current) ? current : (items[0]?.id ?? ""),
        );
        setError("");
        setLoadingProjects(false);
      })
      .catch((reason) => {
        if (active) {
          setError(errorText(reason));
          setLoadingProjects(false);
        }
      });
    return () => {
      active = false;
    };
  }, [refresh]);

  useEffect(() => {
    if (!projectId) {
      setSessions([]);
      setRuns([]);
      return;
    }
    let active = true;
    Promise.all([
      read<Session[]>({ type: "sessions", project_id: projectId }),
      read<Run[]>({ type: "runs", project_id: projectId, session_id: null }),
    ])
      .then(([nextSessions, nextRuns]) => {
        if (!active) return;
        setSessions(nextSessions);
        setSessionId((current) =>
          nextSessions.some((item) => item.id === current) ? current : (nextSessions[0]?.id ?? ""),
        );
        setRuns(nextRuns);
      })
      .catch((reason) => {
        if (active) setError(errorText(reason));
      });
    return () => {
      active = false;
    };
  }, [projectId, refresh]);

  useEffect(() => {
    if (!sessionId) {
      setRunbooks([]);
      return;
    }
    let active = true;
    read<Runbook[]>({ type: "runbooks", session_id: sessionId })
      .then((items) => {
        if (!active) return;
        setRunbooks(items);
        setRunbookId((current) =>
          items.some((item) => item.id === current) ? current : (items[0]?.id ?? ""),
        );
      })
      .catch((reason) => {
        if (active) setError(errorText(reason));
      });
    return () => {
      active = false;
    };
  }, [sessionId, refresh]);

  useEffect(() => {
    if (!runbookId) {
      setVersions([]);
      setVersionId("");
      return;
    }
    let active = true;
    read<VersionSummary[]>({ type: "versions", runbook_id: runbookId })
      .then((items) => {
        if (!active) return;
        setVersions(items);
        const head = runbooks.find((item) => item.id === runbookId)?.head_version_id;
        setVersionId((current) =>
          items.some((item) => item.id === current) ? current : (head ?? items[0]?.id ?? ""),
        );
      })
      .catch((reason) => {
        if (active) setError(errorText(reason));
      });
    return () => {
      active = false;
    };
  }, [runbookId, runbooks, refresh]);

  useEffect(() => {
    if (!versionId) {
      setVersion(null);
      setComparison(null);
      return;
    }
    let active = true;
    read<Version>({ type: "version", version_id: versionId })
      .then((item) => {
        if (!active) return;
        setVersion(item);
        setComparison(null);
        if (item.parent_version_id) {
          read<Comparison>({
            type: "compare",
            before_id: item.parent_version_id,
            after_id: item.id,
          })
            .then((diff) => {
              if (active) setComparison(diff);
            })
            .catch((reason) => {
              if (active) setError(errorText(reason));
            });
        }
      })
      .catch((reason) => {
        if (active) setError(errorText(reason));
      });
    return () => {
      active = false;
    };
  }, [versionId, refresh]);

  const selectedProject = projects.find((item) => item.id === projectId);
  const selectedSession = sessions.find((item) => item.id === sessionId);
  const selectedRunbook = runbooks.find((item) => item.id === runbookId);
  const selectedSummary = versions.find((item) => item.id === versionId);
  const runbookRuns = runs.filter((run) => versions.some((item) => item.id === run.version_id));
  const historyRuns = runbookRuns.filter((run) =>
    ["finished", "interrupted"].includes(run.lifecycle),
  );
  const nonterminalRuns = runbookRuns
    .filter((run) => !["finished", "interrupted"].includes(run.lifecycle))
    .sort(
      (a, b) =>
        Number(inFlight(b)) - Number(inFlight(a)) || b.created_at.localeCompare(a.created_at),
    );
  const activeRuns = nonterminalRuns.filter((run) => inFlight(run));
  const activeTabRun =
    runbookRuns.find((run) => run.id === activeRunId && run.lifecycle !== "created") ??
    activeRuns[0];
  const selectedRun = runbookRuns.find((run) => run.id === runId && run.version_id === versionId);
  const historyRunId = historyRuns.some((run) => run.id === runId)
    ? runId
    : (historyRuns[0]?.id ?? "");
  const versionRuns = runbookRuns
    .filter((run) => run.version_id === versionId)
    .sort((a, b) => b.created_at.localeCompare(a.created_at))[0];
  const preferredVersionRun = nonterminalRuns.find((run) => run.version_id === versionId);
  const stepsRun =
    selectedRun ??
    (newRunVersionId === versionId ? undefined : (preferredVersionRun ?? versionRuns));
  const cleanupRunId = runbookRuns.some((run) => run.id === runId)
    ? runId
    : (runbookRuns[0]?.id ?? "");
  const managementView = tab === "clients" || tab === "retention";
  const currentSidebarItem =
    managementView || tab === "environments" || tab === "shell_settings"
      ? tab
      : runbookId
        ? "runbook"
        : sessionId
          ? "session"
          : "project";

  useEffect(() => {
    if (
      tab !== "active" ||
      !activeRunId ||
      activeTabRun?.id !== activeRunId ||
      !["finished", "interrupted"].includes(activeTabRun.lifecycle)
    )
      return;
    setRunId(activeRunId);
    setActiveRunId("");
    setTab("runs");
  }, [tab, activeRunId, activeTabRun?.id, activeTabRun?.lifecycle]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <img className="brand-icon" src={appIcon} alt="" />
          <div>
            <strong>Hermetic</strong>
            <small>Review · Approve · Run</small>
          </div>
        </div>
        <nav className="sidebar-primary" aria-label="Project navigation">
          <div className="sidebar-section">
            <div className="section-heading">
              PROJECTS <span>{projects.length}</span>
            </div>
            {projects.map((item) => (
              <button
                key={item.id}
                className={`nav-row ${item.id === projectId && !managementView ? "selected" : ""} ${item.id === projectId && currentSidebarItem === "project" ? "current" : ""}`}
                aria-current={
                  item.id === projectId && currentSidebarItem === "project" ? "page" : undefined
                }
                onContextMenu={(event) => {
                  event.preventDefault();
                  setProjectMenu({
                    project: item,
                    x: Math.min(event.clientX, window.innerWidth - 205),
                    y: Math.min(event.clientY, window.innerHeight - 95),
                  });
                }}
                onKeyDown={(event) => {
                  if (event.key === "F10" && event.shiftKey) {
                    event.preventDefault();
                    const bounds = event.currentTarget.getBoundingClientRect();
                    setProjectMenu({ project: item, x: bounds.left + 20, y: bounds.bottom });
                  }
                }}
                onClick={() => {
                  if (item.id !== projectId) {
                    setProjectId(item.id);
                    setSessionId("");
                    setRunbookId("");
                    setVersionId("");
                    setVersion(null);
                    setComparison(null);
                    setRunId("");
                    setActiveRunId("");
                  }
                }}
              >
                <span className="nav-symbol">▣</span>
                <span>{item.name}</span>
              </button>
            ))}
            {loadingProjects && <div className="small-empty">Loading projects…</div>}
            {!loadingProjects && !projects.length && !error && (
              <div className="small-empty">No projects found</div>
            )}
          </div>
          <div className="sidebar-section">
            <div className="section-heading">
              SESSIONS <span>{sessions.length}</span>
            </div>
            {sessions.map((item) => (
              <button
                key={item.id}
                className={`nav-row indent ${item.id === sessionId && !managementView ? "selected" : ""} ${item.id === sessionId && currentSidebarItem === "session" ? "current" : ""}`}
                aria-current={
                  item.id === sessionId && currentSidebarItem === "session" ? "page" : undefined
                }
                onClick={() => {
                  if (item.id !== sessionId) {
                    setSessionId(item.id);
                    setRunbookId("");
                    setVersionId("");
                    setVersion(null);
                    setComparison(null);
                    setRunId("");
                    setActiveRunId("");
                  }
                }}
              >
                <span className="nav-symbol">⌗</span>
                <span>{item.title}</span>
              </button>
            ))}
          </div>
          <div className="sidebar-section">
            <div className="section-heading">
              RUNBOOKS <span>{runbooks.length}</span>
            </div>
            {runbooks.map((item) => (
              <button
                key={item.id}
                className={`nav-row indent ${item.id === runbookId && !managementView ? "selected" : ""} ${item.id === runbookId && currentSidebarItem === "runbook" ? "current" : ""}`}
                aria-current={
                  item.id === runbookId && currentSidebarItem === "runbook" ? "page" : undefined
                }
                onClick={() => {
                  if (item.id !== runbookId) {
                    setRunbookId(item.id);
                    setVersionId("");
                    setVersion(null);
                    setComparison(null);
                  } else if (!versionId) {
                    setVersionId(item.head_version_id);
                  }
                  setRunId("");
                  setActiveRunId("");
                  setNewRunVersionId("");
                  setTab("source");
                }}
              >
                <span className="nav-symbol">▤</span>
                <span>{item.title}</span>
              </button>
            ))}
          </div>
          {projectId && (
            <div className="sidebar-section">
              <div className="section-heading">PROJECT SETTINGS</div>
              <button
                className={`nav-row ${tab === "environments" ? "selected current" : ""}`}
                aria-current={tab === "environments" ? "page" : undefined}
                onClick={() => setTab("environments")}
              >
                <span className="nav-symbol">◇</span>
                <span>Environments</span>
              </button>
              <button
                className={`nav-row ${tab === "shell_settings" ? "selected current" : ""}`}
                aria-current={tab === "shell_settings" ? "page" : undefined}
                onClick={() => setTab("shell_settings")}
              >
                <span className="nav-symbol">⌘</span>
                <span>Shell settings</span>
              </button>
            </div>
          )}
        </nav>
        <nav className="sidebar-secondary" aria-label="Management">
          <div className="section-heading">MANAGEMENT</div>
          <button
            className={`nav-row ${tab === "clients" ? "selected current" : ""}`}
            aria-current={tab === "clients" ? "page" : undefined}
            onClick={() => setTab("clients")}
          >
            <span className="nav-symbol">◈</span>
            <span>MCP clients</span>
          </button>
          <button
            className={`nav-row ${tab === "retention" ? "selected current" : ""}`}
            aria-current={tab === "retention" ? "page" : undefined}
            onClick={() => setTab("retention")}
          >
            <span className="nav-symbol">◷</span>
            <span>Retention</span>
          </button>
        </nav>
        <div className="sidebar-footer">
          <span className={`status-dot ${error || runOffline ? "offline" : ""}`} />
          {error || runOffline
            ? "Service unavailable"
            : loadingProjects
              ? "Connecting to operator service…"
              : "Local service connected"}
        </div>
      </aside>

      {projectMenu && (
        <div
          className="project-context-menu"
          role="menu"
          aria-label={`Actions for ${projectMenu.project.name}`}
          style={{ left: projectMenu.x, top: projectMenu.y }}
          onClick={(event) => event.stopPropagation()}
        >
          <button
            role="menuitem"
            onClick={() => {
              setProjectMenu(null);
              window.location.reload();
            }}
          >
            Reload
          </button>
          <button role="menuitem" onClick={() => void planProjectDeletion(projectMenu.project)}>
            Delete project…
          </button>
        </div>
      )}

      {deleteTarget && (
        <div className="project-delete-overlay">
          <section
            className="project-delete-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="project-delete-title"
          >
            <h2 id="project-delete-title">Delete {deleteTarget.name}?</h2>
            {deleteBusy && !deletePlan ? <p>Checking project dependencies…</p> : null}
            {deletePlan && (
              <>
                <p>This permanently removes the project and its local data:</p>
                <ul>
                  <li>
                    {deletePlan.sessions} sessions, {deletePlan.runbooks} runbooks, and{" "}
                    {deletePlan.versions} immutable versions
                  </li>
                  <li>
                    {deletePlan.runs} runs and {deletePlan.capture_chunks} encrypted capture files
                  </li>
                  <li>
                    {deletePlan.environments} environments, {deletePlan.disclosures} released
                    snapshots, and {deletePlan.client_grants} client grants
                  </li>
                </ul>
                <p>
                  Existing service upgrade backups, external platform secured items, and deletion
                  audit receipts are retained.
                </p>
                {deletePlan.active_runs > 0 || deletePlan.unfinished_cleanup_jobs > 0 ? (
                  <p className="project-delete-blocked">
                    Finish {deletePlan.active_runs} active or prepared runs and{" "}
                    {deletePlan.unfinished_cleanup_jobs} cleanup jobs before deleting this project.
                  </p>
                ) : (
                  <label>
                    Type <strong>{deletePlan.project_name}</strong> to confirm
                    <input
                      value={deleteName}
                      onChange={(event) => setDeleteName(event.target.value)}
                      autoComplete="off"
                    />
                  </label>
                )}
              </>
            )}
            {deleteError && <p className="project-delete-blocked">{deleteError}</p>}
            <div className="project-delete-actions">
              <button disabled={deleteBusy} onClick={() => setDeleteTarget(null)}>
                Cancel
              </button>
              <button
                className="destructive"
                disabled={
                  deleteBusy ||
                  !deletePlan ||
                  deletePlan.active_runs > 0 ||
                  deletePlan.unfinished_cleanup_jobs > 0 ||
                  deleteName !== deletePlan.project_name
                }
                onClick={() => void confirmProjectDeletion()}
              >
                {deleteBusy ? "Deleting…" : "Delete project"}
              </button>
            </div>
          </section>
        </div>
      )}

      <main className="main">
        <header className="topbar">
          <div className="breadcrumbs">
            {managementView ? (
              <>
                Application <span>/</span> Management <span>/</span>{" "}
                <strong>{tab === "clients" ? "MCP clients" : "Retention"}</strong>
              </>
            ) : (
              <>
                {selectedProject?.name ?? "Project"}
                <span>/</span>
                {selectedSession?.title ?? "Session"}
                <span>/</span>
                <strong>{selectedRunbook?.title ?? "Runbook"}</strong>
              </>
            )}
          </div>
          <button className="refresh" onClick={() => setRefresh((value) => value + 1)}>
            ↻ <span>Refresh</span>
          </button>
        </header>
        {error && (
          <div className="error-banner">
            <strong>
              {error.startsWith("service update waiting:")
                ? "Service update pending."
                : "Cannot reach the operator service."}
            </strong>
            <span>{error}</span>
            <button onClick={() => setRefresh((value) => value + 1)}>Retry</button>
          </div>
        )}
        {!error && loadingProjects && (serviceStage || slowServiceStart) && (
          <div className="service-startup-note" role="status">
            {serviceProgressText(serviceStage, longHelperWait)}
          </div>
        )}
        {reviewLinkMessage && (
          <div className="error-banner" role="alert">
            <strong>Review link unavailable.</strong>
            <span>{reviewLinkMessage}</span>
            <button onClick={() => setReviewLinkMessage("")}>Dismiss</button>
          </div>
        )}
        {!error && updateNotice && (
          <div className="error-banner" role="status">
            {updateNotice.startsWith("service update waiting:") ? (
              <>
                <strong>Service update pending.</strong>
                <span>
                  {updateNotice} The current service remains available. Hermetic will check again
                  automatically.
                </span>
                <button onClick={() => setRefresh((value) => value + 1)}>Check now</button>
              </>
            ) : (
              <>
                <strong>Service update failed.</strong>
                <span>{updateNotice}</span>
              </>
            )}
          </div>
        )}
        <div className="workspace">
          <section className="reader">
            <div className="reader-header">
              <div className="eyebrow">
                {tab === "environments" || tab === "shell_settings"
                  ? "RUN CONFIGURATION"
                  : tab === "clients"
                    ? "APP SETTINGS"
                    : tab === "retention"
                      ? "APP SETTINGS"
                      : tab === "cleanup"
                        ? "RUN CLEANUP"
                        : "IMMUTABLE REVIEW"}
              </div>
              <h1>
                {tab === "environments"
                  ? "Project environments"
                  : tab === "shell_settings"
                    ? "Project Shell settings"
                    : tab === "clients"
                      ? "Client installations"
                      : tab === "retention"
                        ? "Retention policy"
                        : (selectedRunbook?.title ??
                          (loadingProjects ? "Loading projects…" : "Select a runbook"))}
              </h1>
              {!managementView && (
                <div className="reader-subtitle">
                  {tab === "environments" || tab === "shell_settings"
                    ? (selectedProject?.name ?? "Select a project")
                    : version
                      ? `Version ${short(version.id)} · ${date(version.created_at)} · ${version.author.display_name ?? version.author.kind}`
                      : loadingProjects
                        ? "Connecting to the operator service."
                        : "Choose a project and runbook to inspect its history."}
                </div>
              )}
            </div>
            {tab === "environments" && projectId ? (
              <div className="reader-body">
                <EnvironmentControls key={projectId} projectId={projectId} />
              </div>
            ) : tab === "shell_settings" && projectId ? (
              <div className="reader-body">
                <ShellSettingsControls key={projectId} projectId={projectId} />
              </div>
            ) : tab === "clients" ? (
              <div className="reader-body management-reader-body">
                <ClientControls projects={projects} />
              </div>
            ) : tab === "retention" ? (
              <div className="reader-body management-reader-body">
                <RetentionControls view="settings" />
              </div>
            ) : (
              version && (
                <>
                  <div className="version-strip">
                    <div className="version-heading">
                      Versions <span>{versions.length}</span>
                    </div>
                    <div className="version-list">
                      {versions.map((item, index) => (
                        <button
                          key={item.id}
                          className={`version-pill ${item.id === versionId ? "active" : ""}`}
                          onClick={() => setVersionId(item.id)}
                        >
                          <span>v{versions.length - index}</span>
                          <small>{short(item.id)}</small>
                          {item.reviewed && <i title="Reviewed">✓</i>}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="tabs">
                    <button
                      className={tab === "source" ? "active" : ""}
                      onClick={() => setTab("source")}
                    >
                      Source
                    </button>
                    <button
                      className={tab === "steps" ? "active" : ""}
                      onClick={() => setTab("steps")}
                    >
                      Steps <span>{version.steps.length}</span>
                    </button>
                    <button
                      className={tab === "active" ? "active" : ""}
                      onClick={() => {
                        if (activeTabRun) {
                          setActiveRunId(activeTabRun.id);
                          setVersionId(activeTabRun.version_id);
                        }
                        setTab("active");
                      }}
                    >
                      Active <span>{activeRuns.length}</span>
                    </button>
                    <button
                      className={tab === "runs" ? "active" : ""}
                      onClick={() => {
                        setRunId(historyRuns[0]?.id ?? "");
                        setTab("runs");
                      }}
                    >
                      Run history <span>{historyRuns.length}</span>
                    </button>
                    <button
                      className={tab === "cleanup" ? "active" : ""}
                      onClick={() => {
                        setRunId(runbookRuns[0]?.id ?? "");
                        setTab("cleanup");
                      }}
                    >
                      Cleanup
                    </button>
                  </div>
                  <div className="reader-body">
                    {tab === "source" && (
                      <>
                        <div className="source-panel-toolbar">
                          <div className="source-view-switch" role="group" aria-label="Source view">
                            <button
                              className={sourceView === "current" ? "selected" : ""}
                              aria-pressed={sourceView === "current"}
                              onClick={() => setSourceView("current")}
                            >
                              Current source
                            </button>
                            <button
                              className={sourceView === "changes" ? "selected" : ""}
                              aria-pressed={sourceView === "changes"}
                              onClick={() => setSourceView("changes")}
                            >
                              Changes from parent
                            </button>
                          </div>
                          <ReviewStateAction
                            key={`source:${version.id}`}
                            placement="source"
                            version={version}
                            reviewed={
                              selectedSummary?.id === version.id && !!selectedSummary.reviewed
                            }
                            selected={
                              version.id === versionId && selectedSummary?.id === version.id
                            }
                            onRefresh={() => setRefresh((value) => value + 1)}
                            onOpenSteps={() => setTab("steps")}
                          />
                        </div>
                        {sourceView === "current" ? (
                          <>
                            <div className="content-note">
                              Exact stored Markdown · SHA-256 {version.source_sha256.slice(0, 16)}…
                            </div>
                            <SourceHighlight source={version.source} />
                          </>
                        ) : comparison ? (
                          <>
                            <div className="content-note">
                              Compared with parent version {short(version.parent_version_id ?? "")}{" "}
                              ·{" "}
                              {comparison.commands_changed
                                ? "Executable commands changed"
                                : comparison.prose_only_change
                                  ? "Prose changed only"
                                  : "No command change"}
                            </div>
                            <div className="diff">
                              {comparison.source_diff.map((line, index) => (
                                <div key={index} className={`diff-line ${line.kind}`}>
                                  <span>
                                    {line.kind === "added"
                                      ? "+"
                                      : line.kind === "removed"
                                        ? "−"
                                        : " "}
                                  </span>
                                  <code>{line.text || " "}</code>
                                </div>
                              ))}
                            </div>
                          </>
                        ) : (
                          <div className="empty-panel">
                            {version.parent_version_id
                              ? "Loading comparison…"
                              : "This is the first version of the runbook."}
                          </div>
                        )}
                      </>
                    )}
                    {tab === "steps" && version.id === versionId && (
                      <>
                        {nonterminalRuns.length > 0 && (
                          <section
                            className="steps-active-runs"
                            aria-label="Prepared and active runs"
                          >
                            <div className="steps-active-heading">
                              <strong>Prepared and active runs</strong>
                              <span>Select a run to review or approve its next steps.</span>
                            </div>
                            <div
                              className={`run-list steps-active-list ${nonterminalRuns.length > 5 ? "scrollable" : ""}`}
                              tabIndex={nonterminalRuns.length > 5 ? 0 : undefined}
                            >
                              {nonterminalRuns.map((run) => (
                                <button
                                  key={run.id}
                                  className={`run-row ${run.id === stepsRun?.id ? "active" : ""}`}
                                  onClick={() => {
                                    setVersionId(run.version_id);
                                    setRunId(run.id);
                                    if (inFlight(run)) setActiveRunId(run.id);
                                    setNewRunVersionId("");
                                  }}
                                >
                                  <span className="run-id">{short(run.id)}</span>
                                  <span>{run.lifecycle}</span>
                                  <small title={date(run.created_at)}>
                                    Version {short(run.version_id)} · {date(run.created_at)}
                                  </small>
                                  <span>›</span>
                                </button>
                              ))}
                            </div>
                          </section>
                        )}
                        <ApprovalControls
                          key={`steps:${version.id}`}
                          version={version}
                          reviewed={!!selectedSummary?.reviewed}
                          projectId={projectId}
                          runId={stepsRun?.id ?? ""}
                          refresh={refresh}
                          onRefresh={() => setRefresh((value) => value + 1)}
                          onSelectRun={(id) => {
                            setRunId(id);
                            setNewRunVersionId(id ? "" : version.id);
                          }}
                          onApproved={(id) => {
                            setRunId(id);
                            setActiveRunId(id);
                            setTab("active");
                          }}
                          onSelectionChange={setStepSelection}
                          onPreparedRunChange={setPreparedRun}
                        />
                      </>
                    )}
                    {tab === "active" && (
                      <>
                        {activeRuns.length > 0 && (
                          <div className="run-list steps-active-list" aria-label="Active runs">
                            {activeRuns.map((run) => (
                              <button
                                key={run.id}
                                className={`run-row ${run.id === activeTabRun?.id ? "active" : ""}`}
                                onClick={() => {
                                  setActiveRunId(run.id);
                                  setRunId(run.id);
                                  setVersionId(run.version_id);
                                }}
                              >
                                <span className="run-id">{short(run.id)}</span>
                                <span>{run.lifecycle}</span>
                                <small>Version {short(run.version_id)}</small>
                                <span>›</span>
                              </button>
                            ))}
                          </div>
                        )}
                        {activeTabRun ? (
                          <RunObservations
                            key={`active:${activeTabRun.id}`}
                            runId={activeTabRun.id}
                            projectId={projectId}
                            refresh={refresh}
                            onConnectionChange={setRunOffline}
                            onRunUpdate={setRuns}
                            showOperatorControls
                          />
                        ) : (
                          <div className="empty-panel">
                            {activeRunId
                              ? "Loading the approved run…"
                              : "No active run for this runbook. Review and approve steps in Steps to begin one."}
                          </div>
                        )}
                      </>
                    )}
                    {tab === "runs" && (
                      <>
                        {historyRuns.length ? (
                          <div
                            className={`run-list run-history-list ${historyRuns.length > 5 ? "scrollable" : ""}`}
                            role="region"
                            aria-label="Historical runs"
                            tabIndex={historyRuns.length > 5 ? 0 : undefined}
                          >
                            {historyRuns.map((run) => (
                              <button
                                key={run.id}
                                className={`run-row ${run.id === historyRunId ? "active" : ""}`}
                                onClick={() => setRunId(run.id)}
                              >
                                <span className="run-id">{short(run.id)}</span>
                                <span>{run.lifecycle}</span>
                                <small>{date(run.created_at)}</small>
                                <span>›</span>
                              </button>
                            ))}
                          </div>
                        ) : (
                          <div className="empty-panel">
                            No finished or interrupted runs yet. Active runs are on Active.
                          </div>
                        )}
                        {historyRunId && (
                          <RunObservations
                            key={historyRunId}
                            runId={historyRunId}
                            projectId={projectId}
                            refresh={refresh}
                            onConnectionChange={setRunOffline}
                            onRunUpdate={setRuns}
                            showOperatorControls={false}
                          />
                        )}
                      </>
                    )}
                    {tab === "cleanup" && (
                      <>
                        <div className="content-note">
                          Review the selected run before previewing its exact cleanup plan.
                        </div>
                        {runbookRuns.length ? (
                          <div
                            className={`run-list cleanup-run-list ${runbookRuns.length > 5 ? "scrollable" : ""}`}
                            role="region"
                            aria-label="Runs available for cleanup"
                            tabIndex={runbookRuns.length > 5 ? 0 : undefined}
                          >
                            {runbookRuns.map((run) => (
                              <button
                                key={run.id}
                                className={`run-row ${run.id === cleanupRunId ? "active" : ""}`}
                                onClick={() => setRunId(run.id)}
                              >
                                <span className="run-id">{short(run.id)}</span>
                                <span>{run.lifecycle}</span>
                                <small>{date(run.created_at)}</small>
                                <span>›</span>
                              </button>
                            ))}
                          </div>
                        ) : (
                          <div className="empty-panel">No runs recorded for this runbook.</div>
                        )}
                        <RetentionControls
                          key={`${projectId}:${cleanupRunId}`}
                          view="cleanup"
                          projectId={projectId}
                          runId={cleanupRunId}
                        />
                      </>
                    )}
                  </div>
                </>
              )
            )}
            {tab !== "environments" &&
              tab !== "shell_settings" &&
              tab !== "clients" &&
              tab !== "retention" &&
              !version &&
              !error && (
                <div className="empty-panel large">
                  {loadingProjects
                    ? "Loading projects…"
                    : runbookId
                      ? "Loading immutable version…"
                      : "Select a runbook from the sidebar."}
                </div>
              )}
          </section>
          <aside className="inspector">
            <div className="inspector-header">
              <div className="eyebrow">INSPECTOR</div>
              <h2>
                {tab === "environments"
                  ? "Environment boundary"
                  : tab === "shell_settings"
                    ? "Shell settings"
                    : tab === "clients"
                      ? "Client boundary"
                      : tab === "retention"
                        ? "Retention policy"
                        : tab === "cleanup"
                          ? "Cleanup boundary"
                          : "Version details"}
              </h2>
            </div>
            {tab === "environments" ? (
              <div className="inspector-block">
                <label>VALUES</label>
                <p>
                  Variable names and secret-backed flags are listed here. Stored values remain
                  concealed. Enter replacements only when creating a new revision.
                </p>
              </div>
            ) : tab === "shell_settings" ? (
              <div className="inspector-block">
                <label>NEW RUNS</label>
                <p>
                  Saved project values are copied into each prepared run. Review the exact settings
                  in Steps before approval. Existing runs keep their settings.
                </p>
              </div>
            ) : tab === "clients" ? (
              <div className="inspector-block">
                <label>ACCESS</label>
                <p>
                  Project grants permit MCP submission and metadata inspection. Result content
                  requires a separate client-bound operator release. Credential bytes stay in
                  owner-only files.
                </p>
              </div>
            ) : tab === "retention" ? (
              <div className="inspector-block">
                <label>AUTHORITY</label>
                <p>
                  These limits apply across the application and never delete automatically. Run
                  cleanup is available from each runbook's Cleanup tab.
                </p>
              </div>
            ) : tab === "cleanup" ? (
              <div className="inspector-block">
                <label>AUTHORITY</label>
                <p>
                  Every cleanup needs a current dependency preview and a separate confirmation bound
                  to its plan digest. The Rust service protects active runs and records resumable
                  deletion jobs.
                </p>
              </div>
            ) : version ? (
              <>
                <ReviewStateAction
                  key={version.id}
                  version={version}
                  reviewed={selectedSummary?.id === version.id && !!selectedSummary.reviewed}
                  selected={version.id === versionId && selectedSummary?.id === version.id}
                  onRefresh={() => setRefresh((value) => value + 1)}
                  onOpenSteps={() => setTab("steps")}
                />
                {tab === "steps" && stepSelection?.versionId === version.id && (
                  <div className="inspector-block">
                    <label>STEP SELECTION</label>
                    <div className="detail-value" aria-live="polite">
                      {stepSelection.selected} of {stepSelection.available} available steps selected
                    </div>
                    {stepSelection.wholeRunbook && <p>Whole runbook in document order.</p>}
                  </div>
                )}
                {tab === "steps" &&
                  preparedRun?.version_id === version.id &&
                  preparedRun.id === stepsRun?.id && (
                    <div className="inspector-block">
                      <label>RUN SETTINGS</label>
                      <dl className="inspector-run-settings">
                        <dt>Run</dt>
                        <dd className="mono wrap">
                          {preparedRun.id} · revision {preparedRun.revision}
                        </dd>
                        <dt>Status</dt>
                        <dd>
                          {preparedRun.lifecycle.replaceAll("_", " ")}
                          {!["finished", "interrupted"].includes(preparedRun.lifecycle) &&
                            ` · ${preparedRun.advancement.replaceAll("_", " ")}`}
                        </dd>
                        <dt>Environment revision</dt>
                        <dd className="mono wrap">
                          {preparedRun.settings.environment_revision_id}
                        </dd>
                        <dt>Shell</dt>
                        <dd className="mono wrap">
                          {preparedRun.settings.shell_path}{" "}
                          {preparedRun.settings.shell_flags.join(" ")}
                        </dd>
                        <dt>Observed shell version</dt>
                        <dd className="mono wrap">{preparedRun.settings.shell_version}</dd>
                        <dt>Working directory</dt>
                        <dd className="mono wrap">{preparedRun.settings.initial_cwd}</dd>
                        <dt>Timeout</dt>
                        <dd>
                          {preparedRun.settings.timeout_ms === null
                            ? "None"
                            : `${preparedRun.settings.timeout_ms} ms`}
                        </dd>
                        <dt>Private home</dt>
                        <dd>{preparedRun.settings.private_home ? "Yes" : "No"}</dd>
                        <dt>Tool search paths</dt>
                        <dd className="mono wrap">
                          {preparedRun.settings.tool_search_paths.join(", ") || "None"}
                        </dd>
                        <dt>Host passthrough names</dt>
                        <dd className="mono wrap">
                          {preparedRun.settings.host_passthrough_names.join(", ") || "None"}
                        </dd>
                        <dt>Host</dt>
                        <dd className="mono wrap">{preparedRun.settings.host_id}</dd>
                        <dt>Synthetic disposable</dt>
                        <dd>{preparedRun.settings.synthetic_disposable ? "Yes" : "No"}</dd>
                      </dl>
                    </div>
                  )}
                <div className="inspector-block">
                  <label>VERSION ID</label>
                  <div className="mono wrap">{version.id}</div>
                </div>
                <div className="inspector-block">
                  <label>SOURCE HASH</label>
                  <div className="mono wrap">{version.source_sha256}</div>
                </div>
                <div className="inspector-block">
                  <label>PARSER</label>
                  <div className="mono">{version.parser_version}</div>
                </div>
                <div className="inspector-block">
                  <label>VALIDATION</label>
                  <div className="detail-value">
                    {selectedSummary?.valid ? "Valid" : "Has findings"} · {version.steps.length}{" "}
                    executable {version.steps.length === 1 ? "step" : "steps"}
                  </div>
                </div>
                {version.revision_explanation && (
                  <div className="inspector-block">
                    <label>REVISION NOTE</label>
                    <p>{version.revision_explanation}</p>
                  </div>
                )}
              </>
            ) : (
              <p className="inspector-empty">Select a version to inspect its stored metadata.</p>
            )}
          </aside>
        </div>
      </main>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
