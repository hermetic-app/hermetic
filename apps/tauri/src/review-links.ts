export function reviewVersionId(raw: string): string | null {
  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    return null;
  }
  if (
    url.protocol !== "hermetic:" ||
    url.username ||
    url.password ||
    url.port ||
    url.search ||
    url.hash
  ) {
    return null;
  }
  const path =
    url.hostname === "review"
      ? url.pathname
      : url.hostname === ""
        ? url.pathname.replace(/^\/review(?=\/)/, "")
        : "";
  const match = /^\/version\/([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})$/i.exec(path);
  return match?.[1].toLowerCase() ?? null;
}
