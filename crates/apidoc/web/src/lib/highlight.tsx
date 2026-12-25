import React from "react";
import type { WireExample } from "@/types/spec";

export type HighlightSurface = "dark" | "adaptive";

interface SynPalette {
  key: string;
  str: string;
  num: string;
  kw: string;
  fn: string;
  type: string;
  const: string;
  punct: string;
  comment: string;
  plain: string;
  host: string;
}

function palette(surface: HighlightSurface): SynPalette {
  if (surface === "adaptive") {
    return {
      key: "syn-key",
      str: "syn-str",
      num: "syn-num",
      kw: "syn-kw",
      fn: "syn-fn",
      type: "syn-type",
      const: "syn-const",
      punct: "syn-punct",
      comment: "syn-comment",
      plain: "text-foreground",
      host: "text-muted-foreground",
    };
  }
  return {
    key: "text-sky-300",
    str: "text-emerald-300",
    num: "text-amber-300",
    kw: "text-violet-300",
    fn: "text-blue-300",
    type: "text-teal-300",
    const: "text-rose-300",
    punct: "text-zinc-500",
    comment: "italic text-zinc-500",
    plain: "text-zinc-200",
    host: "text-zinc-400",
  };
}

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

function renderPercentEncoded(
  str: string,
  p: SynPalette,
  keyPrefix: string,
  baseCls?: string
): React.ReactNode[] {
  const re = /%[0-9A-Fa-f]{2}/g;
  const out: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of str.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) {
      const seg = str.slice(last, idx);
      out.push(
        baseCls ? (
          <span key={`${keyPrefix}-t-${k++}`} className={baseCls}>
            {seg}
          </span>
        ) : (
          seg
        )
      );
    }
    out.push(
      <span key={`${keyPrefix}-e-${k++}`} className={p.num}>
        {m[0]}
      </span>
    );
    last = idx + m[0].length;
  }
  if (last < str.length) {
    const tail = str.slice(last);
    out.push(
      baseCls ? (
        <span key={`${keyPrefix}-t-${k++}`} className={baseCls}>
          {tail}
        </span>
      ) : (
        tail
      )
    );
  }
  return out;
}

export function renderHighlightedJson(
  str: string,
  surface: HighlightSurface = "dark"
): React.ReactNode[] {
  const p = palette(surface);
  const re =
    /("(?:\\.|[^"\\])*")(\s*:)?|\b(true|false|null)\b|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|([{}\[\],:])/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of str.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(str.slice(last, idx));
    if (m[1] !== undefined) {
      if (m[2] !== undefined) {
        nodes.push(
          <span key={k++} className={p.key}>
            {m[1]}
          </span>
        );
        const colonIdx = m[2].indexOf(":");
        if (colonIdx > 0) nodes.push(m[2].slice(0, colonIdx));
        nodes.push(
          <span key={k++} className={p.punct}>
            :
          </span>
        );
      } else {
        nodes.push(
          <span key={k++} className={p.str}>
            {m[1]}
          </span>
        );
      }
    } else if (m[3] !== undefined) {
      nodes.push(
        <span key={k++} className={`font-medium ${p.kw}`}>
          {m[3]}
        </span>
      );
    } else if (m[4] !== undefined) {
      nodes.push(
        <span key={k++} className={p.num}>
          {m[4]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className={p.punct}>
          {m[5]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < str.length) nodes.push(str.slice(last));
  return nodes;
}

function renderQueryPairValue(
  val: string,
  p: SynPalette,
  keyPrefix: string
): React.ReactNode {
  if (!val) return null;
  if (val.startsWith("<") && val.endsWith(">")) {
    return <span className={p.comment}>{val}</span>;
  }
  if (/^-?\d+(?:\.\d+)?$/.test(val)) {
    return <span className={p.num}>{val}</span>;
  }
  if (/^(?:true|false|null)$/.test(val)) {
    return <span className={p.kw}>{val}</span>;
  }
  if (/%[0-9A-Fa-f]{2}/.test(val)) {
    return renderPercentEncoded(val, p, keyPrefix, p.str);
  }
  return <span className={p.str}>{val}</span>;
}

export function renderHighlightedQuery(
  str: string,
  surface: HighlightSurface = "dark",
  keyPrefix = "qs"
): React.ReactNode[] {
  const p = palette(surface);
  return str.split("&").flatMap((pair, i) => {
    const eq = pair.indexOf("=");
    const sep =
      i > 0 ? (
        <span key={`${keyPrefix}-s-${i}`} className={p.punct}>
          &amp;
        </span>
      ) : null;
    if (eq < 0) return [sep, pair];
    const key = pair.slice(0, eq);
    const val = pair.slice(eq + 1);
    return [
      sep,
      <span key={`${keyPrefix}-k-${i}`} className={p.key}>
        {key}
      </span>,
      <span key={`${keyPrefix}-e-${i}`} className={p.punct}>
        =
      </span>,
      <React.Fragment key={`${keyPrefix}-v-${i}`}>
        {renderQueryPairValue(val, p, `${keyPrefix}-${i}`)}
      </React.Fragment>,
    ];
  });
}

export function renderHighlightedCookie(
  str: string,
  surface: HighlightSurface = "dark"
): React.ReactNode[] {
  const p = palette(surface);
  const prefixMatch = /^(Cookie:\s*)(.*)$/i.exec(str);
  const body = prefixMatch ? prefixMatch[2] : str;
  const out: React.ReactNode[] = [];
  if (prefixMatch) {
    out.push(
      <span key="hdr" className={p.key}>
        Cookie
      </span>,
      <span key="colon" className={p.punct}>
        {prefixMatch[1].slice(6)}
      </span>
    );
  }
  body.split(";").forEach((part, i) => {
    if (i > 0) {
      out.push(
        <span key={`sc-${i}`} className={p.punct}>
          ;
        </span>
      );
    }
    const leadWs = /^\s*/.exec(part)?.[0] ?? "";
    const trimmed = part.slice(leadWs.length);
    if (leadWs) out.push(leadWs);
    const eq = trimmed.indexOf("=");
    if (eq < 0) {
      if (trimmed) {
        out.push(
          <span
            key={`raw-${i}`}
            className={trimmed.toLowerCase() === "none" ? p.comment : p.plain}
          >
            {trimmed}
          </span>
        );
      }
      return;
    }
    const k = trimmed.slice(0, eq);
    const v = trimmed.slice(eq + 1);
    out.push(
      <span key={`ck-${i}`} className={p.const}>
        {k}
      </span>,
      <span key={`eq-${i}`} className={p.punct}>
        =
      </span>,
      <span
        key={`cv-${i}`}
        className={v.startsWith("<") && v.endsWith(">") ? p.comment : p.str}
      >
        {v}
      </span>
    );
  });
  return out;
}

export function renderHighlightedUserAgent(
  str: string,
  surface: HighlightSurface = "dark"
): React.ReactNode[] {
  const p = palette(surface);
  const out: React.ReactNode[] = [];
  const re = /(;)|(\d+(?:\.\d+)+)|(<[a-zA-Z0-9_]+>)/g;
  let last = 0;
  let k = 0;
  for (const m of str.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) {
      out.push(
        <span key={`t-${k++}`} className={p.str}>
          {str.slice(last, idx)}
        </span>
      );
    }
    if (m[1]) {
      out.push(
        <span key={`s-${k++}`} className={p.punct}>
          ;
        </span>
      );
    } else if (m[2]) {
      out.push(
        <span key={`v-${k++}`} className={p.num}>
          {m[2]}
        </span>
      );
    } else {
      out.push(
        <span key={`p-${k++}`} className={p.comment}>
          {m[3]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < str.length) {
    out.push(
      <span key={`t-${k++}`} className={p.str}>
        {str.slice(last)}
      </span>
    );
  }
  return out;
}

function renderHighlightedHeaderValue(
  name: string,
  value: string,
  p: SynPalette
): React.ReactNode {
  const lower = name.toLowerCase();
  if (lower === "cookie") {
    return renderHighlightedCookie(value, "dark");
  }
  if (lower === "user-agent") {
    return renderHighlightedUserAgent(value, "dark");
  }
  if (lower === "content-type") {
    const parts = value.split(";");
    return parts.flatMap((part, i) => {
      if (i === 0) {
        return (
          <span key="mime" className={p.type}>
            {part}
          </span>
        );
      }
      const eq = part.indexOf("=");
      if (eq < 0) {
        return [
          <span key={`s-${i}`} className={p.punct}>
            ;
          </span>,
          <span key={`p-${i}`} className={p.plain}>
            {part}
          </span>,
        ];
      }
      return [
        <span key={`s-${i}`} className={p.punct}>
          ;
        </span>,
        <span key={`k-${i}`} className={p.key}>
          {part.slice(0, eq)}
        </span>,
        <span key={`e-${i}`} className={p.punct}>
          =
        </span>,
        <span key={`v-${i}`} className={p.str}>
          {part.slice(eq + 1)}
        </span>,
      ];
    });
  }
  return <span className={p.str}>{value}</span>;
}

export function renderHighlightedUrl(
  url: string,
  surface: HighlightSurface = "adaptive"
): React.ReactNode {
  const p = palette(surface);
  const qIdx = url.indexOf("?");
  const beforeQ = qIdx < 0 ? url : url.slice(0, qIdx);
  const query = qIdx < 0 ? null : url.slice(qIdx + 1);

  const originMatch = /^(https?:\/\/[^/?#]+)(.*)$/i.exec(beforeQ);
  const origin = originMatch ? originMatch[1] : "";
  const pathPart = originMatch ? originMatch[2] : beforeQ;

  const renderPathSegments = (path: string) => {
    const re = /(\/)|(\{[a-zA-Z0-9_-]+\})/g;
    const nodes: React.ReactNode[] = [];
    let last = 0;
    let k = 0;
    for (const m of path.matchAll(re)) {
      const idx = m.index ?? 0;
      if (idx > last) {
        nodes.push(
          <span key={`ps-${k++}`} className={surface === "dark" ? "font-semibold text-zinc-100" : "font-medium text-foreground"}>
            {path.slice(last, idx)}
          </span>
        );
      }
      if (m[1]) {
        nodes.push(
          <span key={`sl-${k++}`} className={p.punct}>
            /
          </span>
        );
      } else {
        nodes.push(
          <span key={`tp-${k++}`} className={p.key}>
            {m[2]}
          </span>
        );
      }
      last = idx + m[0].length;
    }
    if (last < path.length) {
      nodes.push(
        <span key={`ps-${k++}`} className={surface === "dark" ? "font-semibold text-zinc-100" : "font-medium text-foreground"}>
          {path.slice(last)}
        </span>
      );
    }
    return nodes;
  };

  return (
    <>
      {origin ? <span className={p.host}>{origin}</span> : null}
      {renderPathSegments(pathPart)}
      {query !== null ? (
        <>
          <span className={p.punct}>?</span>
          {renderHighlightedQuery(query, surface, "urlq")}
        </>
      ) : null}
    </>
  );
}

export function renderHighlightedHttp(
  method: string,
  url: string,
  headers: [string, string][],
  body?: string | null,
  contentType?: string | null
): React.ReactNode {
  const p = palette("dark");
  const up = method.toUpperCase();
  const methodCls = up.includes("/")
    ? "text-violet-400"
    : up.startsWith("POST")
      ? "text-sky-400"
      : up.startsWith("DELETE")
        ? "text-rose-400"
        : up.startsWith("PUT") || up.startsWith("PATCH")
          ? "text-amber-400"
          : "text-emerald-400";

  let bodyNode: React.ReactNode = null;
  if (body) {
    const trimmed = body.trim();
    if (/^<[^>]+>$/.test(trimmed)) {
      bodyNode = (
        <>
          {"\n\n"}
          <span className={p.comment}>{body}</span>
        </>
      );
    } else if (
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
          {renderHighlightedJson(pretty, "dark")}
        </>
      );
    } else if (contentType?.includes("form-urlencoded")) {
      bodyNode = (
        <>
          {"\n\n"}
          {renderHighlightedQuery(body, "dark", "fm")}
        </>
      );
    } else {
      bodyNode = (
        <>
          {"\n\n"}
          <span className={p.plain}>{body}</span>
        </>
      );
    }
  }

  return (
    <>
      <span className={`font-bold ${methodCls}`}>{method}</span>{" "}
      {renderHighlightedUrl(url, "dark")}
      {headers.map(([k, v], i) => (
        <React.Fragment key={i}>
          {"\n"}
          <span className={p.key}>{k}</span>
          <span className={p.punct}>: </span>
          {renderHighlightedHeaderValue(k, v, p)}
        </React.Fragment>
      ))}
      {bodyNode}
    </>
  );
}

export function renderHighlightedCurl(cmd: string): React.ReactNode[] {
  const p = palette("dark");
  const re =
    /('(?:[^']|'\\'')*')|(--?[a-zA-Z0-9-]+)|(\bcurl\b)|(\b(?:GET|POST|PUT|DELETE|PATCH|HEAD|OPTIONS)\b)|(\\\n)/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of cmd.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(cmd.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className={p.str}>
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <span key={k++} className={p.kw}>
          {m[2]}
        </span>
      );
    } else if (m[3]) {
      nodes.push(
        <span key={k++} className={p.fn}>
          {m[3]}
        </span>
      );
    } else if (m[4]) {
      nodes.push(
        <span key={k++} className={`font-semibold ${p.num}`}>
          {m[4]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className={p.punct}>
          {m[5]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < cmd.length) nodes.push(cmd.slice(last));
  return nodes;
}

export function renderHighlightedRust(
  code: string,
  surface: HighlightSurface = "dark"
): React.ReactNode[] {
  const p = palette(surface);
  const re =
    /(\/\/[^\n]*)|(#!?\[[^\]\n]*\])|(r#"(?:[\s\S]*?)"#|b?"(?:\\.|[^"\\])*")|('[a-z_][a-z0-9_]*\b)|(\b[a-z_][a-z0-9_]*!)|(\b(?:let|mut|async|await|use|fn|pub|struct|enum|impl|const|match|if|else|for|in|while|loop|return|where|type|mod|crate|super|self|Self|as|ref|move|true|false|Some|None|Ok|Err)\b)|(\b[A-Z][A-Z0-9_]{2,}\b)|(\b[A-Z][A-Za-z0-9_]*\b)|(\b(?:0x[0-9a-fA-F_]+|\d+(?:_\d+)*(?:\.\d+)?(?:u8|u16|u32|u64|u128|usize|i8|i16|i32|i64|i128|isize|f32|f64)?)\b)|(\.[a-z_][a-z0-9_]*(?=\s*\())|(\b[a-z_][a-z0-9_]*(?=\s*\())|(::|->|=>|\.\.=|\.\.|[?&|!{}()\[\]<>,;:=+\-*/])/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of code.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(code.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className={p.comment}>
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <span key={k++} className={p.const}>
          {m[2]}
        </span>
      );
    } else if (m[3]) {
      nodes.push(
        <span key={k++} className={p.str}>
          {m[3]}
        </span>
      );
    } else if (m[4]) {
      nodes.push(
        <span key={k++} className={p.num}>
          {m[4]}
        </span>
      );
    } else if (m[5]) {
      nodes.push(
        <span key={k++} className={p.fn}>
          {m[5]}
        </span>
      );
    } else if (m[6]) {
      nodes.push(
        <span key={k++} className={`font-medium ${p.kw}`}>
          {m[6]}
        </span>
      );
    } else if (m[7]) {
      nodes.push(
        <span key={k++} className={p.const}>
          {m[7]}
        </span>
      );
    } else if (m[8]) {
      nodes.push(
        <span key={k++} className={p.type}>
          {m[8]}
        </span>
      );
    } else if (m[9]) {
      nodes.push(
        <span key={k++} className={p.num}>
          {m[9]}
        </span>
      );
    } else if (m[10]) {
      nodes.push(
        <React.Fragment key={k++}>
          <span className={p.punct}>.</span>
          <span className={p.fn}>{m[10].slice(1)}</span>
        </React.Fragment>
      );
    } else if (m[11]) {
      nodes.push(
        <span key={k++} className={p.fn}>
          {m[11]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className={p.punct}>
          {m[12]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < code.length) nodes.push(code.slice(last));
  return nodes;
}

function renderFormulaFString(
  raw: string,
  p: SynPalette,
  keyPrefix: string
): React.ReactNode {
  const inner = raw.slice(2, -1);
  const parts: React.ReactNode[] = [
    <span key={`${keyPrefix}-f`} className={`font-medium ${p.kw}`}>
      f
    </span>,
    <span key={`${keyPrefix}-q0`} className={p.str}>
      &quot;
    </span>,
  ];
  let i = 0;
  let k = 0;
  while (i < inner.length) {
    const open = inner.indexOf("{", i);
    if (open < 0) {
      parts.push(
        <span key={`${keyPrefix}-s-${k++}`} className={p.str}>
          {inner.slice(i)}
        </span>
      );
      break;
    }
    if (open > i) {
      parts.push(
        <span key={`${keyPrefix}-s-${k++}`} className={p.str}>
          {inner.slice(i, open)}
        </span>
      );
    }
    const close = inner.indexOf("}", open + 1);
    if (close < 0) {
      parts.push(
        <span key={`${keyPrefix}-s-${k++}`} className={p.str}>
          {inner.slice(open)}
        </span>
      );
      break;
    }
    const expr = inner.slice(open + 1, close);
    parts.push(
      <span key={`${keyPrefix}-ob-${k++}`} className={p.punct}>
        {"{"}
      </span>,
      <React.Fragment key={`${keyPrefix}-ex-${k++}`}>
        {renderHighlightedFormula(expr, p.key === "syn-key" ? "adaptive" : "dark")}
      </React.Fragment>,
      <span key={`${keyPrefix}-cb-${k++}`} className={p.punct}>
        {"}"}
      </span>
    );
    i = close + 1;
  }
  parts.push(
    <span key={`${keyPrefix}-q1`} className={p.str}>
      &quot;
    </span>
  );
  return parts;
}

export function renderHighlightedFormula(
  formula: string,
  surface: HighlightSurface = "dark"
): React.ReactNode[] {
  const p = palette(surface);
  const re =
    /(\/\/[^\n]*)|(f"(?:\\.|[^"\\])*")|("(?:\\.|[^"\\])*")|(\b(?:if|else|for|in|while|and|or|not|non_empty|return|true|false|True|False)\b)|(\b[A-Za-z_][A-Za-z0-9_]*(?=\s*\())|(\b[a-z_][a-z0-9_]*(?=\s*=(?!=)))|(\b[A-Z][A-Z0-9_]{1,}\b)|(\b(?:0x[0-9a-fA-F]+|\d+(?:\.\d+)?(?:\s*(?:KiB|MiB|GiB|bytes|bits))?)\b)|(\*=|\+=|-=|\/\/|!=|==|<=|>=|[=+\-*/:,\[\]()])/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of formula.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(formula.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className={p.comment}>
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <React.Fragment key={k++}>
          {renderFormulaFString(m[2], p, `fs-${k}`)}
        </React.Fragment>
      );
    } else if (m[3]) {
      nodes.push(
        <span key={k++} className={p.str}>
          {m[3]}
        </span>
      );
    } else if (m[4]) {
      nodes.push(
        <span key={k++} className={`font-medium ${p.kw}`}>
          {m[4]}
        </span>
      );
    } else if (m[5]) {
      nodes.push(
        <span key={k++} className={p.fn}>
          {m[5]}
        </span>
      );
    } else if (m[6]) {
      nodes.push(
        <span key={k++} className={p.key}>
          {m[6]}
        </span>
      );
    } else if (m[7]) {
      nodes.push(
        <span key={k++} className={p.const}>
          {m[7]}
        </span>
      );
    } else if (m[8]) {
      nodes.push(
        <span key={k++} className={p.num}>
          {m[8]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className={p.punct}>
          {m[9]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < formula.length) nodes.push(formula.slice(last));
  return nodes;
}

const RUST_TYPE_KEYWORDS = new Set([
  "Option",
  "Vec",
  "Result",
  "Cow",
  "BTreeMap",
  "HashMap",
  "Map",
  "String",
  "str",
  "bool",
  "u8",
  "u16",
  "u32",
  "u64",
  "u128",
  "usize",
  "i8",
  "i16",
  "i32",
  "i64",
  "i128",
  "isize",
  "f32",
  "f64",
  "string",
  "integer",
  "number",
  "boolean",
  "object",
  "array",
  "null",
  "any",
  "enum",
  "joined",
  "by",
  "percent",
  "encoded",
]);

export function renderHighlightedRustType(
  ty: string,
  surface: HighlightSurface = "adaptive"
): React.ReactNode[] {
  const p = palette(surface);
  const re =
    /('[a-z_][a-z0-9_]*\b)|('[^']*')|(\b[A-Z][A-Z0-9_]{2,}\b)|(\b[A-Za-z_][A-Za-z0-9_]*\b)|(::|\[\]|[<>\[\]|&,():;])/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of ty.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(ty.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className={p.num}>
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <span key={k++} className={p.str}>
          {m[2]}
        </span>
      );
    } else if (m[3]) {
      nodes.push(
        <span key={k++} className={p.const}>
          {m[3]}
        </span>
      );
    } else if (m[4]) {
      const word = m[4];
      if (RUST_TYPE_KEYWORDS.has(word)) {
        nodes.push(
          <span key={k++} className={p.kw}>
            {word}
          </span>
        );
      } else if (/^[A-Z]/.test(word)) {
        nodes.push(
          <span key={k++} className={p.type}>
            {word}
          </span>
        );
      } else {
        nodes.push(word);
      }
    } else {
      nodes.push(
        <span key={k++} className={p.punct}>
          {m[5]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < ty.length) nodes.push(ty.slice(last));
  return nodes;
}

export function renderHighlightedValue(
  val: string,
  surface: HighlightSurface = "adaptive"
): React.ReactNode {
  const p = palette(surface);
  const trimmed = val.trim();
  if (!trimmed) return null;

  if (
    (trimmed.startsWith("{") && trimmed.endsWith("}")) ||
    (trimmed.startsWith("[") && trimmed.endsWith("]"))
  ) {
    return renderHighlightedJson(val, surface);
  }
  if (/^https?:\/\//i.test(trimmed)) {
    return renderHighlightedUrl(val, surface);
  }
  if (/^(?:true|false|null)$/.test(trimmed)) {
    return <span className={`font-medium ${p.kw}`}>{val}</span>;
  }
  if (
    /^-?\d+(?:\.\d+)?$/.test(trimmed) ||
    /^0x[0-9a-fA-F]+$/i.test(trimmed) ||
    /^[0-9a-fA-F]{32}$/.test(trimmed) ||
    /^[0-9a-fA-F]{40}$/.test(trimmed) ||
    /^[0-9a-fA-F]{64}$/.test(trimmed)
  ) {
    return <span className={p.num}>{val}</span>;
  }
  if (/^<\s*[^>]+>$/.test(trimmed)) {
    return <span className={p.comment}>{val}</span>;
  }
  if (/^\d+(?:\s*,\s*\d+)+$/.test(trimmed)) {
    return val.split(",").flatMap((seg, i) => [
      i > 0 ? (
        <span key={`c-${i}`} className={p.punct}>
          ,
        </span>
      ) : null,
      <span key={`n-${i}`} className={p.num}>
        {seg}
      </span>,
    ]);
  }
  if (/%[0-9A-Fa-f]{2}/.test(trimmed)) {
    return renderPercentEncoded(val, p, "val", p.str);
  }
  if (/^[a-zA-Z0-9_.-]+=[^=\s]+(?:&[a-zA-Z0-9_.-]+=[^&\s]*)*$/.test(trimmed)) {
    return renderHighlightedQuery(val, surface, "vq");
  }
  if (trimmed.startsWith("/") && !trimmed.includes("://")) {
    return val.split("/").flatMap((seg, i) => [
      i > 0 ? (
        <span key={`sl-${i}`} className={p.punct}>
          /
        </span>
      ) : null,
      seg ? (
        <span key={`sg-${i}`} className={p.str}>
          {seg}
        </span>
      ) : null,
    ]);
  }
  return <span className={p.str}>{val}</span>;
}

export function renderHighlightedSigning(
  text: string,
  surface: HighlightSurface = "adaptive"
): React.ReactNode[] {
  const p = palette(surface);
  const re =
    /(\bNone\b)|(\/[a-zA-Z0-9/_.-]+\/?)|(\b[a-zA-Z0-9_]+=[^\s,+)]+)|(\b[A-Z][A-Z0-9_]{1,}\b)|(\b[A-Z][A-Za-z0-9_]+\b)|([+(),])/g;
  const nodes: React.ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of text.matchAll(re)) {
    const idx = m.index ?? 0;
    if (idx > last) nodes.push(text.slice(last, idx));
    if (m[1]) {
      nodes.push(
        <span key={k++} className={p.comment}>
          {m[1]}
        </span>
      );
    } else if (m[2]) {
      nodes.push(
        <React.Fragment key={k++}>
          {renderHighlightedUrl(m[2], surface)}
        </React.Fragment>
      );
    } else if (m[3]) {
      nodes.push(
        <React.Fragment key={k++}>
          {renderHighlightedQuery(m[3], surface, `sg-${k}`)}
        </React.Fragment>
      );
    } else if (m[4]) {
      nodes.push(
        <span key={k++} className={p.const}>
          {m[4]}
        </span>
      );
    } else if (m[5]) {
      nodes.push(
        <span key={k++} className={p.type}>
          {m[5]}
        </span>
      );
    } else {
      nodes.push(
        <span key={k++} className={p.punct}>
          {m[6]}
        </span>
      );
    }
    last = idx + m[0].length;
  }
  if (last < text.length) nodes.push(text.slice(last));
  return nodes;
}

export function renderHighlightedInlineCode(
  code: string,
  surface: HighlightSurface = "adaptive"
): React.ReactNode {
  const p = palette(surface);
  const trimmed = code.trim();
  if (!trimmed) return code;

  // JSON snippet
  if (
    (trimmed.startsWith("{") && trimmed.endsWith("}")) ||
    (trimmed.startsWith("[") && trimmed.endsWith("]"))
  ) {
    return renderHighlightedJson(code, surface);
  }
  // HTTP method + path
  const httpMatch = /^(GET|POST|PUT|DELETE|PATCH|HEAD)\s+(\S+)$/.exec(trimmed);
  if (httpMatch) {
    const up = httpMatch[1];
    const mCls =
      up === "POST"
        ? p.key
        : up === "DELETE"
          ? p.const
          : up === "PUT" || up === "PATCH"
            ? p.num
            : p.str;
    return (
      <>
        <span className={`font-semibold ${mCls}`}>{httpMatch[1]}</span>{" "}
        {renderHighlightedUrl(httpMatch[2], surface)}
      </>
    );
  }
  // Full URL or POSIX API path
  if (/^https?:\/\//i.test(trimmed) || /^\/[a-zA-Z0-9_.*{}/?&=-]+$/.test(trimmed)) {
    return renderHighlightedUrl(code, surface);
  }
  // Comparisons or key=value pairs (e.g. errno == 0, method=query&type=16)
  if (/^[a-zA-Z0-9_.-]+\s*(?:==|!=|<=|>=|=)\s*[^=]+$/.test(trimmed)) {
    const cmp = /^([a-zA-Z0-9_.-]+)(\s*(?:==|!=|<=|>=|=)\s*)(.+)$/.exec(trimmed);
    if (cmp && !cmp[3].includes("&")) {
      return (
        <>
          <span className={p.key}>{cmp[1]}</span>
          <span className={p.punct}>{cmp[2]}</span>
          {renderHighlightedValue(cmp[3], surface)}
        </>
      );
    }
    return renderHighlightedQuery(code, surface, "icq");
  }
  // Rust qualified path or function call (Foo::Bar, foo(...))
  if (trimmed.includes("::") || /^[a-zA-Z_][a-zA-Z0-9_.]*\([^)]*\)$/.test(trimmed)) {
    return renderHighlightedRust(code, surface);
  }
  // Pure boolean/null
  if (/^(?:true|false|null|None|Some)$/.test(trimmed)) {
    return <span className={p.kw}>{code}</span>;
  }
  // Pure number / hex / version
  if (/^-?\d+(?:\.\d+)?$/.test(trimmed) || /^0x[0-9a-fA-F]+$/i.test(trimmed)) {
    return <span className={p.num}>{code}</span>;
  }
  // ALL_CAPS constant
  if (/^[A-Z][A-Z0-9_]{2,}$/.test(trimmed)) {
    return <span className={p.const}>{code}</span>;
  }
  // Plain single identifier - leave clean foreground for readability
  return code;
}

export function renderHighlightedCodeBlock(
  code: string,
  lang?: string
): React.ReactNode {
  const norm = (lang || "").trim().toLowerCase();
  if (norm === "rust" || norm === "rs") {
    return renderHighlightedRust(code, "dark");
  }
  if (norm === "json" || norm === "jsonc") {
    return renderHighlightedJson(code, "dark");
  }
  if (norm === "curl" || norm === "sh" || norm === "bash" || norm === "shell") {
    return renderHighlightedCurl(code);
  }
  if (norm === "http") {
    const lines = code.split("\n");
    const first = lines[0] || "";
    const fm = /^([A-Z]+(?:\s*\/\s*[A-Z]+)?)\s+(\S+)/.exec(first);
    if (fm) {
      const headers: [string, string][] = [];
      let i = 1;
      for (; i < lines.length; i++) {
        if (!lines[i].trim()) {
          i++;
          break;
        }
        const colon = lines[i].indexOf(":");
        if (colon > 0) {
          headers.push([lines[i].slice(0, colon), lines[i].slice(colon + 1).trimStart()]);
        }
      }
      const body = i < lines.length ? lines.slice(i).join("\n") : null;
      const ct = headers.find(([k]) => k.toLowerCase() === "content-type")?.[1] ?? null;
      return renderHighlightedHttp(fm[1], fm[2], headers, body, ct);
    }
  }
  return renderHighlightedFormula(code, "dark");
}
