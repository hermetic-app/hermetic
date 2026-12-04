import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  pendingStoragePrefix,
  savedPending,
  type EffectEnvelope,
  type PendingOperatorEffect,
  type VersionBinding,
} from "./operator-effects";
import "./review-state-action.css";

type Version = {
  id: string;
  source_sha256: string;
  steps: { step_id: string; execution_sha256: string }[];
};

const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function ReviewStateAction({
  version,
  reviewed,
  selected,
  onRefresh,
  onOpenSteps,
  placement = "inspector",
}: {
  version: Version;
  reviewed: boolean;
  selected: boolean;
  onRefresh: () => void;
  onOpenSteps: () => void;
  placement?: "inspector" | "source";
}) {
  const [busy, setBusy] = useState(false);
  const [completed, setCompleted] = useState(false);
  const [status, setStatus] = useState("");
  const isReviewed = reviewed || completed;
  const stillSelected = useRef(selected);

  useEffect(() => {
    stillSelected.current = selected;
    return () => {
      stillSelected.current = false;
    };
  }, [selected]);

  async function markReviewed() {
    if (!selected || isReviewed || busy) return;
    if (savedPending()) {
      setStatus("An operator request is unresolved. Inspect it in Steps first.");
      return;
    }

    const binding: VersionBinding = {
      source_sha256: version.source_sha256,
      ordered_steps: version.steps.map((step) => ({
        step_id: step.step_id,
        execution_sha256: step.execution_sha256,
      })),
    };
    const effect: PendingOperatorEffect = {
      key: crypto.randomUUID(),
      label: "Mark reviewed",
      request: { type: "mark_reviewed", version_id: version.id, expected_version: binding },
    };
    try {
      window.localStorage.setItem(pendingStoragePrefix + effect.key, JSON.stringify(effect));
    } catch (reason) {
      setStatus(`Could not persist the review request: ${errorText(reason)}`);
      return;
    }

    setBusy(true);
    setStatus("");
    try {
      const response = await invoke<EffectEnvelope>("operator_effect", {
        request: effect.request,
        idempotencyKey: effect.key,
      });
      if (!response.ok) {
        setStatus(
          `${response.error ?? "Review was rejected"}. Inspect the pending request before retrying.`,
        );
        return;
      }
      window.localStorage.removeItem(pendingStoragePrefix + effect.key);
      setCompleted(true);
      onRefresh();
      if (placement === "source" && stillSelected.current) onOpenSteps();
    } catch (reason) {
      setStatus(
        `Review response unavailable: ${errorText(reason)}. Retry the same request in Steps.`,
      );
    } finally {
      setBusy(false);
    }
  }

  const button = (
    <button
      className={`review-badge review-state-action ${isReviewed ? "reviewed" : ""} ${placement === "source" ? "source-review-button" : ""}`}
      aria-label={isReviewed ? "Reviewed" : "Mark inspected version reviewed"}
      disabled={!selected || isReviewed || busy}
      onClick={() => void markReviewed()}
    >
      {isReviewed
        ? "✓ Reviewed"
        : busy
          ? "○ Reviewing…"
          : placement === "source"
            ? "Mark reviewed"
            : "○ Not reviewed"}
    </button>
  );
  const statusMessage = status && (
    <div className="review-state-status" role="status">
      {status} {savedPending() && <button onClick={onOpenSteps}>Open Steps</button>}
    </div>
  );

  if (placement === "source") {
    return (
      <div className="source-review-action">
        {button}
        {statusMessage}
      </div>
    );
  }

  return (
    <div className="inspector-block">
      <label>REVIEW STATE</label>
      {button}
      <p>
        {isReviewed
          ? "This immutable version was reviewed."
          : "Inspect Source and Steps, then mark this exact version reviewed."}
      </p>
      {statusMessage}
    </div>
  );
}
