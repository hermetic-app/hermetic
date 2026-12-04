import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Terminal } from "@xterm/xterm";
import { planTerminalPage, type TerminalPage } from "./terminal-recovery";
import "@xterm/xterm/css/xterm.css";
import "./terminal-view.css";

const partialMessage =
  "Earlier terminal bytes are unavailable. This view was cleared and resumes with new output only; its screen state may differ from the shell.";

function decode(base64: string): Uint8Array {
  const binary = atob(base64);
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}

export function TerminalView({ runId, inputEnabled }: { runId: string; inputEnabled: boolean }) {
  const host = useRef<HTMLDivElement>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const inputEnabledRef = useRef(inputEnabled);
  const inputFaultRef = useRef(false);
  const inputGenerationRef = useRef(0);
  const [status, setStatus] = useState("Connecting to live output…");
  const [partial, setPartial] = useState(false);
  const [inputStatus, setInputStatus] = useState("");

  useEffect(() => {
    inputEnabledRef.current = inputEnabled;
    inputGenerationRef.current++;
    if (!inputEnabled) inputFaultRef.current = false;
    if (terminalRef.current)
      terminalRef.current.options.disableStdin = !inputEnabled || inputFaultRef.current;
    setInputStatus(
      inputEnabled
        ? "Manual input enabled · focus the terminal to type or paste"
        : "Manual input off · keyboard and paste blocked",
    );
  }, [inputEnabled]);

  useEffect(() => {
    if (!host.current) return;
    const terminal = new Terminal({
      cols: 80,
      rows: 24,
      disableStdin: !inputEnabledRef.current,
      cursorBlink: false,
      scrollback: 1000,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
      fontSize: 12,
      theme: { background: "#111b16", foreground: "#d9e9d9" },
      linkHandler: { activate: () => {} },
    });
    terminal.open(host.current);
    terminalRef.current = terminal;
    let active = true;
    let timer: number | undefined;
    let streamId: string | null = null;
    let cursor = 0;
    let resyncToTail = false;
    let partialView = false;
    const encoder = new TextEncoder();
    const inputQueue: { bytes: Uint8Array; generation: number }[] = [];
    let sendingInput = false;
    let queuedBytes = 0;

    function humanInput(text: string) {
      if (!active || !inputEnabledRef.current || inputFaultRef.current || !text) return;
      const bytes = encoder.encode(text);
      if (bytes.length > 4096 || queuedBytes + bytes.length > 8192) {
        setInputStatus("Input queue limit reached. Wait for delivery, then type or paste again.");
        return;
      }
      queuedBytes += bytes.length;
      inputQueue.push({ bytes, generation: inputGenerationRef.current });
      if (!sendingInput) void sendInput();
    }

    async function sendInput() {
      sendingInput = true;
      try {
        while (active && inputQueue.length) {
          const generation = inputGenerationRef.current;
          const batch = new Uint8Array(Math.min(4096, queuedBytes));
          let length = 0;
          while (inputQueue.length) {
            const next = inputQueue[0];
            if (next.generation === generation && length + next.bytes.length > batch.length) break;
            inputQueue.shift();
            queuedBytes -= next.bytes.length;
            if (next.generation !== generation) continue;
            batch.set(next.bytes, length);
            length += next.bytes.length;
          }
          if (!length || !inputEnabledRef.current || inputFaultRef.current) continue;
          try {
            const encoded = btoa(String.fromCharCode(...batch.subarray(0, length)));
            const reply = await invoke<{ ok: boolean; error?: string }>("operator_effect", {
              request: { type: "human_input", run_id: runId, bytes_base64: encoded },
              idempotencyKey: crypto.randomUUID(),
            });
            if (!reply.ok) throw new Error(reply.error ?? "service rejected human input");
          } catch (reason) {
            if (!active || generation !== inputGenerationRef.current) continue;
            inputFaultRef.current = true;
            terminal.options.disableStdin = true;
            setInputStatus(
              `Input delivery is uncertain: ${reason instanceof Error ? reason.message : String(reason)}. Inspect the terminal, then turn manual input off and on before typing again.`,
            );
          }
        }
      } finally {
        sendingInput = false;
      }
    }

    const keySubscription = terminal.onKey(({ key }) => humanInput(key));
    const paste = (event: ClipboardEvent) => {
      event.preventDefault();
      if (inputEnabledRef.current) humanInput(event.clipboardData?.getData("text/plain") ?? "");
    };
    host.current.addEventListener("paste", paste, true);
    const hostElement = host.current;

    async function poll() {
      let delay = 500;
      let applyingFrames = false;
      try {
        const page = await invoke<TerminalPage>("operator_read", {
          request: {
            type: "live_terminal_page",
            run_id: runId,
            stream_id: resyncToTail ? null : streamId,
            after_sequence: resyncToTail ? 0 : cursor,
          },
        });
        if (!active) return;
        if (resyncToTail) {
          terminal.reset();
          streamId = page.stream_id;
          cursor = page.latest_sequence;
          resyncToTail = false;
          partialView = true;
          setPartial(true);
          setStatus("Partial live view");
        } else {
          const plan = planTerminalPage({ streamId, sequence: cursor, partial: partialView }, page);
          if (plan.action === "reset_to_tail") {
            terminal.reset();
            streamId = plan.cursor.streamId;
            cursor = plan.cursor.sequence;
            partialView = true;
            setPartial(true);
            setStatus("Partial live view");
          } else {
            applyingFrames = true;
            for (const frame of plan.frames) {
              await new Promise<void>((resolve) =>
                terminal.write(decode(frame.bytes_base64), resolve),
              );
              if (!active) return;
            }
            applyingFrames = false;
            streamId = plan.cursor.streamId;
            cursor = plan.cursor.sequence;
            setStatus(partialView ? "Partial live view" : "Live output");
            if (cursor < page.latest_sequence) delay = 0;
            else if (inputEnabledRef.current) delay = 40;
          }
        }
      } catch (reason) {
        if (!active) return;
        const message = reason instanceof Error ? reason.message : String(reason);
        if (applyingFrames || message.includes("stream changed")) {
          terminal.reset();
          resyncToTail = true;
          partialView = true;
          setPartial(true);
          setStatus(
            "Terminal stream changed or contained an invalid frame. Reconnecting from new output…",
          );
        } else {
          setStatus(`Live output unavailable. Retrying… ${message}`);
        }
      } finally {
        if (active) timer = window.setTimeout(poll, delay);
      }
    }
    void poll();
    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
      hostElement.removeEventListener("paste", paste, true);
      keySubscription.dispose();
      terminalRef.current = null;
      terminal.dispose();
    };
  }, [runId]);

  return (
    <section className="terminal-panel" aria-label="Live terminal">
      <div className="terminal-heading">
        <strong>Live terminal</strong>
        <span>{status}</span>
      </div>
      {partial && <div className="terminal-warning">{partialMessage}</div>}
      <div className="terminal-host" ref={host} />
      <div className="terminal-input-status" role="status">
        {inputStatus}
      </div>
      <div className="terminal-footnote">
        80 × 24 grid matches the controller's initial PTY size · best-effort masked live output ·
        terminal-generated protocol replies and links are disabled · closing this view does not
        affect the run
      </div>
    </section>
  );
}
