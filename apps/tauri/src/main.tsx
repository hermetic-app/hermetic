import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import "./style.css";

type Project = { id: string; name: string };
type Session = { id: string; title: string };
type Runbook = { id: string; title: string; head_version_id: string };
type VersionSummary = { id: string; created_at: string; reviewed: boolean; valid: boolean; parent_version_id: string | null };
type Step = { step_id: string; ordinal: number; execution_text: string; execution_sha256: string };
type Finding = { severity: string; message: string };
type Version = { id: string; source: string; source_sha256: string; parser_version: string; created_at: string; author: { kind: string; display_name: string | null }; revision_explanation: string | null; steps: Step[]; findings: Finding[]; parent_version_id: string | null };
type DiffLine = { kind: "equal" | "added" | "removed"; text: string };
type Comparison = { source_diff: DiffLine[]; commands_changed: boolean; prose_only_change: boolean; steps: { step_id: string; presence: string; execution_changed: boolean }[] };
type Run = { id: string; version_id: string; lifecycle: string; advancement: string; created_at: string; finished_at: string | null; capture_state: string };
type Attempt = { step_id: string; attempt_number: number; lifecycle: string; outcome: string | null; reported_status: number | null };
type RunDetail = { run: Run; attempts: Attempt[]; events: { sequence: number; kind: string; observed_at: string }[] };
type ReadRequest =
  | { type: "projects" }
  | { type: "sessions"; project_id: string }
  | { type: "runbooks"; session_id: string }
  | { type: "versions"; runbook_id: string }
  | { type: "version"; version_id: string }
  | { type: "compare"; before_id: string; after_id: string }
  | { type: "runs"; project_id: string; session_id: string | null }
  | { type: "run_detail"; run_id: string };

const read = <T,>(request: ReadRequest) => invoke<T>("operator_read", { request });
const short = (id: string) => id.slice(0, 8).toUpperCase();
const date = (value: string | null) => value ? new Date(value).toLocaleString() : "—";
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);

function App() {
  const [refresh, setRefresh] = useState(0);
  const [error, setError] = useState("");
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectId, setProjectId] = useState("");
  const [sessions, setSessions] = useState<Session[]>([]);
  const [sessionId, setSessionId] = useState("");
  const [runbooks, setRunbooks] = useState<Runbook[]>([]);
  const [runbookId, setRunbookId] = useState("");
  const [versions, setVersions] = useState<VersionSummary[]>([]);
  const [versionId, setVersionId] = useState("");
  const [version, setVersion] = useState<Version | null>(null);
  const [comparison, setComparison] = useState<Comparison | null>(null);
  const [runs, setRuns] = useState<Run[]>([]);
  const [runId, setRunId] = useState("");
  const [runDetail, setRunDetail] = useState<RunDetail | null>(null);
  const [tab, setTab] = useState<"source" | "changes" | "steps" | "runs">("source");

  useEffect(() => {
    let active = true;
    read<Project[]>({ type: "projects" }).then(items => {
      if (!active) return;
      setProjects(items);
      setProjectId(current => items.some(item => item.id === current) ? current : items[0]?.id ?? "");
      setError("");
    }).catch(reason => { if (active) setError(errorText(reason)); });
    return () => { active = false; };
  }, [refresh]);

  useEffect(() => {
    if (!projectId) { setSessions([]); setRuns([]); return; }
    let active = true;
    Promise.all([
      read<Session[]>({ type: "sessions", project_id: projectId }),
      read<Run[]>({ type: "runs", project_id: projectId, session_id: null }),
    ]).then(([nextSessions, nextRuns]) => {
      if (!active) return;
      setSessions(nextSessions);
      setSessionId(current => nextSessions.some(item => item.id === current) ? current : nextSessions[0]?.id ?? "");
      setRuns(nextRuns);
    }).catch(reason => { if (active) setError(errorText(reason)); });
    return () => { active = false; };
  }, [projectId, refresh]);

  useEffect(() => {
    if (!sessionId) { setRunbooks([]); return; }
    let active = true;
    read<Runbook[]>({ type: "runbooks", session_id: sessionId }).then(items => {
      if (!active) return;
      setRunbooks(items);
      setRunbookId(current => items.some(item => item.id === current) ? current : items[0]?.id ?? "");
    }).catch(reason => { if (active) setError(errorText(reason)); });
    return () => { active = false; };
  }, [sessionId, refresh]);

  useEffect(() => {
    if (!runbookId) { setVersions([]); setVersionId(""); return; }
    let active = true;
    read<VersionSummary[]>({ type: "versions", runbook_id: runbookId }).then(items => {
      if (!active) return;
      setVersions(items);
      const head = runbooks.find(item => item.id === runbookId)?.head_version_id;
      setVersionId(current => items.some(item => item.id === current) ? current : head ?? items[0]?.id ?? "");
    }).catch(reason => { if (active) setError(errorText(reason)); });
    return () => { active = false; };
  }, [runbookId, runbooks, refresh]);

  useEffect(() => {
    if (!versionId) { setVersion(null); setComparison(null); return; }
    let active = true;
    read<Version>({ type: "version", version_id: versionId }).then(item => {
      if (!active) return;
      setVersion(item);
      setComparison(null);
      if (item.parent_version_id) {
        read<Comparison>({ type: "compare", before_id: item.parent_version_id, after_id: item.id })
          .then(diff => { if (active) setComparison(diff); })
          .catch(reason => { if (active) setError(errorText(reason)); });
      }
    }).catch(reason => { if (active) setError(errorText(reason)); });
    return () => { active = false; };
  }, [versionId, refresh]);

  useEffect(() => {
    if (!runId) { setRunDetail(null); return; }
    let active = true;
    read<RunDetail>({ type: "run_detail", run_id: runId }).then(item => {
      if (active) setRunDetail(item);
    }).catch(reason => { if (active) setError(errorText(reason)); });
    return () => { active = false; };
  }, [runId, refresh]);

  const selectedProject = projects.find(item => item.id === projectId);
  const selectedSession = sessions.find(item => item.id === sessionId);
  const selectedRunbook = runbooks.find(item => item.id === runbookId);
  const selectedSummary = versions.find(item => item.id === versionId);
  const runbookRuns = runs.filter(run => versions.some(item => item.id === run.version_id));

  return <div className="app-shell">
    <aside className="sidebar">
      <div className="brand"><span className="brand-mark">H</span><div><strong>Hermetic</strong><small>Operator prototype</small></div></div>
      <div className="sidebar-section"><div className="section-heading">PROJECTS <span>{projects.length}</span></div>
        {projects.map(item => <button key={item.id} className={`nav-row ${item.id === projectId ? "selected" : ""}`} onClick={() => { setProjectId(item.id); setSessionId(""); setRunbookId(""); setVersionId(""); setRunId(""); }}><span className="nav-symbol">▣</span><span>{item.name}</span></button>)}
        {!projects.length && !error && <div className="small-empty">No projects found</div>}
      </div>
      <div className="sidebar-section"><div className="section-heading">SESSIONS <span>{sessions.length}</span></div>
        {sessions.map(item => <button key={item.id} className={`nav-row indent ${item.id === sessionId ? "selected" : ""}`} onClick={() => { setSessionId(item.id); setRunbookId(""); setVersionId(""); setRunId(""); }}><span className="nav-symbol">⌗</span><span>{item.title}</span></button>)}
      </div>
      <div className="sidebar-section grow"><div className="section-heading">RUNBOOKS <span>{runbooks.length}</span></div>
        {runbooks.map(item => <button key={item.id} className={`nav-row indent ${item.id === runbookId ? "selected" : ""}`} onClick={() => { setRunbookId(item.id); setVersionId(""); setRunId(""); setTab("source"); }}><span className="nav-symbol">▤</span><span>{item.title}</span></button>)}
      </div>
      <div className="sidebar-footer"><span className={`status-dot ${error ? "offline" : ""}`} />{error ? "Service unavailable" : "Local service connected"}</div>
    </aside>

    <main className="main">
      <header className="topbar"><div className="breadcrumbs">{selectedProject?.name ?? "Project"}<span>/</span>{selectedSession?.title ?? "Session"}<span>/</span><strong>{selectedRunbook?.title ?? "Runbook"}</strong></div><button className="refresh" onClick={() => setRefresh(value => value + 1)}>↻ <span>Refresh</span></button></header>
      {error && <div className="error-banner"><strong>Cannot reach the operator service.</strong><span>{error}</span><button onClick={() => setRefresh(value => value + 1)}>Retry</button></div>}
      <div className="workspace">
        <section className="reader">
          <div className="reader-header"><div className="eyebrow">IMMUTABLE REVIEW</div><h1>{selectedRunbook?.title ?? "Select a runbook"}</h1><div className="reader-subtitle">{version ? `Version ${short(version.id)} · ${date(version.created_at)} · ${version.author.display_name ?? version.author.kind}` : "Choose a project and runbook to inspect its history."}</div></div>
          {version && <><div className="version-strip"><div className="version-heading">Versions <span>{versions.length}</span></div><div className="version-list">{versions.map((item, index) => <button key={item.id} className={`version-pill ${item.id === versionId ? "active" : ""}`} onClick={() => setVersionId(item.id)}><span>v{versions.length - index}</span><small>{short(item.id)}</small>{item.reviewed && <i title="Reviewed">✓</i>}</button>)}</div></div>
          <div className="tabs"><button className={tab === "source" ? "active" : ""} onClick={() => setTab("source")}>Source</button><button className={tab === "changes" ? "active" : ""} onClick={() => setTab("changes")}>Changes</button><button className={tab === "steps" ? "active" : ""} onClick={() => setTab("steps")}>Steps <span>{version.steps.length}</span></button><button className={tab === "runs" ? "active" : ""} onClick={() => setTab("runs")}>Run history <span>{runbookRuns.length}</span></button></div>
          <div className="reader-body">{tab === "source" && <><div className="content-note">Exact stored Markdown · SHA-256 {version.source_sha256.slice(0, 16)}…</div><pre className="source">{version.source}</pre></>}
            {tab === "changes" && <>{comparison ? <><div className="content-note">Compared with parent version {short(version.parent_version_id ?? "")} · {comparison.commands_changed ? "Executable commands changed" : comparison.prose_only_change ? "Prose changed only" : "No command change"}</div><div className="diff">{comparison.source_diff.map((line, index) => <div key={index} className={`diff-line ${line.kind}`}><span>{line.kind === "added" ? "+" : line.kind === "removed" ? "−" : " "}</span><code>{line.text || " "}</code></div>)}</div></> : <div className="empty-panel">{version.parent_version_id ? "Loading comparison…" : "This is the first version of the runbook."}</div>}</>}
            {tab === "steps" && <>{version.steps.length ? version.steps.map(step => <article className="step-card" key={step.step_id}><div className="step-heading"><span className="step-index">{String(step.ordinal + 1).padStart(2, "0")}</span><strong>{step.step_id}</strong><span>BASH</span></div><pre>{step.execution_text}</pre><footer>Execution SHA-256 {step.execution_sha256.slice(0, 20)}…</footer></article>) : <div className="empty-panel">No executable steps in this version.</div>}{version.findings.map((finding, index) => <div className={`finding ${finding.severity}`} key={index}>{finding.severity}: {finding.message}</div>)}</>}
            {tab === "runs" && <>{runbookRuns.length ? <div className="run-list">{runbookRuns.map(run => <button key={run.id} className={`run-row ${run.id === runId ? "active" : ""}`} onClick={() => setRunId(run.id)}><span className="run-id">{short(run.id)}</span><span>{run.lifecycle}</span><small>{date(run.created_at)}</small><span>›</span></button>)}</div> : <div className="empty-panel">No runs recorded for this runbook.</div>}{runDetail && <div className="run-detail"><div className="eyebrow">RUN {short(runDetail.run.id)}</div><h3>{runDetail.run.lifecycle}</h3><p>Version {short(runDetail.run.version_id)} · Started {date(runDetail.run.created_at)} · Finished {date(runDetail.run.finished_at)}</p><div className="attempts">{runDetail.attempts.map(item => <div key={`${item.step_id}-${item.attempt_number}`}><strong>{item.step_id}</strong><span>Attempt {item.attempt_number}</span><span>{item.outcome ?? item.lifecycle}</span><span>{item.reported_status === null ? "—" : `exit ${item.reported_status}`}</span></div>)}</div></div>}</>}
          </div></>}
          {!version && !error && <div className="empty-panel large">{runbookId ? "Loading immutable version…" : "Select a runbook from the sidebar."}</div>}
        </section>
        <aside className="inspector"><div className="inspector-header"><div className="eyebrow">INSPECTOR</div><h2>Version details</h2></div>{version ? <><div className="inspector-block"><label>REVIEW STATE</label><div className={`review-badge ${selectedSummary?.reviewed ? "reviewed" : ""}`}>{selectedSummary?.reviewed ? "✓ Reviewed" : "○ Not reviewed"}</div><p>This prototype shows recorded state and cannot mark a version reviewed.</p></div><div className="inspector-block"><label>VERSION ID</label><div className="mono wrap">{version.id}</div></div><div className="inspector-block"><label>SOURCE HASH</label><div className="mono wrap">{version.source_sha256}</div></div><div className="inspector-block"><label>PARSER</label><div className="mono">{version.parser_version}</div></div><div className="inspector-block"><label>VALIDATION</label><div className="detail-value">{selectedSummary?.valid ? "Valid" : "Has findings"} · {version.steps.length} executable {version.steps.length === 1 ? "step" : "steps"}</div></div>{version.revision_explanation && <div className="inspector-block"><label>REVISION NOTE</label><p>{version.revision_explanation}</p></div>}</> : <p className="inspector-empty">Select a version to inspect its stored metadata.</p>}<div className="scope-note">Read-only prototype<br /><span>Approval, execution, disclosure and terminal input remain in the Rust operator service.</span></div></aside>
      </div>
    </main>
  </div>;
}

createRoot(document.getElementById("root")!).render(<React.StrictMode><App /></React.StrictMode>);
