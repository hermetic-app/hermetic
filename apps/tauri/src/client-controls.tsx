import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./client-controls.css";

type Project = { id: string; name: string };
type Client = {
  id: string;
  display_name: string;
  project_ids: string[];
  created_at: string;
  revoked: boolean;
};
type Setup = {
  client: Client;
  mcp_executable: string;
  mcp_socket: string;
  credential_file: string;
};
type Effect =
  | { type: "pair_client"; display_name: string; project_ids: string[] }
  | { type: "update_client_grants"; client_id: string; project_ids: string[] }
  | { type: "revoke_client"; client_id: string };
type Pending = { key: string; label: string; request: Effect };
type Envelope = { ok: boolean; data?: unknown; error?: string };

const prefix = "hermetic.pendingClientEffect.v1:";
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

export function ClientControls({
  projects,
  projectId,
}: {
  projects: Project[];
  projectId: string;
}) {
  const [clients, setClients] = useState<Client[]>([]);
  const [clientId, setClientId] = useState("");
  const [name, setName] = useState("");
  const [newGrants, setNewGrants] = useState<string[]>([projectId]);
  const [grants, setGrants] = useState<string[]>([]);
  const [setup, setSetup] = useState<Setup | null>(null);
  const [revokeConfirmed, setRevokeConfirmed] = useState(false);
  const [pending, setPending] = useState<Pending | null>(savedPending);
  const [inspectedPending, setInspectedPending] = useState(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  const selected = clients.find((client) => client.id === clientId && !client.revoked);
  const active = clients.filter((client) => !client.revoked);
  const grantsChanged =
    !!selected &&
    (grants.length !== selected.project_ids.length ||
      grants.some((id) => !selected.project_ids.includes(id)));
  const locked = busy || !!pending;

  async function load(preferred?: string) {
    try {
      const list = await read<Client[]>({ type: "clients" });
      setClients(list);
      const chosen =
        list.find((client) => !client.revoked && client.id === (preferred ?? clientId)) ??
        list.find((client) => !client.revoked);
      setClientId(chosen?.id ?? "");
      setGrants(chosen?.project_ids ?? []);
      setRevokeConfirmed(false);
      return true;
    } catch (reason) {
      setStatus(`Client list unavailable: ${errorText(reason)}`);
      return false;
    }
  }

  useEffect(() => {
    void load();
  }, []);
  useEffect(() => {
    setNewGrants((current) => (current.length ? current : [projectId]));
  }, [projectId]);
  useEffect(() => {
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(prefix)) setPending(savedPending());
    };
    addEventListener("storage", update);
    return () => removeEventListener("storage", update);
  }, []);

  async function showSetup(id: string) {
    try {
      const result = await read<Setup>({ type: "client_configuration", client_id: id });
      setSetup(result);
      setStatus(
        "Configuration paths loaded. The credential contents remain in the owner-only file.",
      );
    } catch (reason) {
      setSetup(null);
      setStatus(`Client configuration unavailable: ${errorText(reason)}`);
    }
  }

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
          `${reply.error ?? "Client action was rejected"}. Inspect current grants before creating a new request.`,
        );
        return;
      }
      localStorage.removeItem(prefix + effect.key);
      setPending(savedPending());
      setInspectedPending(false);
      const pairedId =
        effect.request.type === "pair_client"
          ? (reply.data as { client: Client }).client.id
          : undefined;
      const nextId =
        pairedId ?? ("client_id" in effect.request ? effect.request.client_id : undefined);
      await load(nextId);
      if (effect.request.type === "pair_client" && pairedId) {
        setName("");
        setNewGrants([projectId]);
        await showSetup(pairedId);
      } else if (effect.request.type === "revoke_client") {
        setSetup(null);
        setStatus(
          "Client revoked. Future MCP requests are rejected; previously received information cannot be retracted.",
        );
      } else {
        setStatus(`${effect.label} completed.`);
      }
    } catch (reason) {
      setStatus(
        `${effect.label} response unavailable: ${errorText(reason)}. Retry this same key or inspect current grants before clearing it.`,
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
    const effect = { key: crypto.randomUUID(), label, request };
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
    if (await load()) {
      setInspectedPending(true);
      setStatus(
        "Current client grants loaded. Inspect the target client before clearing an uncertain request.",
      );
    }
  }

  function clearAfterInspection() {
    if (
      !pending ||
      !inspectedPending ||
      !window.confirm(
        "You inspected current client grants. A lost reply may already have changed access. Clear this request and allow a new one?",
      )
    )
      return;
    localStorage.removeItem(prefix + pending.key);
    setPending(savedPending());
    setInspectedPending(false);
    setSetup(null);
    setStatus("Unresolved client request cleared after inspection.");
  }

  function toggle(current: string[], id: string, checked: boolean) {
    return checked ? [...current, id] : current.filter((item) => item !== id);
  }

  const configuration = setup
    ? JSON.stringify(
        {
          mcpServers: {
            hermetic: {
              command: setup.mcp_executable,
              args: ["--socket", setup.mcp_socket, "--credential-file", setup.credential_file],
            },
          },
        },
        null,
        2,
      )
    : "";

  return (
    <section className="client-panel" aria-label="MCP clients">
      <div className="eyebrow">LOCAL MCP ACCESS</div>
      <h2>Client installations</h2>
      <p>
        Pair each installation with an exact project grant. The service stores its high-entropy
        credential in an owner-only file. The setup shown here contains paths, never credential
        contents.
      </p>
      {pending && (
        <div className="observation-alert">
          <strong>{pending.label} has an unresolved request.</strong> Retry the same key or inspect
          current grants before clearing it.
          <div className="client-actions">
            <button disabled={busy} onClick={() => void send(pending)}>
              Retry same request
            </button>
            <button disabled={busy} onClick={() => void inspectPending()}>
              Inspect current clients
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
      <div className="client-section">
        <h3>Pair a new installation</h3>
        <label>
          Installation name
          <input
            value={name}
            disabled={locked}
            onChange={(event) => setName(event.target.value)}
            placeholder="My coding assistant"
          />
        </label>
        <p>
          Check every project this client may inspect and submit runbooks to. Project access does
          not release run results.
        </p>
        {projects.map((project) => (
          <label className="client-check" key={project.id}>
            <input
              type="checkbox"
              checked={newGrants.includes(project.id)}
              disabled={locked}
              onChange={(event) =>
                setNewGrants((current) => toggle(current, project.id, event.target.checked))
              }
            />{" "}
            {project.name}
          </label>
        ))}
        <button
          disabled={locked || !name.trim() || !newGrants.length}
          onClick={() =>
            begin(
              { type: "pair_client", display_name: name.trim(), project_ids: newGrants },
              "Pair client",
            )
          }
        >
          Pair with selected project access
        </button>
      </div>
      <div className="client-section">
        <h3>Manage existing access</h3>
        <button disabled={busy} onClick={() => void load()}>
          Refresh clients
        </button>
        <label>
          Client installation
          <select
            value={clientId}
            disabled={locked}
            onChange={(event) => {
              const next = active.find((client) => client.id === event.target.value);
              setClientId(next?.id ?? "");
              setGrants(next?.project_ids ?? []);
              setSetup(null);
              setRevokeConfirmed(false);
            }}
          >
            <option value="">Choose a client</option>
            {active.map((client) => (
              <option key={client.id} value={client.id}>
                {client.display_name} · {client.id.slice(0, 8)}
              </option>
            ))}
          </select>
        </label>
        {!active.length && <p>No active clients are paired.</p>}
        {selected && (
          <>
            <p>
              Client ID <code>{selected.id}</code>. Grant changes apply to future MCP requests and
              do not retract information already received.
            </p>
            {projects.map((project) => (
              <label className="client-check" key={project.id}>
                <input
                  type="checkbox"
                  checked={grants.includes(project.id)}
                  disabled={locked}
                  onChange={(event) =>
                    setGrants((current) => toggle(current, project.id, event.target.checked))
                  }
                />{" "}
                {project.name}
              </label>
            ))}
            <div className="client-actions">
              <button
                disabled={locked || !grantsChanged}
                onClick={() =>
                  begin(
                    { type: "update_client_grants", client_id: selected.id, project_ids: grants },
                    "Save exact grants",
                  )
                }
              >
                Save exact grants
              </button>
              <button disabled={locked} onClick={() => void showSetup(selected.id)}>
                Show setup paths
              </button>
            </div>
            <p>
              Revocation rejects future requests and removes the managed credential file. Live runs
              continue.
            </p>
            <label className="client-check">
              <input
                type="checkbox"
                checked={revokeConfirmed}
                disabled={locked}
                onChange={(event) => setRevokeConfirmed(event.target.checked)}
              />{" "}
              Revoke {selected.display_name}
            </label>
            <button
              className="danger"
              disabled={locked || !revokeConfirmed}
              onClick={() =>
                begin({ type: "revoke_client", client_id: selected.id }, "Revoke client")
              }
            >
              Revoke selected client
            </button>
          </>
        )}
      </div>
      {setup && (
        <div className="client-section">
          <h3>Configuration for {setup.client.display_name}</h3>
          <p>
            Add this configuration to the intended MCP client. Paths reveal no credential bytes.
            Keep the credential file private and do not copy its contents.
          </p>
          <pre>{configuration}</pre>
        </div>
      )}
    </section>
  );
}
