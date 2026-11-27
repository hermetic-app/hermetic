import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Terminal } from "@xterm/xterm";
import { planTerminalPage, type TerminalPage } from "./terminal-recovery";
import "@xterm/xterm/css/xterm.css";
import "./terminal-view.css";

const partialMessage = "Earlier terminal bytes are unavailable. This view was cleared and resumes with new output only; its screen state may differ from the shell.";

function decode(base64: string): Uint8Array {
  const binary = atob(base64);
  return Uint8Array.from(binary, character => character.charCodeAt(0));
}

export function TerminalView({ runId }: { runId: string }) {
  const host = useRef<HTMLDivElement>(null);
  const [status, setStatus] = useState("Connecting to live output…");
  const [partial, setPartial] = useState(false);

  useEffect(() => {
    if (!host.current) return;
    const terminal = new Terminal({
      cols: 80,
      rows: 24,
      disableStdin: true,
      cursorBlink: false,
      scrollback: 1000,
      fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
      fontSize: 12,
      theme: { background: "#111b16", foreground: "#d9e9d9" },
      linkHandler: { activate: () => {} },
    });
    terminal.open(host.current);
    let active = true;
    let timer: number | undefined;
    let streamId: string | null = null;
    let cursor = 0;
    let resyncToTail = false;
    let partialView = false;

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
              await new Promise<void>(resolve => terminal.write(decode(frame.bytes_base64), resolve));
              if (!active) return;
            }
            applyingFrames = false;
            streamId = plan.cursor.streamId;
            cursor = plan.cursor.sequence;
            setStatus(partialView ? "Partial live view" : "Live · read only");
            if (cursor < page.latest_sequence) delay = 0;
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
          setStatus("Terminal stream changed or contained an invalid frame. Reconnecting from new output…");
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
      terminal.dispose();
    };
  }, [runId]);

  return <section className="terminal-panel" aria-label="Read-only live terminal">
    <div className="terminal-heading"><strong>Live terminal</strong><span>{status}</span></div>
    {partial && <div className="terminal-warning">{partialMessage}</div>}
    <div className="terminal-host" ref={host} />
    <div className="terminal-footnote">80 × 24 grid matches the controller's initial PTY size · best-effort masked live output · keyboard input and links disabled · closing this view does not affect the run</div>
  </section>;
}
