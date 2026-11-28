import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./environment-controls.css";

type Summary = { id: string; project_id: string; name: string; current_revision_id: string };
type Descriptor = { name: string; secret_backed: boolean };
type Item = { environment: Summary; variables: Descriptor[] };
type Entry = { name: string; value: string; secret: boolean; preserve_existing: boolean };
type Draft = Entry & { existing: boolean };
type Request =
  | { type: "create_environment"; project_id: string; name: string; entries: Entry[] }
  | {
      type: "edit_environment";
      environment_id: string;
      expected_current_revision_id: string;
      entries: Entry[];
    }
  | {
      type: "duplicate_environment";
      environment_id: string;
      expected_current_revision_id: string;
      name: string;
    }
  | {
      type: "plan_delete_environment";
      environment_id: string;
      expected_current_revision_id: string;
    }
  | { type: "confirm_delete_environment"; confirmation_token: string };
type Envelope = { ok: boolean; data?: unknown; error?: string };
type Marker = { key: string; label: string; target: string };
type DeletePlan = {
  environmentId: string;
  revisionId: string;
  name: string;
  token: string;
  referenceCount: number;
};

const markerPrefix = "hermetic.pendingEnvironmentEffect.v1:";
const reserved = new Set([
  "BASH_ENV",
  "BASHOPTS",
  "CDPATH",
  "ENV",
  "FPATH",
  "GLOBIGNORE",
  "HOME",
  "IFS",
  "LANG",
  "LC_ALL",
  "LOGNAME",
  "PATH",
  "PROMPT_COMMAND",
  "SHELLOPTS",
  "TERM",
  "TMPDIR",
  "USER",
]);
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

function validate(name: string, drafts: Draft[]): string | null {
  if (!name.trim()) return "Enter an environment name.";
  const names = new Set<string>();
  for (const draft of drafts) {
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(draft.name))
      return `“${draft.name}” is not a valid shell variable name.`;
    if (reserved.has(draft.name)) return `“${draft.name}” is reserved by the shell baseline.`;
    if (names.has(draft.name)) return `“${draft.name}” appears more than once.`;
    if (!draft.preserve_existing && draft.secret && !draft.value)
      return `Enter a value for secret-backed “${draft.name}”.`;
    if (!draft.preserve_existing && draft.value.includes("\0"))
      return `“${draft.name}” contains a NUL character.`;
    names.add(draft.name);
  }
  return null;
}

export function EnvironmentControls({ projectId }: { projectId: string }) {
  const [items, setItems] = useState<Item[]>([]);
  const [selectedId, setSelectedId] = useState("");
  const [mode, setMode] = useState<"create" | "edit" | null>(null);
  const [formRevision, setFormRevision] = useState("");
  const [name, setName] = useState("");
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [duplicateName, setDuplicateName] = useState("");
  const [plan, setPlan] = useState<DeletePlan | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [marker, setMarker] = useState<Marker | null>(savedMarker);
  const [pendingRequest, setPendingRequest] = useState<Request | null>(null);
  const [inspectedPending, setInspectedPending] = useState(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  async function load(preferredId?: string) {
    try {
      const data = await invoke<Item[]>("operator_read", {
        request: { type: "environment_descriptors", project_id: projectId },
      });
      setItems(data);
      setSelectedId((current) =>
        data.some((item) => item.environment.id === (preferredId ?? current))
          ? (preferredId ?? current)
          : (data[0]?.environment.id ?? ""),
      );
    } catch (reason) {
      setStatus(`Environment list unavailable: ${errorText(reason)}`);
    }
  }

  useEffect(() => {
    void load();
  }, [projectId]);
  useEffect(() => {
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(markerPrefix)) setMarker(savedMarker());
    };
    addEventListener("storage", update);
    return () => removeEventListener("storage", update);
  }, []);

  const selected = items.find((item) => item.environment.id === selectedId);
  const staleForm = mode === "edit" && selected?.environment.current_revision_id !== formRevision;
  const validation = mode ? validate(name, drafts) : null;
  const locked = busy || !!marker;

  function resetForm() {
    setMode(null);
    setName("");
    setDrafts([]);
    setFormRevision("");
  }
  function startCreate() {
    if (locked) return;
    setMode("create");
    setName("");
    setDrafts([]);
    setFormRevision("");
    setPlan(null);
    setStatus("");
  }
  function startEdit() {
    if (locked || !selected) return;
    setMode("edit");
    setName(selected.environment.name);
    setFormRevision(selected.environment.current_revision_id);
    setDrafts(
      selected.variables.map((variable) => ({
        name: variable.name,
        value: "",
        secret: variable.secret_backed,
        preserve_existing: true,
        existing: true,
      })),
    );
    setPlan(null);
    setStatus("");
  }
  function updateDraft(index: number, patch: Partial<Draft>) {
    setDrafts((current) =>
      current.map((entry, position) => (position === index ? { ...entry, ...patch } : entry)),
    );
  }

  async function send(request: Request, pending: Marker) {
    setBusy(true);
    setStatus(`${pending.label}…`);
    try {
      const reply = await invoke<Envelope>("operator_effect", {
        request,
        idempotencyKey: pending.key,
      });
      if (!reply.ok) {
        setStatus(
          `${reply.error ?? "Environment action was rejected"}. Inspect current state before starting a different request.`,
        );
        return;
      }
      localStorage.removeItem(markerPrefix + pending.key);
      setMarker(savedMarker());
      setPendingRequest(null);
      setInspectedPending(false);
      setStatus(`${pending.label} completed.`);
      if (request.type === "plan_delete_environment") {
        const data = reply.data as { confirmation_token: string; reference_count: number };
        const current = items.find((item) => item.environment.id === request.environment_id);
        setPlan({
          environmentId: request.environment_id,
          revisionId: request.expected_current_revision_id,
          name: current?.environment.name ?? "selected environment",
          token: data.confirmation_token,
          referenceCount: data.reference_count,
        });
        setConfirmDelete(false);
      } else {
        setPlan(null);
        setConfirmDelete(false);
        resetForm();
        setDuplicateName("");
        const result = reply.data as [Summary, unknown] | undefined;
        const nextId =
          request.type === "create_environment" || request.type === "duplicate_environment"
            ? result?.[0]?.id
            : selectedId;
        await load(nextId);
      }
    } catch (reason) {
      setStatus(
        `${pending.label} response unavailable: ${errorText(reason)}. Retry this exact request while the form remains open, or inspect durable state before clearing it.`,
      );
    } finally {
      setBusy(false);
    }
  }

  function begin(request: Request, label: string, target: string) {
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
      setInspectedPending(false);
      setPendingRequest(request);
      void send(request, pending);
    } catch (reason) {
      setStatus(`Could not save the effect identity: ${errorText(reason)}`);
    }
  }

  function save() {
    if (!mode || validation || staleForm) return;
    const entries = drafts.map(({ name, value, secret, preserve_existing }) => ({
      name,
      value,
      secret,
      preserve_existing,
    }));
    if (mode === "create")
      begin(
        { type: "create_environment", project_id: projectId, name: name.trim(), entries },
        "Create environment",
        projectId,
      );
    else if (selected)
      begin(
        {
          type: "edit_environment",
          environment_id: selected.environment.id,
          expected_current_revision_id: formRevision,
          entries,
        },
        "Save environment revision",
        selected.environment.id,
      );
  }

  function duplicate() {
    if (!selected || !duplicateName.trim()) return;
    begin(
      {
        type: "duplicate_environment",
        environment_id: selected.environment.id,
        expected_current_revision_id: selected.environment.current_revision_id,
        name: duplicateName.trim(),
      },
      "Duplicate environment",
      selected.environment.id,
    );
  }

  function requestDeletePlan() {
    if (!selected) return;
    begin(
      {
        type: "plan_delete_environment",
        environment_id: selected.environment.id,
        expected_current_revision_id: selected.environment.current_revision_id,
      },
      "Check deletion dependencies",
      selected.environment.id,
    );
  }

  function deleteEnvironment() {
    if (!plan || plan.referenceCount !== 0 || !confirmDelete) return;
    begin(
      { type: "confirm_delete_environment", confirmation_token: plan.token },
      "Delete environment",
      plan.environmentId,
    );
  }

  function clearAfterInspection() {
    if (
      !marker ||
      !inspectedPending ||
      !window.confirm(
        "You inspected the current environment list. Clearing this marker permits a new request even if the previous reply was lost. Continue?",
      )
    )
      return;
    localStorage.removeItem(markerPrefix + marker.key);
    setMarker(savedMarker());
    setPendingRequest(null);
    setInspectedPending(false);
    resetForm();
    setPlan(null);
    setDuplicateName("");
    setStatus("Unresolved marker cleared after inspection.");
    void load();
  }

  async function inspectPending() {
    try {
      const data = await invoke<Item[]>("operator_read", {
        request: { type: "environment_descriptors", project_id: projectId },
      });
      setItems(data);
      setSelectedId((current) =>
        data.some((item) => item.environment.id === current)
          ? current
          : (data[0]?.environment.id ?? ""),
      );
      setInspectedPending(true);
      setStatus(
        "Current environment list loaded. Check the target and revision before clearing the marker.",
      );
    } catch (reason) {
      setStatus(`Inspection failed: ${errorText(reason)}`);
    }
  }

  return (
    <section className="environment-panel" aria-label="Environments">
      <div className="environment-heading">
        <div className="eyebrow">PROJECT ENVIRONMENTS</div>
        <h2>Environments</h2>
        <p>
          Each save creates a new immutable revision. Existing runs keep their selected revision.
          Stored values are never sent to this view.
        </p>
      </div>
      {marker && (
        <div className="observation-alert">
          <strong>{marker.label} has an unresolved request.</strong> Its target is{" "}
          <code>{marker.target}</code>.{" "}
          {pendingRequest
            ? "Retry the same key while this view remains open, or inspect durable state."
            : "Values were not saved in browser storage, so this request cannot be retried after reopening. Inspect durable state before clearing it."}
          <div className="environment-actions">
            <button
              disabled={busy || !pendingRequest}
              onClick={() => pendingRequest && void send(pendingRequest, marker)}
            >
              Retry same request
            </button>
            <button disabled={busy} onClick={() => void inspectPending()}>
              Inspect current list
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
      <div className="environment-actions">
        <button disabled={locked} onClick={startCreate}>
          New environment
        </button>
        <button disabled={busy} onClick={() => void load()}>
          Refresh list
        </button>
      </div>
      <div className="environment-list">
        {items.map((item) => (
          <button
            key={item.environment.id}
            className={item.environment.id === selectedId ? "selected" : ""}
            onClick={() => {
              setSelectedId(item.environment.id);
              resetForm();
              setPlan(null);
              setDuplicateName("");
            }}
          >
            <strong>{item.environment.name}</strong>
            <span>
              {item.variables.length} variables · revision{" "}
              {item.environment.current_revision_id.slice(0, 8)}
            </span>
          </button>
        ))}
        {!items.length && <p>No environments are listed for this project.</p>}
      </div>
      {selected && (
        <div className="environment-section">
          <h3>{selected.environment.name}</h3>
          <p>
            Current revision <code>{selected.environment.current_revision_id}</code>
          </p>
          <div className="environment-variables">
            {selected.variables.length ? (
              selected.variables.map((variable) => (
                <span key={variable.name}>
                  <code>{variable.name}</code> ·{" "}
                  {variable.secret_backed ? "secret-backed" : "literal"}
                </span>
              ))
            ) : (
              <span>No variables</span>
            )}
          </div>
          <div className="environment-actions">
            <button disabled={locked} onClick={startEdit}>
              Edit as new revision
            </button>
          </div>
          <div className="environment-secondary">
            <label>
              Duplicate name
              <input
                value={duplicateName}
                onChange={(event) => setDuplicateName(event.target.value)}
                placeholder={`${selected.environment.name} copy`}
              />
            </label>
            <button disabled={locked || !duplicateName.trim()} onClick={duplicate}>
              Duplicate
            </button>
          </div>
          <div className="environment-actions">
            <button disabled={locked} onClick={requestDeletePlan}>
              Check deletion dependencies…
            </button>
          </div>
          {plan?.environmentId === selected.environment.id && (
            <div className="environment-delete">
              <strong>Delete {plan.name}?</strong>
              <p>
                Run references: {plan.referenceCount}. The service refuses deletion while any run
                references this environment. The confirmation also checks that this revision and
                reference count have not changed.
              </p>
              <label>
                <input
                  type="checkbox"
                  checked={confirmDelete}
                  onChange={(event) => setConfirmDelete(event.target.checked)}
                  disabled={plan.referenceCount !== 0 || locked}
                />{" "}
                I have checked the selected environment and want to delete it.
              </label>
              <div className="environment-actions">
                <button
                  className="danger"
                  disabled={locked || plan.referenceCount !== 0 || !confirmDelete}
                  onClick={deleteEnvironment}
                >
                  Delete environment
                </button>
                <button onClick={() => setPlan(null)}>Keep environment</button>
              </div>
            </div>
          )}
        </div>
      )}
      {mode && (
        <div className="environment-section">
          <h3>{mode === "create" ? "New environment" : "New revision"}</h3>
          <p>
            Saving sends the complete variable collection. Existing variables stay unchanged unless
            Replace is selected; remove a row to omit it from the new revision.
          </p>
          <label>
            Environment name
            <input
              value={name}
              onChange={(event) => setName(event.target.value)}
              disabled={mode === "edit"}
              placeholder="development"
            />
          </label>
          {staleForm && (
            <div className="observation-alert">
              This environment revision changed. Refresh the list and reopen the editor.
            </div>
          )}
          <div className="environment-drafts">
            {drafts.map((draft, index) => (
              <div
                className="environment-draft"
                key={`${draft.existing ? draft.name : "new"}-${index}`}
              >
                <label>
                  Variable name
                  <input
                    value={draft.name}
                    disabled={draft.existing}
                    onChange={(event) => updateDraft(index, { name: event.target.value })}
                    placeholder="VARIABLE_NAME"
                  />
                </label>
                <label className="environment-check">
                  <input
                    type="checkbox"
                    checked={draft.secret}
                    disabled={draft.preserve_existing}
                    onChange={(event) =>
                      updateDraft(index, { secret: event.target.checked, value: "" })
                    }
                  />{" "}
                  Store in secure store
                </label>
                {draft.existing && (
                  <label className="environment-check">
                    <input
                      type="checkbox"
                      checked={draft.preserve_existing}
                      onChange={(event) =>
                        updateDraft(index, { preserve_existing: event.target.checked, value: "" })
                      }
                    />{" "}
                    Keep current value
                  </label>
                )}
                {!draft.preserve_existing && (
                  <label>
                    Replacement value
                    <input
                      type={draft.secret ? "password" : "text"}
                      value={draft.value}
                      onChange={(event) => updateDraft(index, { value: event.target.value })}
                      autoComplete="off"
                      placeholder={
                        draft.secret ? "New secret value" : "Literal value (may be empty)"
                      }
                    />
                  </label>
                )}
                <button
                  className="remove"
                  disabled={locked}
                  onClick={() =>
                    setDrafts((current) => current.filter((_, position) => position !== index))
                  }
                >
                  Remove
                </button>
              </div>
            ))}
          </div>
          <div className="environment-actions">
            <button
              disabled={locked}
              onClick={() =>
                setDrafts((current) => [
                  ...current,
                  { name: "", value: "", secret: false, preserve_existing: false, existing: false },
                ])
              }
            >
              Add variable
            </button>
            <button disabled={locked || !!validation || staleForm} onClick={save}>
              Save {mode === "edit" ? "new revision" : "environment"}
            </button>
            <button disabled={busy} onClick={resetForm}>
              Cancel
            </button>
          </div>
          {validation && (
            <p className="environment-validation" role="alert">
              {validation}
            </p>
          )}
        </div>
      )}
    </section>
  );
}
