import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./result-controls.css";

type Client = { id: string; display_name: string; project_ids: string[]; revoked: boolean };
type Attempt = {
  id: string;
  step_id: string;
  attempt_number: number;
  ended_at: string | null;
  outcome: string | null;
};
type Selection = {
  attempt_id: string;
  relative_byte_start: number | null;
  relative_byte_end: number | null;
  include_status_summary: boolean;
  include_manual_intervals: boolean;
};
type DisclosureRequest = { client_id: string; run_id: string; selections: Selection[] };
type Preview = {
  destination_client_id: string;
  destination_display_name: string;
  payload: unknown;
  payload_sha256: string;
  preview_digest: string;
  payload_bytes: number;
  kind: string;
};
type ExportPreview = { content: string; sha256: string; limitation: string };
type Record = {
  id: string;
  client_id: string;
  kind: string;
  payload_sha256: string;
  payload_bytes: number;
  revoked: boolean;
  content_deleted: boolean;
  created_at: string;
};
type Effect =
  | { type: "release_disclosure"; request: DisclosureRequest; preview_digest: string }
  | { type: "revoke_disclosure"; disclosure_id: string }
  | { type: "write_export"; run_id: string; path: string; preview_sha256: string };
type Envelope = { ok: boolean; data?: unknown; error?: string };
type Marker = { key: string; label: string; target: string };

const markerPrefix = "hermetic.pendingResultEffect.v1:";
const read = <T,>(request: object) => invoke<T>("operator_read", { request });
const errorText = (reason: unknown) => (reason instanceof Error ? reason.message : String(reason));

function savedMarker(): Marker | null {
  try {
    for (let index = 0; index < localStorage.length; index++) {
      const key = localStorage.key(index);
      if (key?.startsWith(markerPrefix)) {
        const raw = localStorage.getItem(key);
        if (raw) return JSON.parse(raw) as Marker;
      }
    }
  } catch {
    return null;
  }
  return null;
}

function parseOffset(text: string): number | null | undefined {
  if (!text.trim()) return null;
  const value = Number(text);
  return /^\d+$/.test(text.trim()) && Number.isSafeInteger(value) ? value : undefined;
}

export function ResultControls({ runId, projectId }: { runId: string; projectId: string }) {
  const [clients, setClients] = useState<Client[]>([]);
  const [clientId, setClientId] = useState("");
  const [attempts, setAttempts] = useState<Attempt[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  const [starts, setStarts] = useState<{ [id: string]: string }>({});
  const [ends, setEnds] = useState<{ [id: string]: string }>({});
  const [includeStatus, setIncludeStatus] = useState(true);
  const [includeManual, setIncludeManual] = useState(true);
  const [preview, setPreview] = useState<{ request: DisclosureRequest; result: Preview } | null>(
    null,
  );
  const [exportPreview, setExportPreview] = useState<ExportPreview | null>(null);
  const [exportPath, setExportPath] = useState("");
  const [records, setRecords] = useState<Record[]>([]);
  const [revokeId, setRevokeId] = useState("");
  const [revokeConfirmed, setRevokeConfirmed] = useState(false);
  const [marker, setMarker] = useState<Marker | null>(savedMarker);
  const [pendingRequest, setPendingRequest] = useState<Effect | null>(null);
  const [inspectedPending, setInspectedPending] = useState(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  async function load() {
    try {
      const [clientList, snapshot, disclosureList] = await Promise.all([
        read<Client[]>({ type: "clients" }),
        read<{ attempts: Attempt[] }>({ type: "run_snapshot", run_id: runId }),
        read<Record[]>({ type: "disclosures", run_id: runId }),
      ]);
      const eligible = clientList.filter(
        (client) => !client.revoked && client.project_ids.includes(projectId),
      );
      setClients(eligible);
      setClientId((current) =>
        eligible.some((client) => client.id === current) ? current : (eligible[0]?.id ?? ""),
      );
      const completed = snapshot.attempts.filter((attempt) => !!attempt.ended_at);
      setAttempts(completed);
      setSelected((current) =>
        current.filter((id) => completed.some((attempt) => attempt.id === id)),
      );
      setRecords(disclosureList);
      setRevokeId((current) =>
        disclosureList.some((record) => record.id === current && !record.revoked) ? current : "",
      );
      return true;
    } catch (reason) {
      setStatus(`Result state unavailable: ${errorText(reason)}`);
      return false;
    }
  }

  useEffect(() => {
    void load();
  }, [runId, projectId]);
  useEffect(() => {
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(markerPrefix)) setMarker(savedMarker());
    };
    addEventListener("storage", update);
    return () => removeEventListener("storage", update);
  }, []);

  const locked = busy || !!marker;
  const chosen = attempts.filter((attempt) => selected.includes(attempt.id));

  function invalidate() {
    setPreview(null);
  }
  function selectAttempt(id: string, checked: boolean) {
    setSelected((current) => (checked ? [...current, id] : current.filter((item) => item !== id)));
    invalidate();
  }

  async function previewDisclosure() {
    if (locked || !clientId || !chosen.length) return;
    const selections: Selection[] = [];
    for (const attempt of chosen) {
      const start = parseOffset(starts[attempt.id] ?? "");
      const end = parseOffset(ends[attempt.id] ?? "");
      if (
        start === undefined ||
        end === undefined ||
        (start !== null && end !== null && start > end)
      ) {
        setStatus(`Invalid output range for ${attempt.step_id} attempt ${attempt.attempt_number}.`);
        return;
      }
      selections.push({
        attempt_id: attempt.id,
        relative_byte_start: start,
        relative_byte_end: end,
        include_status_summary: includeStatus,
        include_manual_intervals: includeManual,
      });
    }
    const request = { client_id: clientId, run_id: runId, selections };
    setBusy(true);
    setPreview(null);
    setStatus("Preparing exact sanitized snapshot…");
    try {
      const result = await read<Preview>({ type: "preview_disclosure", request });
      setPreview({ request, result });
      setStatus("");
    } catch (reason) {
      setStatus(`Disclosure preview unavailable: ${errorText(reason)}`);
    } finally {
      setBusy(false);
    }
  }

  async function previewExport() {
    if (locked) return;
    setBusy(true);
    setExportPreview(null);
    setStatus("Preparing portable Markdown…");
    try {
      setExportPreview(await read<ExportPreview>({ type: "preview_export", run_id: runId }));
      setStatus("");
    } catch (reason) {
      setStatus(`Export preview unavailable: ${errorText(reason)}`);
    } finally {
      setBusy(false);
    }
  }

  async function send(request: Effect, pending: Marker) {
    setBusy(true);
    setStatus(`${pending.label}…`);
    try {
      const reply = await invoke<Envelope>("operator_effect", {
        request,
        idempotencyKey: pending.key,
      });
      if (!reply.ok) {
        setStatus(
          `${reply.error ?? "Result action was rejected"}. Inspect durable state before starting another request.`,
        );
        return;
      }
      localStorage.removeItem(markerPrefix + pending.key);
      setMarker(savedMarker());
      setPendingRequest(null);
      setInspectedPending(false);
      setPreview(null);
      setExportPreview(null);
      setRevokeConfirmed(false);
      setStatus(
        request.type === "release_disclosure"
          ? `Released snapshot ${(reply.data as Record).id} to the selected client.`
          : `${pending.label} completed.`,
      );
      await load();
    } catch (reason) {
      setStatus(
        `${pending.label} response unavailable: ${errorText(reason)}. Retry the same key while this view remains open, or inspect durable state before clearing it.`,
      );
    } finally {
      setBusy(false);
    }
  }

  function begin(request: Effect, label: string, target: string) {
    if (locked) return;
    const existing = savedMarker();
    if (existing) {
      setMarker(existing);
      return;
    }
    const pending = { key: crypto.randomUUID(), label, target };
    try {
      localStorage.setItem(markerPrefix + pending.key, JSON.stringify(pending));
      setMarker(pending);
      setPendingRequest(request);
      setInspectedPending(false);
      void send(request, pending);
    } catch (reason) {
      setStatus(`Could not save effect identity: ${errorText(reason)}`);
    }
  }

  async function inspectPending() {
    if (await load()) {
      setInspectedPending(true);
      setStatus(
        "Current attempts and disclosures loaded. Also inspect the export destination when reconciling an export.",
      );
    }
  }

  function clearAfterInspection() {
    if (
      !marker ||
      !inspectedPending ||
      !window.confirm(
        "Current results were inspected. Clearing this marker permits a new request even if the previous reply was lost. Continue?",
      )
    )
      return;
    localStorage.removeItem(markerPrefix + marker.key);
    setMarker(savedMarker());
    setPendingRequest(null);
    setInspectedPending(false);
    setPreview(null);
    setExportPreview(null);
    setStatus("Unresolved marker cleared after inspection.");
  }

  function release() {
    if (!preview || locked) return;
    begin(
      {
        type: "release_disclosure",
        request: preview.request,
        preview_digest: preview.result.preview_digest,
      },
      "Release fixed snapshot",
      preview.result.destination_client_id,
    );
  }

  function revoke() {
    if (!revokeId || !revokeConfirmed || locked) return;
    begin({ type: "revoke_disclosure", disclosure_id: revokeId }, "Revoke snapshot", revokeId);
  }

  function writeExport() {
    const path = exportPath.trim();
    if (!exportPreview || !path.startsWith("/") || path.includes("\0") || locked) {
      setStatus("Enter a complete absolute path for a new Markdown file.");
      return;
    }
    begin(
      { type: "write_export", run_id: runId, path, preview_sha256: exportPreview.sha256 },
      "Write reviewed export",
      path,
    );
  }

  return (
    <section className="result-panel" aria-label="Result disclosure and export">
      <h3>Results: release and export</h3>
      <p>
        Release a fixed, client-bound snapshot only after checking the exact sanitized payload.
        Known secrets are masked best effort; transformed or encoded values may remain.
      </p>
      {marker && (
        <div className="observation-alert">
          <strong>{marker.label} has an unresolved request.</strong> Target:{" "}
          <code>{marker.target}</code>.{" "}
          {pendingRequest
            ? "Retry the same request while this view remains open."
            : "The request was not stored in browser storage and cannot be retried after reopening."}
          <div className="result-actions">
            <button
              disabled={busy || !pendingRequest}
              onClick={() => pendingRequest && void send(pendingRequest, marker)}
            >
              Retry same request
            </button>
            <button disabled={busy} onClick={() => void inspectPending()}>
              Inspect current state
            </button>
            <button disabled={busy || !inspectedPending} onClick={clearAfterInspection}>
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
      <div className="result-section">
        <h4>Disclose selected attempts</h4>
        <label>
          Destination paired client
          <select
            value={clientId}
            disabled={locked}
            onChange={(event) => {
              setClientId(event.target.value);
              invalidate();
            }}
          >
            <option value="">Choose a client</option>
            {clients.map((client) => (
              <option value={client.id} key={client.id}>
                {client.display_name} · {client.id.slice(0, 8)}
              </option>
            ))}
          </select>
        </label>
        {!clients.length && (
          <p>
            No active paired client has access to this project. Open MCP clients in the sidebar to
            pair an installation or update its project grants.
          </p>
        )}
        {attempts.map((attempt) => (
          <div className="result-attempt" key={attempt.id}>
            <label>
              <input
                type="checkbox"
                checked={selected.includes(attempt.id)}
                disabled={locked}
                onChange={(event) => selectAttempt(attempt.id, event.target.checked)}
              />{" "}
              {attempt.step_id} · attempt {attempt.attempt_number} · {attempt.outcome ?? "ended"}
            </label>
            {selected.includes(attempt.id) && (
              <div className="result-range">
                <label>
                  Start byte, blank for beginning
                  <input
                    value={starts[attempt.id] ?? ""}
                    inputMode="numeric"
                    disabled={locked}
                    onChange={(event) => {
                      setStarts((current) => ({ ...current, [attempt.id]: event.target.value }));
                      invalidate();
                    }}
                  />
                </label>
                <label>
                  End byte, blank for end
                  <input
                    value={ends[attempt.id] ?? ""}
                    inputMode="numeric"
                    disabled={locked}
                    onChange={(event) => {
                      setEnds((current) => ({ ...current, [attempt.id]: event.target.value }));
                      invalidate();
                    }}
                  />
                </label>
              </div>
            )}
          </div>
        ))}
        {!attempts.length && <p>No completed attempts are available for this run.</p>}
        <label className="result-check">
          <input
            type="checkbox"
            checked={includeStatus}
            disabled={locked}
            onChange={(event) => {
              setIncludeStatus(event.target.checked);
              invalidate();
            }}
          />{" "}
          Include status summaries
        </label>
        <label className="result-check">
          <input
            type="checkbox"
            checked={includeManual}
            disabled={locked}
            onChange={(event) => {
              setIncludeManual(event.target.checked);
              invalidate();
            }}
          />{" "}
          Include manual input intervals
        </label>
        <div className="result-actions">
          <button
            disabled={locked || !clientId || !chosen.length}
            onClick={() => void previewDisclosure()}
          >
            Preview exact snapshot
          </button>
        </div>
        {preview && (
          <div className="result-preview">
            <strong>
              Release {preview.result.kind} to {preview.result.destination_display_name}?
            </strong>
            <p>
              Client <code>{preview.result.destination_client_id}</code> ·{" "}
              {preview.result.payload_bytes} bytes · payload SHA-256{" "}
              <code>{preview.result.payload_sha256}</code>
            </p>
            <pre>{JSON.stringify(preview.result.payload, null, 2)}</pre>
            <div className="result-actions">
              <button disabled={locked} onClick={release}>
                Release this snapshot
              </button>
              <button onClick={() => setPreview(null)}>Keep withheld</button>
            </div>
          </div>
        )}
      </div>
      <div className="result-section">
        <h4>Existing snapshots</h4>
        <button disabled={busy} onClick={() => void load()}>
          Refresh result state
        </button>
        {records.length ? (
          <div className="result-records">
            {records.map((record) => (
              <div key={record.id}>
                <code>{record.id}</code>
                <span>
                  {record.kind} · {record.payload_bytes} bytes ·{" "}
                  {record.revoked
                    ? "revoked"
                    : record.content_deleted
                      ? "content deleted"
                      : "available"}{" "}
                  · client {record.client_id.slice(0, 8)}
                </span>
              </div>
            ))}
          </div>
        ) : (
          <p>No snapshots have been released for this run.</p>
        )}
        <label>
          Snapshot to revoke
          <select
            value={revokeId}
            disabled={locked}
            onChange={(event) => {
              setRevokeId(event.target.value);
              setRevokeConfirmed(false);
            }}
          >
            <option value="">Choose an active snapshot</option>
            {records
              .filter((record) => !record.revoked)
              .map((record) => (
                <option value={record.id} key={record.id}>
                  {record.kind} · {record.id.slice(0, 8)}
                </option>
              ))}
          </select>
        </label>
        {revokeId && (
          <>
            <p>
              Revocation blocks future retrieval. It cannot retract content a client already
              received.
            </p>
            <label className="result-check">
              <input
                type="checkbox"
                checked={revokeConfirmed}
                disabled={locked}
                onChange={(event) => setRevokeConfirmed(event.target.checked)}
              />{" "}
              Revoke this exact snapshot
            </label>
            <button disabled={locked || !revokeConfirmed} onClick={revoke}>
              Revoke selected snapshot
            </button>
          </>
        )}
      </div>
      <div className="result-section">
        <h4>Portable run export</h4>
        <p>
          Preview the complete Markdown before writing a new file. The service excludes configured
          values and secure references by best-effort masking, and refuses overwrite. Inspect the
          destination path yourself.
        </p>
        <button disabled={locked} onClick={() => void previewExport()}>
          Preview Markdown export
        </button>
        {exportPreview && (
          <div className="result-preview">
            <p>
              {exportPreview.limitation} · SHA-256 <code>{exportPreview.sha256}</code>
            </p>
            <pre>{exportPreview.content}</pre>
            <label>
              New absolute Markdown path
              <input
                value={exportPath}
                disabled={locked}
                onChange={(event) => setExportPath(event.target.value)}
                placeholder="/path/to/new-export.md"
              />
            </label>
            <div className="result-actions">
              <button disabled={locked || !exportPath.trim().startsWith("/")} onClick={writeExport}>
                Write reviewed export
              </button>
              <button onClick={() => setExportPreview(null)}>Cancel export</button>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
