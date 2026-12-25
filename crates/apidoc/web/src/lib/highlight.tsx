import React from "react";
import type { WireExample } from "@/types/spec";

export function buildCurlCommand(w: WireExample): string {
  const parts = [`curl -X ${w.method} '${w.full_url.replace(/'/g, "'\\''")}'`];
  for (const [k, v] of w.headers) {
    parts.push(`  -H '${k}: ${v.replace(/'/g, "'\\''")}'`);
  }
  if (w.body_preview) {
    if (
      w.body_content_type === "application/octet-stream" ||
      /^<\d+ raw bytes>$/.test(w.body_preview)
    ) {
      parts.push(`  --data-binary '@chunk.bin'`);
    } else {
      parts.push(`  --data-raw '${w.body_preview.replace(/'/g, "'\\''")}'`);
    }
  }
  return parts.join(" \\\n");
}

export function buildRawHttp(w: WireExample, url: string): string {
  const headers = w.headers.map(([k, v]) => `${k}: ${v}`).join("\n");
  return `${w.method} ${url}\n${headers}${w.body_preview ? `\n\n${w.body_preview}` : ""}`;
}

export function renderHighlightedJson(str: string): React.ReactNode[] {
  const re =
    /("(?:\\.|[^"\\])*")(\s*:)?|\b(true|false|null)\b|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of str.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(str.slice(last, idx));
    if (m[1] !== undefined) {
      if (m[2] !== undefined) {
        nodes.push(
          <span key={k++} className="text-sky-300">
            {m[1]}
          </span>
        );
        nodes.push(m[2]);
      } else {
        nodes.push(
          <span key={k++} className="text-emerald-300">
            {m[1]}
          </span>
        );
      }
    } else if (m[3] !== undefined) {
      nodes.push(
        <span key={k++} className="text-violet-300">
          {m[3]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className="text-amber-300">
          {m[0]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < str.length) nodes.push(str.slice(last));
  return nodes;
}

function renderFormPairs(str: string, keyPrefix: string): React.ReactNode[] {
  return str.split("&").flatMap((pair, i) => {
    const eq = pair.indexOf("=");
    const sep =
      i > 0 ? (
        <span key={`${keyPrefix}-s-${i}`} className="text-zinc-500">
          &amp;
        </span>
      ) : null;
    if (eq < 0) return [sep, pair];
    return [
      sep,
      <span key={`${keyPrefix}-k-${i}`} className="text-sky-300">
        {pair.slice(0, eq)}
      </span>,
      <span key={`${keyPrefix}-e-${i}`} className="text-zinc-500">
        =
      </span>,
      <span key={`${keyPrefix}-v-${i}`} className="text-zinc-300">
        {pair.slice(eq + 1)}
      </span>,
    ];
  });
}

export function renderHighlightedHttp(
  method: string,
  url: string,
  headers: [string, string][],
  body?: string | null,
  contentType?: string | null
): React.ReactNode {
  const up = method.toUpperCase();
  const methodCls = up.includes("/")
    ? "text-violet-400"
    : up.startsWith("POST")
      ? "text-sky-400"
      : "text-emerald-400";

  const qIdx = url.indexOf("?");
  const urlEl =
    qIdx < 0 ? (
      <span className="font-semibold text-zinc-100">{url}</span>
    ) : (
      <>
        <span className="font-semibold text-zinc-100">
          {url.slice(0, qIdx)}
        </span>
        <span className="text-zinc-500">?</span>
        {renderFormPairs(url.slice(qIdx + 1), "qs")}
      </>
    );

  let bodyNode: React.ReactNode = null;
  if (body) {
    const trimmed = body.trim();
    if (
      contentType?.includes("json") ||
      trimmed.startsWith("{") ||
      trimmed.startsWith("[")
    ) {
      let pretty = body;
      try {
        pretty = JSON.stringify(JSON.parse(trimmed), null, 2);
      } catch {
        pretty = body;
      }
      bodyNode = (
        <>
          {"\n\n"}
          {renderHighlightedJson(pretty)}
        </>
      );
    } else if (contentType?.includes("form-urlencoded")) {
      bodyNode = (
        <>
          {"\n\n"}
          {renderFormPairs(body, "fm")}
        </>
      );
    } else {
      bodyNode = (
        <>
          {"\n\n"}
          <span className="text-zinc-300">{body}</span>
        </>
      );
    }
  }

  return (
    <>
      <span className={`font-bold ${methodCls}`}>{method}</span> {urlEl}
      {headers.map(([k, v], i) => (
        <React.Fragment key={i}>
          {"\n"}
          <span className="text-sky-300">{k}</span>
          <span className="text-zinc-500">: </span>
          <span className="text-zinc-300">{v}</span>
        </React.Fragment>
      ))}
      {bodyNode}
    </>
  );
}

export function renderHighlightedCurl(cmd: string): React.ReactNode[] {
  const re =
    /('[^']*')|(--?[a-zA-Z0-9-]+)|(\bcurl\b)|(\b(?:GET|POST|PUT|DELETE|PATCH)\b)|(\\\n)/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of cmd.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(cmd.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className="text-emerald-300">
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <span key={k++} className="text-violet-300">
          {m[2]}
        </span>
      );
    } else if (m[3]) {
      nodes.push(
        <span key={k++} className="text-sky-300">
          {m[3]}
        </span>
      );
    } else if (m[4]) {
      nodes.push(
        <span key={k++} className="font-semibold text-amber-300">
          {m[4]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className="text-zinc-500">
          {m[5]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < cmd.length) nodes.push(cmd.slice(last));
  return nodes;
}

export function renderHighlightedRust(code: string): React.ReactNode[] {
  const re =
    /(\/\/[^\n]*)|("(?:\\.|[^"\\])*")|(\b(?:let|mut|async|await|use|fn|pub|struct|enum|impl|const|match|if|else|for|in|return|true|false|Some|None|Ok|Err)\b|\bvec!)|(\b[A-Z][A-Za-z0-9_]*\b)|(\b\d+(?:_\d+)*(?:u8|u16|u32|u64|usize|i32|i64)?\b)|(\.[a-z_][a-z0-9_]*(?=\s*\())/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of code.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(code.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className="italic text-zinc-500">
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <span key={k++} className="text-emerald-300">
          {m[2]}
        </span>
      );
    } else if (m[3]) {
      nodes.push(
        <span key={k++} className="font-medium text-violet-300">
          {m[3]}
        </span>
      );
    } else if (m[4]) {
      nodes.push(
        <span key={k++} className="text-sky-300">
          {m[4]}
        </span>
      );
    } else if (m[5]) {
      nodes.push(
        <span key={k++} className="text-amber-300">
          {m[5]}
        </span>
      );
    } else if (m[6]) {
      nodes.push(
        <React.Fragment key={k++}>
          <span className="text-zinc-500">.</span>
          <span className="text-blue-300">{m[6].slice(1)}</span>
        </React.Fragment>
      );
    }
    last = idx + m[0].length;
  }
  if (last < code.length) nodes.push(code.slice(last));
  return nodes;
}
