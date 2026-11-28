export type TerminalFrame = { sequence: number; bytes_base64: string };
export type TerminalPage = {
  stream_id: string;
  first_available_sequence: number;
  next_sequence: number;
  latest_sequence: number;
  gap: boolean;
  frames: TerminalFrame[];
};
export type TerminalCursor = { streamId: string | null; sequence: number; partial: boolean };
export type TerminalPlan =
  | { action: "append"; frames: TerminalFrame[]; cursor: TerminalCursor }
  | { action: "reset_to_tail"; frames: []; cursor: TerminalCursor };

export function planTerminalPage(cursor: TerminalCursor, page: TerminalPage): TerminalPlan {
  const changedStream = cursor.streamId !== null && cursor.streamId !== page.stream_id;
  let expected = cursor.sequence + 1;
  const contiguous = page.frames.every((frame) => {
    const valid = frame.sequence === expected;
    expected = frame.sequence + 1;
    return valid;
  });
  const matchingEnd = page.next_sequence === (page.frames.at(-1)?.sequence ?? cursor.sequence);
  if (
    changedStream ||
    page.gap ||
    !contiguous ||
    !matchingEnd ||
    page.latest_sequence < page.next_sequence
  ) {
    return {
      action: "reset_to_tail",
      frames: [],
      cursor: { streamId: page.stream_id, sequence: page.latest_sequence, partial: true },
    };
  }
  return {
    action: "append",
    frames: page.frames,
    cursor: { streamId: page.stream_id, sequence: page.next_sequence, partial: cursor.partial },
  };
}
