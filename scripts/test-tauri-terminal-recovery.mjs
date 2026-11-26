import assert from "node:assert/strict";
import test from "node:test";
import { planTerminalPage } from "../apps/tauri/src/terminal-recovery.ts";

const frame = sequence => ({ sequence, bytes_base64: "YQ==" });
const cursor = { streamId: "one", sequence: 1, partial: false };
const page = { stream_id: "one", first_available_sequence: 1, next_sequence: 2,
  latest_sequence: 2, gap: false, frames: [frame(2)] };

test("contiguous frames append without resetting the view", () => {
  const plan = planTerminalPage(cursor, page);
  assert.equal(plan.action, "append");
  assert.equal(plan.cursor.sequence, 2);
  assert.equal(plan.cursor.partial, false);
});

test("eviction clears the view and skips retained mid-stream bytes", () => {
  const plan = planTerminalPage(cursor, { ...page, gap: true, latest_sequence: 9 });
  assert.equal(plan.action, "reset_to_tail");
  assert.deepEqual(plan.frames, []);
  assert.deepEqual(plan.cursor, { streamId: "one", sequence: 9, partial: true });
});

test("a changed stream or missing frame never appends to old screen state", () => {
  assert.equal(planTerminalPage(cursor, { ...page, stream_id: "two" }).action, "reset_to_tail");
  assert.equal(planTerminalPage(cursor, { ...page, frames: [frame(3)], next_sequence: 3 }).action, "reset_to_tail");
});
