import React from "react";
import { ArrowUpRight } from "lucide-react";
import {
  describeSchemaNode,
  formatProducerSummary,
  hrefForTip,
  resolveRefTip,
  resolveVarId,
  type IndexedSpec,
} from "@/lib/spec";
import {
  cleanEndpointSummary,
  cleanEnumDesc,
  cleanFieldDesc,
} from "@/lib/cleanText";
import {
  renderHighlightedCodeBlock,
  renderHighlightedCookie,
  renderHighlightedFormula,
  renderHighlightedInlineCode,
  renderHighlightedQuery,
  renderHighlightedSigning,
  renderHighlightedUrl,
  renderHighlightedUserAgent,
  renderHighlightedValue,
} from "@/lib/highlight";
import { Badge, CopyButton, MethodBadge } from "@/components/ui/primitives";
import {
  HoverCard,
  HoverCardContent,
  HoverCardTrigger,
} from "@/components/ui/radix";
import { cn } from "@/lib/utils";

function highlightTokens(
  text: string,
  tokens: string[] | undefined,
  keyPrefix: string
): React.ReactNode {
  if (!tokens?.length) return text;
  const uniq = Array.from(new Set(tokens.filter((t) => t.length >= 2))).sort(
    (a, b) => b.length - a.length
  );
  if (!uniq.length) return text;
  const pattern = new RegExp(
    `(${uniq.map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`,
    "gi"
  );
  return text.split(pattern).map((part, idx) =>
    idx % 2 === 1 ? (
      <mark
        key={`${keyPrefix}-${idx}`}
        className="rounded-xs bg-amber-300/45 px-0.5 text-foreground dark:bg-amber-400/30"
      >
        {part}
      </mark>
    ) : (
      part
    )
  );
}

export function HighlightText({
  text,
  tokens,
}: {
  text: string;
  tokens?: string[];
}) {
  return <>{highlightTokens(text, tokens, "hl")}</>;
}

/**
 * Renders a concise, non-overflowing link to a token's producer endpoint.
 * Strips long fixed query parameters inline while preserving the exact endpoint & JSON field.
 */
export function ProducerDisplay({
  db,
  producedBy,
  endpointId,
}: {
  db: IndexedSpec;
  producedBy: string;
  endpointId?: string | null;
}) {
  const parsed = formatProducerSummary(producedBy);
  const content =
    parsed.method && parsed.path ? (
      <span className="inline-flex flex-wrap items-center gap-1.5 min-w-0 max-w-full">
        <MethodBadge method={parsed.method} className="text-[10px] py-0" />
        <span className="font-mono text-xs break-all text-foreground">
          {renderHighlightedUrl(parsed.path, "adaptive")}
        </span>
        {parsed.queryCount > 0 ? (
          <span className="font-mono text-[10.5px] text-muted-foreground">
            +{parsed.queryCount} fixed
          </span>
        ) : null}
        {parsed.field ? (
          <span className="font-mono text-[11px] text-muted-foreground">
            → <code className="syn-key">{parsed.field}</code>
          </span>
        ) : null}
      </span>
    ) : (
      <span className="break-words text-foreground">{producedBy}</span>
    );

  if (endpointId && db.epById.has(endpointId)) {
    return (
      <RefHover db={db} tip={`endpoint:${endpointId}`}>
        <a
          href={`#endpoint/${encodeURIComponent(endpointId)}`}
          className="inline-flex max-w-full items-center gap-1 hover:underline underline-offset-2"
        >
          {content}
        </a>
      </RefHover>
    );
  }
  return content;
}

function HoverPreviewBody({ db, tip }: { db: IndexedSpec; tip: string }) {
  const idx = tip.indexOf(":");
  if (idx < 0) return null;
  const kind = tip.slice(0, idx);
  const key = tip.slice(idx + 1);
  const href = hrefForTip(db, tip);

  if (kind === "enum") {
    const variants = db.enumByTy.get(key);
    if (!variants?.length) return null;
    const stacked = variants.some(
      (v) =>
        v.value.length > 8 || (v.name.split("::").pop()?.length ?? 0) > 12
    );
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Rust Enum ({variants.length})</span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Constants <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-mono text-sm font-semibold">{key}</div>
        <div className={cn("border-t border-border pt-2", stacked ? "space-y-2.5" : "space-y-1.5")}>
          {variants.slice(0, 8).map((v) => {
            const cleanDesc = cleanEnumDesc(v.description, v.value);
            const variantName = v.name.split("::").pop();
            if (stacked) {
              return (
                <div key={v.id} className="space-y-0.5 min-w-0">
                  <div className="flex flex-wrap items-baseline gap-1.5 min-w-0">
                    <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] font-semibold break-all">
                      {renderHighlightedValue(v.value, "adaptive")}
                    </code>
                    <span className="font-mono text-[11px] font-medium text-foreground">
                      {variantName}
                    </span>
                  </div>
                  {cleanDesc ? (
                    <div className="text-muted-foreground leading-snug break-words">
                      <InlineMd db={db} text={cleanDesc} links={false} />
                    </div>
                  ) : null}
                </div>
              );
            }
            return (
              <div key={v.id} className="flex items-baseline gap-2 min-w-0">
                <code className="shrink-0 rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] font-semibold">
                  {renderHighlightedValue(v.value, "adaptive")}
                </code>
                <span className="font-mono text-[11px] font-medium text-foreground shrink-0">
                  {variantName}
                </span>
                <span className="min-w-0 text-muted-foreground leading-snug break-words">
                  <InlineMd db={db} text={cleanDesc} links={false} />
                </span>
              </div>
            );
          })}
          {variants.length > 8 ? (
            <a
              href={href}
              className="block pt-0.5 text-[11px] text-muted-foreground hover:text-foreground"
            >
              +{variants.length - 8} more →
            </a>
          ) : null}
        </div>
      </div>
    );
  }

  if (kind === "profile") {
    const p = db.profById.get(key);
    if (!p) return null;
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Transport Profile</span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Inspect <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-semibold text-sm text-foreground">
          {p.name}{" "}
          <span className="font-mono text-xs font-normal text-muted-foreground">
            {p.id}
          </span>
        </div>
        <p className="text-muted-foreground leading-relaxed break-words">
          <InlineMd db={db} text={p.description} links={false} />
        </p>
        <div className="space-y-1 border-t border-border pt-2 font-mono text-[11px]">
          <div className="break-all">
            <span className="text-muted-foreground">Host: </span>
            {renderHighlightedUrl(p.host, "adaptive")}
          </div>
          <div className="break-words">
            <span className="text-muted-foreground">Signing: </span>
            {renderHighlightedSigning(p.signing_scheme, "adaptive")}
          </div>
        </div>
      </div>
    );
  }

  if (kind === "token") {
    const t = db.tokById.get(key);
    if (!t) return null;
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">
            Stage {t.stage} · {t.stage_label}
          </span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Token DAG <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="flex items-baseline gap-2">
          <span className="font-mono text-sm font-semibold">{t.name}</span>
          <span className="font-mono text-[11px] text-muted-foreground">
            {t.ty}
          </span>
        </div>
        <p className="text-muted-foreground leading-relaxed break-words">
          <InlineMd db={db} text={t.description} links={false} />
        </p>
        <div className="space-y-1.5 border-t border-border pt-2 min-w-0">
          <div className="flex flex-col gap-1 min-w-0">
            <span className="text-[11px] font-medium text-muted-foreground">
              Produced by
            </span>
            <div className="min-w-0 break-all">
              <ProducerDisplay
                db={db}
                producedBy={t.produced_by}
                endpointId={t.produced_by_endpoint}
              />
            </div>
          </div>
          {t.example ? (
            <div className="rounded bg-muted px-2 py-1 font-mono text-[11px] break-all text-foreground">
              {renderHighlightedValue(t.example, "adaptive")}
            </div>
          ) : null}
        </div>
      </div>
    );
  }

  if (kind === "const") {
    const c = db.constById.get(key);
    if (!c) return null;
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Constant · {c.group}</span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Open <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-mono text-sm font-semibold break-all">
          <span className="syn-const">{c.name}</span>{" "}
          <span className="syn-punct">=</span>{" "}
          {renderHighlightedValue(c.value, "adaptive")}
        </div>
        <p className="text-muted-foreground leading-relaxed break-words">
          <InlineMd
            db={db}
            text={cleanEnumDesc(c.description, c.value)}
            links={false}
          />
        </p>
        <div className="font-mono text-[11px] text-muted-foreground break-all border-t border-border pt-2">
          {c.rust_path} ({c.ty})
        </div>
      </div>
    );
  }

  if (kind === "encoding") {
    const e = db.encById.get(key);
    if (!e) return null;
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Wire Encoding</span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Glossary <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-semibold text-sm">
          {e.name}{" "}
          <span className="font-mono text-xs font-normal text-muted-foreground">
            {e.id}
          </span>
        </div>
        <p className="text-muted-foreground leading-relaxed break-words">
          <InlineMd db={db} text={e.rule} links={false} />
        </p>
        <div className="rounded bg-muted px-2 py-1.5 font-mono text-[11px] break-all space-y-0.5">
          <div>{renderHighlightedValue(e.example_input, "adaptive")}</div>
          <div>
            <span className="syn-punct">→ </span>
            {renderHighlightedValue(e.example_wire, "adaptive")}
          </div>
        </div>
      </div>
    );
  }

  if (kind === "schema") {
    const s = db.schemaById.get(key);
    if (!s) return null;
    const allProps = Object.entries(s.schema?.properties || {});
    const props = allProps.slice(0, 6);
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Request Schema</span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Full schema <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-mono text-sm font-semibold">{s.name}</div>
        {s.description ? (
          <p className="text-muted-foreground break-words">
            <InlineMd db={db} text={s.description} links={false} />
          </p>
        ) : null}
        {props.length ? (
          <div className="space-y-1.5 border-t border-border pt-2 text-[11px]">
            {props.map(([k, v]) => (
              <div key={k} className="flex items-baseline gap-2 min-w-0">
                <span className="font-mono font-semibold text-foreground shrink-0">
                  {k}
                </span>
                <span className="font-mono text-muted-foreground shrink-0">
                  {describeSchemaNode(v).label}
                </span>
                {v.description ? (
                  <span className="truncate text-muted-foreground/85">
                    <InlineMd
                      db={db}
                      text={cleanFieldDesc(v.description, k)}
                      links={false}
                    />
                  </span>
                ) : null}
              </div>
            ))}
            {allProps.length > 6 ? (
              <a
                href={href}
                className="block pt-0.5 text-[11px] text-muted-foreground hover:text-foreground"
              >
                +{allProps.length - 6} more fields →
              </a>
            ) : null}
          </div>
        ) : null}
      </div>
    );
  }

  if (kind === "algo") {
    const a = db.algoById.get(key);
    if (!a) return null;
    const sameSummary =
      a.summary.trim().replace(/\.$/, "") === a.name.trim().replace(/\.$/, "");
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Algorithm</span>
          <a href={href} className="inline-flex items-center gap-0.5 text-foreground hover:underline">
            Details <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-semibold text-sm">
          <InlineMd db={db} text={a.name} links={false} />
        </div>
        {!sameSummary && a.summary.trim() ? (
          <p className="text-muted-foreground break-words">
            <InlineMd db={db} text={a.summary} links={false} />
          </p>
        ) : null}
        <pre className="rounded bg-code-bg p-2 font-mono text-[11px] text-code-fg whitespace-pre-wrap break-all">
          {renderHighlightedFormula(a.formula, "dark")}
        </pre>
      </div>
    );
  }

  if (kind === "var") {
    const v = db.varById.get(key);
    if (!v) return null;
    const uniqueProds = Array.from(
      new Map(v.producers.map((p) => [p.endpoint.id, p])).values()
    );
    const uniqueCons = Array.from(
      new Map(v.consumers.map((c) => [c.endpoint.id, c])).values()
    );
    const otherAliases = v.aliases.filter((a) => a.toLowerCase() !== v.id);
    return (
      <div className="space-y-2.5 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
          <span className="font-medium">Shared Variable</span>
          <a
            href={href}
            className="inline-flex items-center gap-0.5 text-foreground hover:underline"
          >
            All usages <ArrowUpRight className="size-3" />
          </a>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <span className="font-mono text-sm font-semibold text-foreground">
            {v.id}
          </span>
          {v.tokenId ? (
            <a href={`#tokens/${encodeURIComponent(v.tokenId)}`}>
              <Badge tone="solid">token</Badge>
            </a>
          ) : null}
        </div>

        {otherAliases.length > 0 ? (
          <div className="flex flex-wrap items-center gap-1 text-[11px] text-muted-foreground">
            <span>Aliases:</span>
            {otherAliases.slice(0, 6).map((al) => (
              <code
                key={al}
                className="rounded bg-muted px-1 py-0.5 font-mono text-[10.5px] text-foreground"
              >
                {al}
              </code>
            ))}
            {otherAliases.length > 6 ? (
              <a
                href={href}
                className="font-mono text-muted-foreground hover:text-foreground hover:underline"
              >
                +{otherAliases.length - 6}
              </a>
            ) : null}
          </div>
        ) : null}

        {uniqueProds.length > 0 ? (
          <div className="space-y-1 border-t border-border pt-2">
            <div className="text-[11px] font-medium text-muted-foreground">
              Produced by ({uniqueProds.length})
            </div>
            <div className="space-y-1">
              {uniqueProds.slice(0, 4).map(({ endpoint, field }) => (
                <a
                  key={endpoint.id}
                  href={`#endpoint/${encodeURIComponent(endpoint.id)}`}
                  className="flex items-center justify-between gap-2 rounded px-1 py-0.5 hover:bg-accent"
                >
                  <span className="flex min-w-0 items-center gap-1.5">
                    <MethodBadge
                      method={endpoint.method}
                      className="text-[9.5px] py-0 shrink-0"
                    />
                    <span className="truncate font-mono text-[11px] text-foreground">
                      {endpoint.status === "typed"
                        ? endpoint.name
                        : endpoint.path}
                    </span>
                  </span>
                  <span className="shrink-0 font-mono text-[10.5px] text-emerald-600 dark:text-emerald-400">
                    $.{field}
                  </span>
                </a>
              ))}
              {uniqueProds.length > 4 ? (
                <a
                  href={href}
                  className="block px-1 text-[11px] text-muted-foreground hover:text-foreground"
                >
                  +{uniqueProds.length - 4} more producers →
                </a>
              ) : null}
            </div>
          </div>
        ) : null}

        {uniqueCons.length > 0 ? (
          <div className="space-y-1 border-t border-border pt-2">
            <div className="text-[11px] font-medium text-muted-foreground">
              Used by ({uniqueCons.length})
            </div>
            <div className="space-y-1">
              {uniqueCons.slice(0, 4).map(({ endpoint, param }) => (
                <a
                  key={endpoint.id}
                  href={`#endpoint/${encodeURIComponent(endpoint.id)}`}
                  className="flex items-center justify-between gap-2 rounded px-1 py-0.5 hover:bg-accent"
                >
                  <span className="flex min-w-0 items-center gap-1.5">
                    <MethodBadge
                      method={endpoint.method}
                      className="text-[9.5px] py-0 shrink-0"
                    />
                    <span className="truncate font-mono text-[11px] text-foreground">
                      {endpoint.status === "typed"
                        ? endpoint.name
                        : endpoint.path}
                    </span>
                  </span>
                  <span className="shrink-0 font-mono text-[10.5px] text-muted-foreground">
                    {param}
                  </span>
                </a>
              ))}
              {uniqueCons.length > 4 ? (
                <a
                  href={href}
                  className="block px-1 text-[11px] text-muted-foreground hover:text-foreground"
                >
                  +{uniqueCons.length - 4} more consumers →
                </a>
              ) : null}
            </div>
          </div>
        ) : null}
      </div>
    );
  }

  if (kind === "endpoint") {
    const ep = db.epById.get(key);
    if (!ep) return null;
    return (
      <div className="space-y-2 text-xs min-w-0">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            <MethodBadge method={ep.method} className="text-[10px]" />
            <span className="font-mono text-[11px] text-muted-foreground">
              {ep.profile}
            </span>
          </div>
          <a href={href} className="inline-flex items-center gap-0.5 text-[11px] text-foreground hover:underline">
            Open <ArrowUpRight className="size-3" />
          </a>
        </div>
        <div className="font-mono text-xs font-semibold break-all">
          {renderHighlightedUrl(ep.path, "adaptive")}
        </div>
        <p className="text-muted-foreground leading-relaxed break-words">
          {ep.name && ep.name !== ep.path ? (
            <strong className="text-foreground">{ep.name} - </strong>
          ) : null}
          <InlineMd
            db={db}
            text={cleanEndpointSummary(ep.summary, ep.path)}
            links={false}
          />
        </p>
      </div>
    );
  }

  return null;
}

export function RefHover({
  db,
  tip,
  children,
}: {
  db: IndexedSpec;
  tip: string | null;
  children: React.ReactNode;
}) {
  if (!tip) return <>{children}</>;
  return (
    <HoverCard openDelay={180} closeDelay={120}>
      <HoverCardTrigger asChild>{children}</HoverCardTrigger>
      <HoverCardContent>
        <HoverPreviewBody db={db} tip={tip} />
      </HoverCardContent>
    </HoverCard>
  );
}

export function RefBadge({
  db,
  tip,
  label,
  className,
}: {
  db: IndexedSpec;
  tip: string;
  label: string;
  className?: string;
}) {
  return (
    <RefHover db={db} tip={tip}>
      <a
        href={hrefForTip(db, tip)}
        className={cn("inline-flex no-underline", className)}
      >
        <Badge tone="interactive">{label}</Badge>
      </a>
    </RefHover>
  );
}

export function IdentChip({
  db,
  name,
}: {
  db: IndexedSpec;
  name: string;
}) {
  const key = name.trim();
  const shortLabel = key.split("::").pop() || key;
  const tip = resolveRefTip(db, key);
  if (tip) {
    return <RefBadge db={db} tip={tip} label={shortLabel} />;
  }
  return <Badge tone="neutral">{shortLabel}</Badge>;
}

/**
 * Clean React Markdown inline renderer (code spans, links, intra-doc `[`Type`]` links, bold, italic).
 */
export function InlineMd({
  db,
  text,
  links = true,
  tokens,
}: {
  db: IndexedSpec;
  text: string | null | undefined;
  links?: boolean;
  tokens?: string[];
}) {
  const raw = String(text ?? "");
  if (!raw) return null;

  const re =
    /``((?:[^`\n]|`(?!`))+)``|`([^`\n]+)`|\[([^\]]+)\]\((https?:\/\/[^)\s]+|#[^)\s]+)\)|\[`([^`\n]+)`\]|\*\*([^\s*](?:[^*]*[^\s*])?)\*\*|\*([^\s*](?:[^*\n]*[^\s*])?)\*/g;

  const nodes: React.ReactNode[] = [];
  let last = 0;
  let idx = 0;

  for (const m of raw.matchAll(re)) {
    const start = m.index ?? 0;
    if (start > last) {
      nodes.push(
        <React.Fragment key={`t-${idx++}`}>
          {highlightTokens(raw.slice(last, start), tokens, `h-${idx}`)}
        </React.Fragment>
      );
    }

    if (m[1] !== undefined || m[2] !== undefined) {
      const code = (m[1] ?? m[2]).trim();
      const codeEl = (
        <code className="rounded bg-muted px-1 py-0.5 font-mono text-[0.86em] text-foreground break-words">
          {tokens?.length
            ? highlightTokens(code, tokens, `hc-${idx}`)
            : renderHighlightedInlineCode(code, "adaptive")}
        </code>
      );
      const linkedVarId =
        links && code.length >= 4 && /^[a-zA-Z0-9_-]+$/.test(code)
          ? resolveVarId(db, code)
          : null;
      const linkedVar = linkedVarId ? db.varById.get(linkedVarId) : null;
      if (linkedVar && linkedVar.hasFlow) {
        nodes.push(
          <RefHover key={`cv-${idx++}`} db={db} tip={`var:${linkedVar.id}`}>
            <a
              href={`#variables/${encodeURIComponent(linkedVar.id)}`}
              className="underline decoration-dotted decoration-muted-foreground underline-offset-2 hover:decoration-solid"
            >
              {codeEl}
            </a>
          </RefHover>
        );
      } else {
        nodes.push(<React.Fragment key={`c-${idx++}`}>{codeEl}</React.Fragment>);
      }
    } else if (m[3] !== undefined && m[4] !== undefined) {
      const label = m[3];
      const url = m[4];
      const isExternal = /^https?:\/\//i.test(url);
      nodes.push(
        links ? (
          <a
            key={`a-${idx++}`}
            href={url}
            target={isExternal ? "_blank" : undefined}
            rel={isExternal ? "noopener noreferrer" : undefined}
            className="font-medium text-foreground underline decoration-muted-foreground/50 underline-offset-2 hover:decoration-foreground"
          >
            <InlineMd db={db} text={label} links={false} tokens={tokens} />
          </a>
        ) : (
          <InlineMd
            key={`a-${idx++}`}
            db={db}
            text={label}
            links={false}
            tokens={tokens}
          />
        )
      );
    } else if (m[5] !== undefined) {
      const refRaw = m[5];
      const shortName = refRaw.split("::").pop() || refRaw;
      const tip = links ? resolveRefTip(db, refRaw) : null;
      const codeEl = (
        <code className="rounded bg-muted px-1 py-0.5 font-mono text-[0.86em] text-foreground">
          {highlightTokens(shortName, tokens, `hr-${idx}`)}
        </code>
      );
      if (tip) {
        nodes.push(
          <RefHover key={`r-${idx++}`} db={db} tip={tip}>
            <a
              href={hrefForTip(db, tip)}
              className="underline decoration-dotted decoration-muted-foreground underline-offset-2 hover:decoration-solid"
            >
              {codeEl}
            </a>
          </RefHover>
        );
      } else {
        nodes.push(<React.Fragment key={`r-${idx++}`}>{codeEl}</React.Fragment>);
      }
    } else if (m[6] !== undefined) {
      nodes.push(
        <strong key={`b-${idx++}`} className="font-semibold text-foreground">
          {highlightTokens(m[6], tokens, `hb-${idx}`)}
        </strong>
      );
    } else if (m[7] !== undefined) {
      nodes.push(
        <em key={`e-${idx++}`}>
          {highlightTokens(m[7], tokens, `he-${idx}`)}
        </em>
      );
    }

    last = start + m[0].length;
  }

  if (last < raw.length) {
    nodes.push(
      <React.Fragment key={`t-${idx++}`}>
        {highlightTokens(raw.slice(last), tokens, `hend`)}
      </React.Fragment>
    );
  }

  return <>{nodes}</>;
}

export function BlockMd({
  db,
  text,
}: {
  db: IndexedSpec;
  text: string | null | undefined;
}) {
  const raw = String(text ?? "").trim();
  if (!raw) return null;

  const segments: ({ kind: "text"; content: string } | { kind: "code"; lang: string; content: string })[] = [];
  const fenceRe = /```([a-zA-Z0-9_-]*)\n([\s\S]*?)```/g;
  let last = 0;
  for (const m of raw.matchAll(fenceRe)) {
    const idx = m.index ?? 0;
    if (idx > last) {
      const textSeg = raw.slice(last, idx).trim();
      if (textSeg) segments.push({ kind: "text", content: textSeg });
    }
    segments.push({
      kind: "code",
      lang: m[1] || "text",
      content: m[2].replace(/\n$/, ""),
    });
    last = idx + m[0].length;
  }
  if (last < raw.length) {
    const tail = raw.slice(last).trim();
    if (tail) segments.push({ kind: "text", content: tail });
  }

  return (
    <div className="space-y-2">
      {segments.map((seg, sIdx) => {
        if (seg.kind === "code") {
          return (
            <div
              key={sIdx}
              className="overflow-hidden rounded-lg border border-code-border bg-code-bg"
            >
              <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3 py-1">
                <span className="font-mono text-[10.5px] uppercase tracking-wider text-zinc-400">
                  {seg.lang}
                </span>
                <CopyButton text={seg.content} label="Copy" variant="code" />
              </div>
              <pre className="overflow-auto p-3 font-mono text-xs leading-relaxed text-code-fg whitespace-pre-wrap break-words">
                {renderHighlightedCodeBlock(seg.content, seg.lang)}
              </pre>
            </div>
          );
        }
        const blocks = seg.content
          .split(/\n{2,}/)
          .map((b) => b.trim())
          .filter(Boolean);
        return (
          <React.Fragment key={sIdx}>
            {blocks.map((block, i) => {
              const lines = block
                .split("\n")
                .map((l) => l.trim())
                .filter(Boolean);
              if (lines.length > 0 && lines.every((l) => /^[-*]\s+/.test(l))) {
                return (
                  <ul key={i} className="list-disc space-y-1 pl-4">
                    {lines.map((line, j) => (
                      <li key={j}>
                        <InlineMd db={db} text={line.replace(/^[-*]\s+/, "")} />
                      </li>
                    ))}
                  </ul>
                );
              }
              return (
                <p key={i} className="leading-relaxed">
                  <InlineMd db={db} text={block.replace(/\n/g, " ")} />
                </p>
              );
            })}
          </React.Fragment>
        );
      })}
    </div>
  );
}

/**
 * Renders `<token_or_algo>` template variables in profile cookies/query params as interactive HoverCard links.
 */
export function TemplateVars({
  db,
  text,
  onDark = false,
  mode = "plain",
}: {
  db: IndexedSpec;
  text: string;
  onDark?: boolean;
  mode?: "plain" | "cookie" | "query" | "ua";
}) {
  const surface = onDark ? "dark" : "adaptive";
  const renderChunk = (chunk: string) => {
    if (mode === "cookie") return renderHighlightedCookie(chunk, surface);
    if (mode === "query") return renderHighlightedQuery(chunk, surface, "tvq");
    if (mode === "ua") return renderHighlightedUserAgent(chunk, surface);
    return chunk;
  };
  const parts = text.split(/(<[a-zA-Z0-9_]+>)/g);
  return (
    <>
      {parts.map((part, i) => {
        const m = /^<([a-zA-Z0-9_]+)>$/.exec(part);
        if (!m) return <React.Fragment key={i}>{renderChunk(part)}</React.Fragment>;
        const id = m[1];
        const tip = db.algoById.has(id)
          ? `algo:${id}`
          : db.tokById.has(id)
            ? `token:${id}`
            : null;
        if (!tip) return <React.Fragment key={i}>{part}</React.Fragment>;
        return (
          <RefHover key={i} db={db} tip={tip}>
            <a
              href={hrefForTip(db, tip)}
              className={cn(
                "font-semibold underline decoration-dotted underline-offset-2 hover:decoration-solid",
                onDark
                  ? "text-sky-300 hover:text-sky-200"
                  : "text-blue-600 dark:text-sky-400"
              )}
            >
              {part}
            </a>
          </RefHover>
        );
      })}
    </>
  );
}
