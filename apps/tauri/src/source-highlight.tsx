import { memo, type ReactNode } from "react";
import "./source-highlight.css";

const shellToken =
  /#[^\n]*|"(?:\\.|[^"\\])*"|'[^']*'|\$\{[^}]*\}|\$[A-Za-z_][A-Za-z0-9_]*|\b(?:if|then|else|elif|fi|for|in|do|done|while|case|esac|function|export|local|readonly|unset|set|source|return|exit)\b/g;
const inlineCode = /(`+)([^`]|(?!\1)`)*\1/g;

function tokenParts(text: string, pattern: RegExp, kind: (token: string) => string): ReactNode[] {
  const parts: ReactNode[] = [];
  let end = 0;
  pattern.lastIndex = 0;
  for (const match of text.matchAll(pattern)) {
    const start = match.index;
    if (start > end) parts.push(text.slice(end, start));
    parts.push(
      <span className={`source-token-${kind(match[0])}`} key={start}>
        {match[0]}
      </span>,
    );
    end = start + match[0].length;
  }
  if (end < text.length) parts.push(text.slice(end));
  return parts;
}

function shellKind(token: string): string {
  if (token.startsWith("#")) return "comment";
  if (token.startsWith("$")) return "variable";
  if (token.startsWith('"') || token.startsWith("'")) return "string";
  return "keyword";
}

function markdownLine(line: string): ReactNode {
  if (/^ {0,3}#{1,6}(?:[ \t]|$)/.test(line)) {
    return <span className="source-token-heading">{line}</span>;
  }
  const marker = line.match(/^( {0,3}(?:>|[-*+]|\d+[.)])(?:[ \t]|$))/);
  if (marker) {
    return (
      <>
        <span className="source-token-marker">{marker[0]}</span>
        {tokenParts(line.slice(marker[0].length), inlineCode, () => "inline-code")}
      </>
    );
  }
  return tokenParts(line, inlineCode, () => "inline-code");
}

function highlightedSource(source: string): ReactNode[] {
  const lines = source.split("\n");
  const result: ReactNode[] = [];
  let fence: { marker: string; width: number; shell: boolean } | null = null;
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    const marker = line.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    let content: ReactNode;
    if (fence) {
      const closing =
        marker &&
        marker[1][0] === fence.marker &&
        marker[1].length >= fence.width &&
        marker[2].trim() === "";
      if (closing) {
        content = <span className="source-token-fence">{line}</span>;
        fence = null;
      } else {
        content = fence.shell ? tokenParts(line, shellToken, shellKind) : line;
      }
    } else if (marker) {
      fence = {
        marker: marker[1][0],
        width: marker[1].length,
        shell: /^(?:bash|sh|shell|zsh)(?:[ \t]|$)/i.test(marker[2].trimStart()),
      };
      content = <span className="source-token-fence">{line}</span>;
    } else {
      content = markdownLine(line);
    }
    result.push(
      <span key={index}>
        {content}
        {index < lines.length - 1 ? "\n" : ""}
      </span>,
    );
  }
  return result;
}

export const SourceHighlight = memo(function SourceHighlight({ source }: { source: string }) {
  return (
    <pre className="source" aria-label="Stored runbook Markdown">
      <code>{highlightedSource(source)}</code>
    </pre>
  );
});
