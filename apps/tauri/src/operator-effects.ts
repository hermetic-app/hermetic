export type StepBinding = { step_id: string; execution_sha256: string };
export type VersionBinding = { source_sha256: string; ordered_steps: StepBinding[] };
export type ApprovalScope =
  { scope: "one"; step_id: string } | { scope: "selected"; step_ids: string[] } | { scope: "all" };
export type RunSettings = {
  environment_revision_id: string;
  shell_path: string;
  shell_version: string;
  shell_flags: string[];
  initial_cwd: string;
  timeout_ms: number | null;
  private_home: boolean;
  tool_search_paths: string[];
  host_passthrough_names: string[];
  host_id: string;
  synthetic_disposable: boolean;
};
export type IntentAction =
  | "manual_on"
  | "manual_off"
  | "resume"
  | "cancel"
  | "skip"
  | "continue"
  | "finish"
  | "terminate"
  | "force_kill";
export type OperatorEffect =
  | { type: "mark_reviewed"; version_id: string; expected_version: VersionBinding }
  | {
      type: "prepare_run";
      version_id: string;
      expected_version: VersionBinding;
      environment_revision_id: string;
      initial_cwd: string;
      timeout_ms: number | null;
      private_home: boolean;
      tool_search_paths: string[];
      host_passthrough_names: string[];
    }
  | {
      type: "approve";
      run_id: string;
      expected_run_revision: number;
      expected_version_id: string;
      expected_settings: RunSettings;
      scope: ApprovalScope;
    }
  | { type: "retry"; run_id: string; expected_run_revision: number; step_id: string }
  | { type: "intent"; run_id: string; expected_run_revision: number; action: IntentAction };
export type PendingOperatorEffect = { key: string; label: string; request: OperatorEffect };
export type EffectEnvelope = { ok: boolean; data?: unknown; error?: string };

export const pendingStoragePrefix = "hermetic.pendingOperatorEffect.v1:";

export function savedPending(): PendingOperatorEffect | null {
  try {
    for (let index = 0; index < window.localStorage.length; index++) {
      const key = window.localStorage.key(index);
      if (key?.startsWith(pendingStoragePrefix)) {
        const raw = window.localStorage.getItem(key);
        if (raw) return JSON.parse(raw) as PendingOperatorEffect;
      }
    }
  } catch {
    return null;
  }
  return null;
}
