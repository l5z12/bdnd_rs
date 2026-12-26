import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowRight, ChevronRight, Search, X } from "lucide-react";
import {
  getDisplayPath,
  matchesAllTokens,
  normalizeSearchText,
  tokenizeQuery,
  type IndexedSpec,
} from "@/lib/spec";
import { cleanEnumDesc } from "@/lib/cleanText";
import {
  renderHighlightedFormula,
  renderHighlightedRustType,
  renderHighlightedSigning,
  renderHighlightedUrl,
  renderHighlightedValue,
} from "@/lib/highlight";
import type { TokenSpec } from "@/types/spec";
import {
  Badge,
  Button,
  CopyButton,
  Input,
  MethodBadge,
} from "@/components/ui/primitives";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@/components/ui/radix";
import {
  BlockMd,
  HighlightText,
  IdentChip,
  InlineMd,
  ProducerDisplay,
  RefBadge,
  RefHover,
  TemplateVars,
} from "@/components/RichText";
import { SchemaTree } from "@/components/SchemaTree";
import { cn } from "@/lib/utils";

function scrollToEl(id: string) {
  const target = document.getElementById(id);
  if (!target) return;
  target.scrollIntoView({ behavior: "smooth", block: "center" });
  target.classList.add("apidoc-flash");
  window.setTimeout(() => target.classList.remove("apidoc-flash"), 1600);
}

function PageHeader({
  crumb,
  title,
  lead,
}: {
  crumb: string;
  title: string;
  lead: React.ReactNode;
}) {
  return (
    <header className="space-y-1.5 border-b border-border pb-5">
      <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
        <a href="#overview" className="hover:text-foreground">
          Overview
        </a>
        <span>/</span>
        <span className="text-foreground">{crumb}</span>
      </div>
      <h1 className="text-2xl font-bold tracking-tight text-foreground">
        {title}
      </h1>
      <p className="max-w-3xl text-sm leading-relaxed text-muted-foreground">
        {lead}
      </p>
    </header>
  );
}

/* ============================================================
   Transport Profiles
   ============================================================ */
export function ProfilesPage({
  db,
  onBrowseProfile,
}: {
  db: IndexedSpec;
  onBrowseProfile: (profileId: string) => void;
}) {
  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-16">
      <PageHeader
        crumb="Transport Profiles"
        title="Transport Profiles"
        lead={
          <>
            Every endpoint binds to a transport profile declaring its base host,{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              User-Agent
            </code>
            , cookies, and automatic query signing suffix. Hover any{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              &lt;variable&gt;
            </code>{" "}
            for details.
          </>
        }
      />

      <div className="flex flex-wrap gap-1.5">
        {db.spec.profiles.map((p) => {
          const st = db.profStats.get(p.id) ?? { total: 0 };
          return (
            <button
              key={p.id}
              type="button"
              onClick={() => scrollToEl(`item-profiles-${p.id}`)}
              className="inline-flex items-center gap-1.5 rounded-full border border-border bg-card px-2.5 py-1 font-mono text-xs text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground cursor-pointer"
            >
              <span>{p.id}</span>
              <span className="text-[10.5px] opacity-70 tabular-nums">
                {st.total}
              </span>
            </button>
          );
        })}
      </div>

      <div className="space-y-4">
        {db.spec.profiles.map((p) => {
          const st = db.profStats.get(p.id) ?? { total: 0, typed: 0 };
          return (
            <section
              key={p.id}
              id={`item-profiles-${p.id}`}
              className="rounded-xl border border-border bg-card p-5 space-y-4"
            >
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="space-y-1 min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="text-base font-semibold tracking-tight">
                      {p.name}
                    </h2>
                    <Badge tone="neutral">{p.id}</Badge>
                  </div>
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    <InlineMd db={db} text={p.description} />
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-2 shrink-0">
                  <Badge tone="neutral">{p.host}</Badge>
                  <Button
                    variant="outline"
                    size="xs"
                    onClick={() => onBrowseProfile(p.id)}
                  >
                    <span>{st.total} endpoints</span>
                    <ArrowRight className="size-3" />
                  </Button>
                </div>
              </div>

              <div className="divide-y divide-border rounded-lg border border-border bg-muted/20 text-xs">
                <div className="grid grid-cols-1 gap-1 px-3.5 py-2.5 sm:grid-cols-[140px_minmax(0,1fr)] sm:items-start">
                  <div className="font-medium text-muted-foreground">
                    User-Agent
                  </div>
                  <div className="flex items-start justify-between gap-2 min-w-0">
                    <code className="font-mono text-foreground break-all">
                      <TemplateVars db={db} text={p.user_agent_example} mode="ua" />
                    </code>
                    <CopyButton text={p.user_agent_example} variant="ghost" />
                  </div>
                </div>
                <div className="grid grid-cols-1 gap-1 px-3.5 py-2.5 sm:grid-cols-[140px_minmax(0,1fr)]">
                  <div className="font-medium text-muted-foreground">
                    Cookies
                  </div>
                  <code className="font-mono text-foreground break-all">
                    <TemplateVars db={db} text={p.cookies} mode="cookie" />
                  </code>
                </div>
                <div className="grid grid-cols-1 gap-1 px-3.5 py-2.5 sm:grid-cols-[140px_minmax(0,1fr)]">
                  <div className="font-medium text-muted-foreground">
                    Signing
                  </div>
                  <code className="font-mono text-foreground break-words">
                    {renderHighlightedSigning(p.signing_scheme, "adaptive")}
                  </code>
                </div>
                <div className="grid grid-cols-1 gap-1 px-3.5 py-2.5 sm:grid-cols-[140px_minmax(0,1fr)]">
                  <div className="font-medium text-muted-foreground">
                    Auto Query
                  </div>
                  {p.auto_query_params.length ? (
                    <div className="flex flex-wrap gap-1.5 min-w-0">
                      {p.auto_query_params.map((q, i) => (
                        <code
                          key={i}
                          className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-foreground break-all"
                        >
                          <TemplateVars db={db} text={q} mode="query" />
                        </code>
                      ))}
                    </div>
                  ) : (
                    <span className="text-muted-foreground">None</span>
                  )}
                </div>
              </div>
            </section>
          );
        })}
      </div>
    </div>
  );
}

/* ============================================================
   Tokens & Auth DAG
   ============================================================ */
function TokenCard({
  db,
  token,
  hlTokens,
}: {
  db: IndexedSpec;
  token: TokenSpec;
  hlTokens: string[];
}) {
  const [consumersOpen, setConsumersOpen] = useState(false);
  const [showAllEps, setShowAllEps] = useState(false);

  const profs = (token.consumed_by || []).filter((id) => db.profById.has(id));
  const eps = (token.consumed_by || []).filter((id) => db.epById.has(id));
  const summaryParts = [
    profs.length ? `${profs.length} profile${profs.length > 1 ? "s" : ""}` : "",
    eps.length ? `${eps.length} endpoint${eps.length > 1 ? "s" : ""}` : "",
  ].filter(Boolean);

  return (
    <div
      id={`item-tokens-${token.id}`}
      className="flex min-w-0 flex-col gap-3 rounded-xl border border-border bg-card p-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="font-mono text-sm font-semibold text-foreground break-all">
          <HighlightText text={token.name} tokens={hlTokens} />
        </span>
        <div className="flex flex-wrap items-center gap-1.5">
          {db.enumByTy.has(token.ty) ? (
            <RefBadge
              db={db}
              tip={`enum:${token.ty}`}
              label={token.ty}
            />
          ) : (
            <span className="font-mono text-xs text-muted-foreground">
              {renderHighlightedRustType(token.ty, "adaptive")}
            </span>
          )}
          {token.encoding && token.encoding !== "plain" ? (
            <RefBadge
              db={db}
              tip={`encoding:${token.encoding}`}
              label={token.encoding}
            />
          ) : null}
        </div>
      </div>

      <p className="text-xs leading-relaxed text-muted-foreground break-words">
        <InlineMd db={db} text={token.description} tokens={hlTokens} />
      </p>

      <div className="space-y-2 border-t border-border pt-2.5 text-xs min-w-0">
        <div className="flex flex-col gap-1 min-w-0">
          <span className="text-[11px] font-medium text-muted-foreground">
            Produced by
          </span>
          <div className="min-w-0">
            <ProducerDisplay
              db={db}
              producedBy={token.produced_by}
              endpointId={token.produced_by_endpoint}
            />
          </div>
        </div>

        {token.example ? (
          <div className="flex items-start justify-between gap-2 rounded-md border border-border bg-muted/40 px-2.5 py-1.5 min-w-0">
            <code className="min-w-0 font-mono text-[11px] text-foreground break-all">
              {renderHighlightedValue(token.example, "adaptive")}
            </code>
            <CopyButton text={token.example} variant="ghost" />
          </div>
        ) : null}

        {summaryParts.length > 0 ? (
          <Collapsible open={consumersOpen} onOpenChange={setConsumersOpen}>
            <CollapsibleTrigger asChild>
              <button
                type="button"
                className="inline-flex items-center gap-1 text-[11.5px] font-medium text-muted-foreground hover:text-foreground cursor-pointer"
              >
                <ChevronRight
                  className={cn(
                    "size-3.5 transition-transform",
                    consumersOpen && "rotate-90"
                  )}
                />
                <span>Used by {summaryParts.join(" · ")}</span>
              </button>
            </CollapsibleTrigger>
            <CollapsibleContent className="mt-2 flex flex-wrap gap-1.5">
              {profs.map((id) => (
                <RefBadge key={`p:${id}`} db={db} tip={`profile:${id}`} label={id} />
              ))}
              {(showAllEps ? eps : eps.slice(0, 12)).map((id) => {
                const ep = db.epById.get(id);
                return (
                  <RefBadge
                    key={`e:${id}`}
                    db={db}
                    tip={`endpoint:${id}`}
                    label={ep?.name || id}
                  />
                );
              })}
              {eps.length > 12 ? (
                <button
                  type="button"
                  onClick={() => setShowAllEps((v) => !v)}
                  className="inline-flex items-center rounded-md border border-border bg-muted/60 px-2 py-0.5 font-mono text-[11px] text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground cursor-pointer"
                >
                  {showAllEps ? "Show less" : `+${eps.length - 12} more`}
                </button>
              ) : null}
            </CollapsibleContent>
          </Collapsible>
        ) : null}
      </div>
    </div>
  );
}

export function TokensPage({ db }: { db: IndexedSpec }) {
  const [query, setQuery] = useState("");
  const [stageTab, setStageTab] = useState<string>("all");

  const stages = useMemo(() => {
    const map = new Map<number, { label: string; count: number }>();
    for (const t of db.spec.tokens) {
      const cur = map.get(t.stage) ?? { label: t.stage_label, count: 0 };
      cur.count += 1;
      map.set(t.stage, cur);
    }
    return Array.from(map.entries()).sort((a, b) => a[0] - b[0]);
  }, [db.spec.tokens]);

  const hlTokens = useMemo(() => tokenizeQuery(query), [query]);

  const grouped = useMemo(() => {
    const filtered = db.spec.tokens.filter((t) => {
      if (stageTab !== "all" && String(t.stage) !== stageTab) return false;
      if (!hlTokens.length) return true;
      const hay = normalizeSearchText(
        `${t.id} ${t.name} ${t.ty} ${t.stage_label} ${t.produced_by} ${t.description} ${t.example}`
      );
      return matchesAllTokens(hay, hlTokens);
    });

    const map = new Map<number, { label: string; items: TokenSpec[] }>();
    for (const t of filtered) {
      const cur = map.get(t.stage) ?? { label: t.stage_label, items: [] };
      cur.items.push(t);
      map.set(t.stage, cur);
    }
    return {
      totalMatched: filtered.length,
      entries: Array.from(map.entries()).sort((a, b) => a[0] - b[0]),
    };
  }, [db.spec.tokens, stageTab, hlTokens]);

  return (
    <div className="mx-auto max-w-5xl space-y-6 pb-16">
      <PageHeader
        crumb="Tokens & Auth"
        title="Tokens & Session Bootstrap DAG"
        lead="Acquisition order, producer endpoints, and consumer graph for every device, session, and operation-scoped token."
      />

      {/* Stage filter tabs + search */}
      <div className="space-y-3">
        <div>
          <Tabs value={stageTab} onValueChange={setStageTab}>
            <TabsList className="h-auto flex-wrap gap-0.5 p-1">
              <TabsTrigger value="all">
                All ({db.spec.tokens.length})
              </TabsTrigger>
              {stages.map(([stage, info]) => (
                <TabsTrigger key={stage} value={String(stage)}>
                  S{stage}: {info.label} ({info.count})
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
        </div>

        <div className="flex items-center gap-3">
          <div className="relative flex-1 max-w-md">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filter tokens by name, type, stage, or producer..."
              className="pl-8 pr-7 text-xs"
            />
            {query ? (
              <button
                type="button"
                onClick={() => setQuery("")}
                aria-label="Clear filter"
                className="absolute right-1.5 top-1/2 inline-flex size-5 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-accent cursor-pointer"
              >
                <X className="size-3.5" />
              </button>
            ) : null}
          </div>
          <span className="font-mono text-xs text-muted-foreground tabular-nums">
            {grouped.totalMatched} of {db.spec.tokens.length}
          </span>
        </div>
      </div>

      {grouped.entries.length === 0 ? (
        <div className="rounded-lg border border-border py-12 text-center text-sm text-muted-foreground">
          No tokens match the current filter.
        </div>
      ) : (
        <div className="space-y-8">
          {grouped.entries.map(([stage, group]) => (
            <section key={stage} className="space-y-3">
              <div className="flex items-center justify-between border-b border-border pb-2">
                <div className="flex items-center gap-2.5">
                  <span className="inline-flex size-6 items-center justify-center rounded-md border border-border bg-muted font-mono text-[11px] font-semibold text-foreground">
                    S{stage}
                  </span>
                  <h2 className="text-sm font-semibold tracking-tight">
                    {group.label}
                  </h2>
                </div>
                <span className="font-mono text-xs text-muted-foreground tabular-nums">
                  {group.items.length} token{group.items.length > 1 ? "s" : ""}
                </span>
              </div>
              <div className="grid grid-cols-1 items-start gap-3 md:grid-cols-2">
                {group.items.map((t) => (
                  <TokenCard key={t.id} db={db} token={t} hlTokens={hlTokens} />
                ))}
              </div>
            </section>
          ))}
        </div>
      )}
    </div>
  );
}

/* ============================================================
   Constants & Enums
   ============================================================ */
export function ConstantsPage({ db }: { db: IndexedSpec }) {
  const [query, setQuery] = useState("");
  const [groupFilter, setGroupFilter] = useState("all");
  const all = db.spec.constants || [];

  const groups = useMemo(() => {
    const map = new Map<string, number>();
    for (const c of all) map.set(c.group, (map.get(c.group) || 0) + 1);
    return Array.from(map.entries());
  }, [all]);

  const hlTokens = useMemo(() => tokenizeQuery(query), [query]);

  const byGroup = useMemo(() => {
    const filtered = all.filter((c) => {
      if (groupFilter !== "all" && c.group !== groupFilter) return false;
      if (!hlTokens.length) return true;
      const hay = normalizeSearchText(
        `${c.id} ${c.name} ${c.rust_path} ${c.value} ${c.ty} ${c.group} ${c.ref_addr} ${c.description}`
      );
      return matchesAllTokens(hay, hlTokens);
    });
    const map = new Map<string, typeof all>();
    for (const c of filtered) {
      const list = map.get(c.group) ?? [];
      list.push(c);
      map.set(c.group, list);
    }
    return {
      count: filtered.length,
      entries: Array.from(map.entries()),
    };
  }, [all, groupFilter, hlTokens]);

  return (
    <div className="mx-auto max-w-5xl space-y-6 pb-16">
      <PageHeader
        crumb="Constants & Enums"
        title="Constants & Protocol Enums"
        lead={
          <>
            Canonical IDs, enum variants, version strings, and signing salts
            defined in{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              {db.crateLabel}
            </code>{" "}
            with binary provenance.
          </>
        }
      />

      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-[220px] flex-1 max-w-md">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by symbol, value (e.g. 250528), group, or DLL..."
            className="pl-8 pr-7 text-xs"
          />
          {query ? (
            <button
              type="button"
              onClick={() => setQuery("")}
              aria-label="Clear filter"
              className="absolute right-1.5 top-1/2 inline-flex size-5 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-accent cursor-pointer"
            >
              <X className="size-3.5" />
            </button>
          ) : null}
        </div>

        <Select value={groupFilter} onValueChange={setGroupFilter}>
          <SelectTrigger className="w-[220px]" aria-label="Filter by group">
            <SelectValue placeholder="All groups" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">All groups ({all.length})</SelectItem>
            {groups.map(([g, cnt]) => (
              <SelectItem key={g} value={g}>
                {g} ({cnt})
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        <span className="ml-auto font-mono text-xs text-muted-foreground tabular-nums">
          {byGroup.count} of {all.length}
        </span>
      </div>

      {byGroup.entries.length === 0 ? (
        <div className="rounded-lg border border-border py-12 text-center text-sm text-muted-foreground">
          No constants match "{query}".
        </div>
      ) : (
        <div className="space-y-8">
          {byGroup.entries.map(([grp, list]) => {
            const isEnum = list.every((c) => c.name.includes("::"));
            return (
              <section key={grp} className="space-y-2.5">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <h2 className="text-sm font-semibold tracking-tight">
                      {grp}
                    </h2>
                    <Badge tone={isEnum ? "solid" : "neutral"}>
                      {isEnum ? "enum" : "const"}
                    </Badge>
                  </div>
                  <span className="font-mono text-xs text-muted-foreground tabular-nums">
                    {list.length}
                  </span>
                </div>
                <div className="overflow-x-auto rounded-lg border border-border bg-card">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-border bg-muted/40 text-muted-foreground">
                      <tr>
                        <th className="w-[260px] px-3.5 py-2 font-medium">
                          Symbol
                        </th>
                        <th className="w-[200px] px-3.5 py-2 font-medium">
                          Value
                        </th>
                        <th className="px-3.5 py-2 font-medium">
                          Description &amp; Reference
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {list.map((c) => {
                        const sepIdx = c.name.lastIndexOf("::");
                        const prefix =
                          sepIdx >= 0 ? c.name.slice(0, sepIdx + 2) : "";
                        const shortSym =
                          sepIdx >= 0 ? c.name.slice(sepIdx + 2) : c.name;
                        return (
                          <tr key={c.id} id={`item-constants-${c.id}`}>
                            <td className="px-3.5 py-2.5 align-top">
                              <div className="font-mono font-semibold text-foreground break-words">
                                {prefix ? (
                                  <span className="font-normal syn-type">
                                    <HighlightText
                                      text={prefix}
                                      tokens={hlTokens}
                                    />
                                  </span>
                                ) : null}
                                <span className="syn-const">
                                  <HighlightText
                                    text={shortSym}
                                    tokens={hlTokens}
                                  />
                                </span>
                              </div>
                              <div className="mt-0.5 font-mono text-[11px] text-muted-foreground/80 break-words">
                                {c.rust_path}
                              </div>
                            </td>
                          <td className="px-3.5 py-2.5 align-top">
                            <div className="flex items-start justify-between gap-2">
                              <code className="rounded bg-muted px-1.5 py-0.5 font-mono font-semibold text-foreground break-all">
                                {hlTokens.length ? (
                                  <HighlightText
                                    text={c.value}
                                    tokens={hlTokens}
                                  />
                                ) : (
                                  renderHighlightedValue(c.value, "adaptive")
                                )}
                              </code>
                              <CopyButton text={c.value} variant="ghost" />
                            </div>
                            <div className="mt-1 font-mono text-[11px] text-muted-foreground">
                              {renderHighlightedRustType(c.ty, "adaptive")}
                            </div>
                          </td>
                            <td className="px-3.5 py-2.5 align-top text-muted-foreground">
                              <div className="leading-relaxed">
                                <InlineMd
                                  db={db}
                                  text={cleanEnumDesc(c.description, c.value)}
                                  tokens={hlTokens}
                                />
                              </div>
                              {c.ref_addr ? (
                                <div className="mt-1 font-mono text-[11px] text-muted-foreground/80">
                                  {c.ref_addr}
                                </div>
                              ) : null}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}

/* ============================================================
   Wire Encodings
   ============================================================ */
export function EncodingsPage({ db }: { db: IndexedSpec }) {
  return (
    <div className="mx-auto max-w-5xl space-y-6 pb-16">
      <PageHeader
        crumb="Wire Encodings"
        title="Types & Wire Encodings"
        lead="Explicit serialization rules eliminating ambiguous parameter placeholders."
      />
      <div className="overflow-x-auto rounded-lg border border-border bg-card">
        <table className="w-full text-left text-xs">
          <thead className="border-b border-border bg-muted/40 text-muted-foreground">
            <tr>
              <th className="w-[190px] px-4 py-2.5 font-medium">Encoding</th>
              <th className="w-[195px] px-4 py-2.5 font-medium">Rust Type</th>
              <th className="px-4 py-2.5 font-medium">Rule</th>
              <th className="w-[270px] px-4 py-2.5 font-medium">
                Input → Wire
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {db.spec.encodings.map((e) => (
              <tr key={e.id} id={`item-encodings-${e.id}`}>
                <td className="px-4 py-3 align-top">
                  <div className="font-mono font-semibold text-foreground">
                    {e.id}
                  </div>
                  <div className="mt-0.5 text-muted-foreground">{e.name}</div>
                </td>
                <td className="px-4 py-3 align-top font-mono text-foreground break-words">
                  {renderHighlightedRustType(e.rust_type, "adaptive")}
                </td>
                <td className="px-4 py-3 align-top leading-relaxed text-muted-foreground">
                  <InlineMd db={db} text={e.rule} />
                </td>
                <td className="px-4 py-3 align-top font-mono text-[11.5px] space-y-1">
                  <div className="rounded bg-muted/60 px-2 py-1 break-all">
                    {renderHighlightedValue(e.example_input, "adaptive")}
                  </div>
                  <div className="rounded bg-muted px-2 py-1 break-all">
                    <span className="syn-punct">→ </span>
                    {renderHighlightedValue(e.example_wire, "adaptive")}
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

/* ============================================================
   Request Schemas
   ============================================================ */
export function SchemasPage({ db }: { db: IndexedSpec }) {
  const list = db.spec.schemas || [];
  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-16">
      <PageHeader
        crumb="Request Schemas"
        title="Reusable Request & Payload Schemas"
        lead={
          <>
            JSON structure of nested item structs serialized inside{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              json_in_form
            </code>
            ,{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              json_in_query
            </code>
            , and{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              json_body
            </code>{" "}
            parameters.
          </>
        }
      />

      <div className="flex flex-wrap gap-1.5">
        {list.map((s) => (
          <button
            key={s.id}
            type="button"
            onClick={() => scrollToEl(`item-schemas-${s.id}`)}
            className="rounded-full border border-border bg-card px-2.5 py-1 font-mono text-xs text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground cursor-pointer"
          >
            {s.name}
          </button>
        ))}
      </div>

      <div className="space-y-4">
        {list.map((s) => {
          const usedBy = db.schemaUsage.get(s.id) || [];
          return (
            <section
              key={s.id}
              id={`item-schemas-${s.id}`}
              className="rounded-xl border border-border bg-card p-5 space-y-3"
            >
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <h2 className="font-mono text-base font-semibold text-foreground">
                  {s.name}
                </h2>
                <span className="font-mono text-[11.5px] text-muted-foreground break-all">
                  {s.rust_path}
                </span>
              </div>
              {s.description ? (
                <p className="text-xs leading-relaxed text-muted-foreground">
                  <InlineMd db={db} text={s.description} />
                </p>
              ) : null}
              <div className="rounded-lg border border-border bg-muted/20 px-3.5 py-1">
                <SchemaTree
                  db={db}
                  schema={s.schema}
                  defs={s.schema.definitions || {}}
                />
              </div>
              {usedBy.length > 0 ? (
                <div className="flex flex-wrap items-center gap-1.5 pt-1 text-xs text-muted-foreground">
                  <span>Used in:</span>
                  {usedBy.map((ep) => (
                    <RefBadge
                      key={ep.id}
                      db={db}
                      tip={`endpoint:${ep.id}`}
                      label={ep.name}
                    />
                  ))}
                </div>
              ) : null}
            </section>
          );
        })}
      </div>
    </div>
  );
}

/* ============================================================
   Workflows
   ============================================================ */
export function WorkflowsPage({ db }: { db: IndexedSpec }) {
  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-16">
      <PageHeader
        crumb="Workflows"
        title="Multi-Step Protocol Workflows"
        lead="End-to-end call sequences showing how tokens, checksums, and session state flow across endpoints."
      />

      <div className="flex flex-wrap gap-1.5">
        {db.spec.workflows.map((w) => (
          <button
            key={w.id}
            type="button"
            onClick={() => scrollToEl(`item-workflows-${w.id}`)}
            className="inline-flex items-center gap-1.5 rounded-full border border-border bg-card px-2.5 py-1 text-xs text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground cursor-pointer"
          >
            <span>{w.name}</span>
            <span className="font-mono text-[10.5px] opacity-70 tabular-nums">
              {w.steps.length}
            </span>
          </button>
        ))}
      </div>

      <div className="space-y-6">
        {db.spec.workflows.map((w) => (
          <section
            key={w.id}
            id={`item-workflows-${w.id}`}
            className="rounded-xl border border-border bg-card p-5 space-y-4"
          >
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <h2 className="text-base font-semibold tracking-tight">
                {w.name}
              </h2>
              <Badge tone="neutral">{w.steps.length} steps</Badge>
            </div>
            <p className="text-xs leading-relaxed text-muted-foreground">
              <InlineMd db={db} text={w.summary} />
            </p>

            <ol className="space-y-0">
              {w.steps.map((s, idx) => {
                const ep = s.endpoint_id ? db.epById.get(s.endpoint_id) : null;
                const isLast = idx === w.steps.length - 1;
                return (
                  <li key={s.order} className="relative flex gap-3.5 pb-4 last:pb-0">
                    <div className="flex flex-col items-center">
                      <span className="flex size-6 shrink-0 items-center justify-center rounded-full border border-border bg-muted font-mono text-[11px] font-semibold text-foreground tabular-nums">
                        {s.order}
                      </span>
                      {!isLast ? (
                        <span className="mt-1.5 w-px flex-1 bg-border" />
                      ) : null}
                    </div>
                    <div className="min-w-0 flex-1 rounded-lg border border-border bg-muted/20 p-3.5 space-y-2">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="text-sm font-medium text-foreground">
                          {s.title}
                        </span>
                        {s.endpoint_id ? (
                          <RefHover db={db} tip={`endpoint:${s.endpoint_id}`}>
                            <a
                              href={`#endpoint/${encodeURIComponent(s.endpoint_id)}`}
                              className="inline-flex max-w-full items-center gap-1.5 hover:underline"
                            >
                              {ep ? (
                                <MethodBadge
                                  method={ep.method}
                                  className="text-[10px]"
                                />
                              ) : null}
                              <code className="font-mono text-xs text-foreground break-all">
                                {renderHighlightedUrl(
                                  ep ? getDisplayPath(ep) : s.endpoint_id,
                                  "adaptive"
                                )}
                              </code>
                            </a>
                          </RefHover>
                        ) : (
                          <Badge tone="neutral">Local / CDN</Badge>
                        )}
                      </div>
                      <p className="text-xs leading-relaxed text-muted-foreground">
                        <InlineMd db={db} text={s.detail} />
                      </p>
                      {s.produces.length > 0 ? (
                        <div className="flex flex-wrap items-center gap-1.5 border-t border-border pt-2 text-[11px] text-muted-foreground">
                          <span>Produces</span>
                          {s.produces.map((p) => (
                            <IdentChip key={p} db={db} name={p} />
                          ))}
                        </div>
                      ) : null}
                    </div>
                  </li>
                );
              })}
            </ol>
          </section>
        ))}
      </div>
    </div>
  );
}

/* ============================================================
   Algorithms & Interactive Crypto Calculator
   ============================================================ */
export function AlgorithmsPage({ db }: { db: IndexedSpec }) {
  const calcMountRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const mount = calcMountRef.current;
    if (mount && window.APIDOC_CALCULATOR?.render) {
      window.APIDOC_CALCULATOR.render(mount, db.spec);
    }
  }, [db.spec]);

  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-16">
      <PageHeader
        crumb={window.APIDOC_CALCULATOR ? "Crypto & Calculator" : "Algorithms"}
        title="Crypto, Signing & Framing"
        lead={
          <>
            Test vectors extracted from verified{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              #[cfg(test)]
            </code>{" "}
            unit tests in{" "}
            <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
              {db.crateLabel}
            </code>
            .
          </>
        }
      />

      <div className="flex flex-wrap gap-1.5">
        {db.spec.algorithms.map((a) => (
          <button
            key={a.id}
            type="button"
            onClick={() => scrollToEl(`item-algorithms-${a.id}`)}
            className="rounded-full border border-border bg-card px-2.5 py-1 font-mono text-xs text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground cursor-pointer"
          >
            {a.id}
          </button>
        ))}
      </div>

      {/* Optional host-crate calculator plugin mount */}
      <div ref={calcMountRef} />

      <div className="space-y-4">
        {db.spec.algorithms.map((a) => {
          const sameSummary =
            a.summary.trim().replace(/\.$/, "") ===
            a.name.trim().replace(/\.$/, "");
          return (
          <section
            key={a.id}
            id={`item-algorithms-${a.id}`}
            className="rounded-xl border border-border bg-card p-5 space-y-4"
          >
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold tracking-tight">
                  <InlineMd db={db} text={a.name} />
                </h2>
                <Badge tone="neutral">{a.id}</Badge>
                {a.rust_name ? (
                  <Badge tone="solid">{a.rust_name}</Badge>
                ) : null}
              </div>
              {a.ref_addr ? (
                <span className="font-mono text-[11px] text-muted-foreground">
                  {a.ref_addr}
                </span>
              ) : null}
            </div>

            {!sameSummary && a.summary.trim() ? (
              <p className="text-xs leading-relaxed text-muted-foreground">
                <InlineMd db={db} text={a.summary} />
              </p>
            ) : null}
            {a.remarks ? (
              <div className="text-xs text-muted-foreground">
                <BlockMd db={db} text={a.remarks} />
              </div>
            ) : null}

            <div className="overflow-hidden rounded-lg border border-code-border bg-code-bg">
              <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3 py-1.5">
                <span className="font-mono text-[10.5px] uppercase tracking-wider text-zinc-400">
                  Formula
                </span>
                <CopyButton text={a.formula} label="Copy" variant="code" />
              </div>
              <pre className="p-3.5 font-mono text-xs leading-relaxed text-code-fg whitespace-pre-wrap break-all">
                {renderHighlightedFormula(a.formula, "dark")}
              </pre>
            </div>

            {Object.keys(a.constants).length > 0 ? (
              <div className="flex flex-wrap items-center gap-1.5 text-xs">
                <span className="font-medium text-muted-foreground">
                  Constants:
                </span>
                {Object.entries(a.constants).map(([k, v]) => (
                  <code
                    key={k}
                    className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-foreground break-all"
                  >
                    <span className="syn-const">{k}</span>{" "}
                    <span className="syn-punct">=</span>{" "}
                    {renderHighlightedValue(v, "adaptive")}
                  </code>
                ))}
              </div>
            ) : null}

            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              <div className="overflow-hidden rounded-lg border border-border bg-muted/20">
                <div className="border-b border-border bg-muted/40 px-3 py-1.5 text-[11px] font-medium text-muted-foreground">
                  Test Vector Inputs
                </div>
                <div className="divide-y divide-border">
                  {Object.entries(a.test_vector.inputs).map(([k, v]) => (
                    <div key={k} className="px-3 py-2 space-y-0.5">
                      <div className="font-mono text-[11px] text-muted-foreground">
                        {k}
                      </div>
                      <div className="font-mono text-xs text-foreground break-all">
                        {renderHighlightedValue(v, "adaptive")}
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="overflow-hidden rounded-lg border border-border bg-muted/20">
                <div className="flex items-center justify-between border-b border-border bg-muted/40 px-3 py-1.5 text-[11px] font-medium text-muted-foreground">
                  <span>Verified Outputs</span>
                  <code className="font-mono text-[10.5px] text-foreground">
                    {db.crateLabel}
                  </code>
                </div>
                <div className="divide-y divide-border">
                  {Object.entries(a.test_vector.outputs).map(([k, v]) => (
                    <div key={k} className="px-3 py-2 space-y-0.5">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-mono text-[11px] text-muted-foreground">
                          {k}
                        </span>
                        <CopyButton text={v} variant="ghost" />
                      </div>
                      <div className="font-mono text-xs font-semibold text-emerald-700 dark:text-emerald-400 break-all">
                        {v}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </section>
          );
        })}
      </div>
    </div>
  );
}
