export const BYTES_PER_MB = 1_000_000;

export function bytesToMegabytes(bytes: number): string {
  return String(Math.ceil(bytes / BYTES_PER_MB));
}

export function megabytesToBytes(text: string): number | null {
  if (!/^\d+$/.test(text.trim())) return null;
  const bytes = Number(text.trim()) * BYTES_PER_MB;
  return Number.isSafeInteger(bytes) && bytes > 0 ? bytes : null;
}

export function policyBytesFromMegabytes(
  text: string,
  originalBytes: number | null,
): number | null {
  const enteredBytes = megabytesToBytes(text);
  if (enteredBytes === null) return null;
  return originalBytes !== null && text.trim() === bytesToMegabytes(originalBytes)
    ? originalBytes
    : enteredBytes;
}

export function stepMegabytes(text: string, direction: -1 | 1): string | null {
  const current = megabytesToBytes(text);
  if (current === null) return null;
  const next = current + direction * BYTES_PER_MB;
  return Number.isSafeInteger(next) && next > 0 ? bytesToMegabytes(next) : null;
}

export function formatMegabytes(bytes: number | null): string {
  if (bytes === null) return "unavailable";
  if (bytes > 0 && bytes < BYTES_PER_MB) return "<1 MB";
  return `${Math.ceil(bytes / BYTES_PER_MB).toLocaleString()} MB`;
}
