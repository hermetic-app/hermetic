import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./shell-settings-controls.css";

type ShellSettings = {
  revision: number;
  tool_search_paths: string[];
  host_passthrough_names: string[];
};
type SaveRequest = {
  type: "update_project_shell_settings";
  project_id: string;
  expected_revision: number;
  tool_search_paths: string[];
  host_passthrough_names: string[];
};
type PendingSave = { key: string; request: SaveRequest };
type Envelope = { ok: boolean; data?: ShellSettings; error?: string };
const markerPrefix = "hermetic.pendingProjectShellSettings.v1:";
const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));
const splitLines = (value: string) =>
  value
    .split(/[\n,]/)
    .map((item) => item.trim())
    .filter(Boolean);

function savedPending(projectId: string): PendingSave | null {
  try {
    for (let index = 0; index < localStorage.length; index++) {
      const key = localStorage.key(index);
      if (key?.startsWith(markerPrefix)) {
        const raw = localStorage.getItem(key);
        if (!raw) continue;
        const pending = JSON.parse(raw) as PendingSave;
        if (pending.request.project_id === projectId) return pending;
      }
    }
  } catch {
    return null;
  }
  return null;
}

export function ShellSettingsControls({ projectId }: { projectId: string }) {
  const [settings, setSettings] = useState<ShellSettings | null>(null);
  const [toolPaths, setToolPaths] = useState("");
  const [hostNames, setHostNames] = useState("");
  const [pending, setPending] = useState<PendingSave | null>(() => savedPending(projectId));
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");

  async function load() {
    try {
      const next = await invoke<ShellSettings>("operator_read", {
        request: { type: "project_shell_settings", project_id: projectId },
      });
      setSettings(next);
      setToolPaths(next.tool_search_paths.join("\n"));
      setHostNames(next.host_passthrough_names.join("\n"));
      setStatus("");
    } catch (reason) {
      setStatus(`Shell settings unavailable: ${errorText(reason)}`);
    }
  }

  useEffect(() => {
    void load();
    const update = (event: StorageEvent) => {
      if (event.key?.startsWith(markerPrefix)) setPending(savedPending(projectId));
    };
    addEventListener("storage", update);
    return () => removeEventListener("storage", update);
  }, [projectId]);

  async function send(effect: PendingSave) {
    setBusy(true);
    setStatus("Saving Shell settings…");
    try {
      const reply = await invoke<Envelope>("operator_effect", {
        request: effect.request,
        idempotencyKey: effect.key,
      });
      if (!reply.ok || !reply.data) {
        setStatus(
          `${reply.error ?? "Save was rejected"}. Inspect saved settings before changing this request.`,
        );
        return;
      }
      localStorage.removeItem(markerPrefix + effect.key);
      setPending(null);
      setSettings(reply.data);
      setToolPaths(reply.data.tool_search_paths.join("\n"));
      setHostNames(reply.data.host_passthrough_names.join("\n"));
      setStatus("Shell settings saved. New runs will use these values.");
    } catch (reason) {
      setStatus(
        `Save response unavailable: ${errorText(reason)}. Retry the same request key or inspect saved settings.`,
      );
    } finally {
      setBusy(false);
    }
  }

  function save() {
    if (!settings || pending || busy) return;
    const effect: PendingSave = {
      key: crypto.randomUUID(),
      request: {
        type: "update_project_shell_settings",
        project_id: projectId,
        expected_revision: settings.revision,
        tool_search_paths: splitLines(toolPaths),
        host_passthrough_names: splitLines(hostNames),
      },
    };
    try {
      localStorage.setItem(markerPrefix + effect.key, JSON.stringify(effect));
      setPending(effect);
      void send(effect);
    } catch (reason) {
      setStatus(`Could not persist the save request: ${errorText(reason)}`);
    }
  }

  function clearAfterInspection() {
    if (
      !pending ||
      !window.confirm("Clear this request only after inspecting the saved settings. Continue?")
    )
      return;
    localStorage.removeItem(markerPrefix + pending.key);
    setPending(null);
    setStatus("Pending request cleared. Refresh saved settings before saving again.");
  }

  return (
    <section className="shell-settings-panel" aria-label="Project Shell settings">
      <p>
        These settings apply to new runs in this project. Prepared runs keep their original
        settings. Tool paths add executable search directories; passthrough names allow matching
        values from the operator service environment into the run shell. Values are not stored here.
      </p>
      <label>
        Tool search paths
        <textarea
          value={toolPaths}
          onChange={(event) => setToolPaths(event.target.value)}
          placeholder={"/opt/homebrew/bin\n/usr/local/bin"}
          rows={4}
          disabled={!settings || !!pending}
        />
      </label>
      <label>
        Host passthrough names
        <textarea
          value={hostNames}
          onChange={(event) => setHostNames(event.target.value)}
          placeholder={"SDKROOT\nDEVELOPER_DIR"}
          rows={4}
          disabled={!settings || !!pending}
        />
      </label>
      <p className="shell-settings-hint">
        One entry per line or comma separated. Paths must be existing absolute directories; names
        must be unique safe shell variable names.
      </p>
      {pending && (
        <div className="shell-settings-pending">
          A save request is unresolved. Inspect the current settings or retry the same request.
          <button disabled={busy} onClick={() => void send(pending)}>
            Retry same request
          </button>
          <button disabled={busy} onClick={clearAfterInspection}>
            Clear after inspection
          </button>
        </div>
      )}
      {status && <p role="status">{status}</p>}
      <div className="shell-settings-actions">
        <button disabled={!settings || busy || !!pending} onClick={save}>
          Save Shell settings
        </button>
        <button disabled={busy} onClick={() => void load()}>
          Refresh saved settings
        </button>
      </div>
    </section>
  );
}
