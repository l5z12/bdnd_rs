import { useMemo, useState } from "react";
import { ArrowLeft, ArrowRight, KeyRound, Link2, Search, X } from "lucide-react";
import {
  matchesAllTokens,
  normalizeSearchText,
  tokenizeQuery,
  type IndexedSpec,
} from "@/lib/spec";
import { cleanEndpointSummary } from "@/lib/cleanText";
import type { SharedVar } from "@/types/spec";
import {
  Badge,
  Button,
  Input,
  MethodBadge,
} from "@/components/ui/primitives";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/radix";
import { HighlightText, InlineMd, RefBadge } from "@/components/RichText";

function VariableDetail({
  db,
  variable,
}: {
  db: IndexedSpec;
  variable: SharedVar;
}) {
  const [filter, setFilter] = useState("");
  const [tab, setTab] = useState<"all" | "producers" | "consumers" | "schemas">(
    "all"
  );
  const tokens = useMemo(() => tokenizeQuery(filter), [filter]);

  // Deduplicate by endpoint for cleaner reading while keeping all param/field names per endpoint
  const producers = useMemo(() => {
    const byEp = new Map<
      string,
      { endpoint: SharedVar["producers"][number]["endpoint"]; fields: string[] }
    >();
    for (const p of variable.producers) {
      const cur = byEp.get(p.endpoint.id) ?? {
        endpoint: p.endpoint,
        fields: [],
      };
      if (!cur.fields.includes(p.field)) cur.fields.push(p.field);
      byEp.set(p.endpoint.id, cur);
    }
    return Array.from(byEp.values()).filter(({ endpoint, fields }) => {
      if (!tokens.length) return true;
      const hay = normalizeSearchText(
        `${endpoint.method} ${endpoint.path} ${endpoint.name} ${endpoint.summary} ${fields.join(" ")}`
      );
      return matchesAllTokens(hay, tokens);
    });
  }, [variable.producers, tokens]);

  const consumers = useMemo(() => {
    const byEp = new Map<
      string,
      {
        endpoint: SharedVar["consumers"][number]["endpoint"];
        params: { name: string; location: string }[];
      }
    >();
    for (const c of variable.consumers) {
      const cur = byEp.get(c.endpoint.id) ?? {
        endpoint: c.endpoint,
        params: [],
      };
      if (
        !cur.params.some(
          (x) => x.name === c.param && x.location === c.location
        )
      ) {
        cur.params.push({ name: c.param, location: c.location });
      }
      byEp.set(c.endpoint.id, cur);
    }
    return Array.from(byEp.values()).filter(({ endpoint, params }) => {
      if (!tokens.length) return true;
      const hay = normalizeSearchText(
        `${endpoint.method} ${endpoint.path} ${endpoint.name} ${endpoint.summary} ${params.map((p) => `${p.name} ${p.location}`).join(" ")}`
      );
      return matchesAllTokens(hay, tokens);
    });
  }, [variable.consumers, tokens]);

  const schemas = useMemo(() => {
    return variable.schemas.filter(({ schema, field }) => {
      if (!tokens.length) return true;
      const hay = normalizeSearchText(
        `${schema.name} ${schema.rust_path} ${schema.description} ${field}`
      );
      return matchesAllTokens(hay, tokens);
    });
  }, [variable.schemas, tokens]);

  const showProducers =
    (tab === "all" || tab === "producers") && variable.producers.length > 0;
  const showConsumers = tab === "all" || tab === "consumers";
  const showSchemas =
    (tab === "all" || tab === "schemas") && variable.schemas.length > 0;

  return (
    <div className="mx-auto max-w-5xl space-y-6 pb-16">
      {/* Breadcrumb + Header */}
      <header className="space-y-4 border-b border-border pb-6">
        <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <a href="#overview" className="hover:text-foreground">
            Overview
          </a>
          <span>/</span>
          <a href="#variables" className="hover:text-foreground">
            Shared Variables
          </a>
          <span>/</span>
          <span className="font-mono text-foreground">{variable.id}</span>
        </div>

        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2.5">
              <h1 className="font-mono text-2xl font-bold tracking-tight text-foreground">
                {variable.id}
              </h1>
              {variable.hasFlow ? (
                <Badge tone="get">Data Flow</Badge>
              ) : (
                <Badge tone="neutral">Shared Input</Badge>
              )}
              {variable.tokenId ? (
                <RefBadge
                  db={db}
                  tip={`token:${variable.tokenId}`}
                  label={`token: ${variable.tokenId}`}
                />
              ) : null}
            </div>
            <p className="text-xs text-muted-foreground">
              {variable.producers.length > 0 ? (
                <>
                  Returned by{" "}
                  <strong className="text-foreground">
                    {producers.length}
                  </strong>{" "}
                  endpoint{producers.length === 1 ? "" : "s"} ·{" "}
                </>
              ) : null}
              Accepted by{" "}
              <strong className="text-foreground">{consumers.length}</strong>{" "}
              endpoint{consumers.length === 1 ? "" : "s"}
              {variable.schemas.length > 0 ? (
                <>
                  {" "}
                  · Referenced in{" "}
                  <strong className="text-foreground">
                    {variable.schemas.length}
                  </strong>{" "}
                  schema{variable.schemas.length === 1 ? "" : "s"}
                </>
              ) : null}
            </p>
          </div>

          <div className="flex items-center gap-2">
            {variable.tokenId ? (
              <Button asChild variant="outline" size="sm">
                <a href={`#tokens/${encodeURIComponent(variable.tokenId)}`}>
                  <KeyRound className="size-3.5" />
                  <span>Token DAG</span>
                </a>
              </Button>
            ) : null}
            <Button asChild variant="ghost" size="sm">
              <a href="#variables">
                <ArrowLeft className="size-3.5" />
                <span>All variables</span>
              </a>
            </Button>
          </div>
        </div>

        {variable.aliases.length > 1 ? (
          <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
            <span className="font-medium text-foreground">Wire aliases:</span>
            {variable.aliases.map((al) => (
              <code
                key={al}
                className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11.5px] text-foreground"
              >
                {al}
              </code>
            ))}
          </div>
        ) : null}
      </header>

      {/* Filter + View Tabs */}
      <div className="flex flex-wrap items-center gap-2.5">
        <div className="relative min-w-[200px] flex-1 max-w-md">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter endpoints or field aliases..."
            className="pl-8 pr-7 text-xs"
          />
          {filter ? (
            <button
              type="button"
              onClick={() => setFilter("")}
              aria-label="Clear filter"
              className="absolute right-1.5 top-1/2 inline-flex size-5 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-accent cursor-pointer"
            >
              <X className="size-3.5" />
            </button>
          ) : null}
        </div>

        <Tabs
          value={tab}
          onValueChange={(v) =>
            setTab(v as "all" | "producers" | "consumers" | "schemas")
          }
        >
          <TabsList>
            <TabsTrigger value="all">All</TabsTrigger>
            {variable.producers.length > 0 ? (
              <TabsTrigger value="producers">
                Produced by ({producers.length})
              </TabsTrigger>
            ) : null}
            <TabsTrigger value="consumers">
              Used by ({consumers.length})
            </TabsTrigger>
            {variable.schemas.length > 0 ? (
              <TabsTrigger value="schemas">
                Schemas ({schemas.length})
              </TabsTrigger>
            ) : null}
          </TabsList>
        </Tabs>
      </div>

      {/* Produced By */}
      {showProducers ? (
        <section className="space-y-3">
          <div className="flex items-baseline justify-between border-b border-border pb-2">
            <h2 className="text-sm font-semibold tracking-tight">
              Produced By
            </h2>
            <span className="font-mono text-xs text-muted-foreground tabular-nums">
              {producers.length} endpoint{producers.length === 1 ? "" : "s"}
            </span>
          </div>

          {producers.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No matching producer endpoints documented.
            </p>
          ) : (
            <div className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-card">
              {producers.map(({ endpoint, fields }) => (
                <a
                  key={endpoint.id}
                  href={`#endpoint/${encodeURIComponent(endpoint.id)}`}
                  className="group flex flex-col gap-2 px-4 py-3 transition-colors hover:bg-accent/50 sm:flex-row sm:items-center sm:justify-between sm:gap-4"
                >
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    <div className="w-[74px] shrink-0 pt-0.5">
                      <MethodBadge method={endpoint.method} />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-baseline gap-2">
                        <span className="font-mono text-[13px] font-medium text-foreground break-all group-hover:underline underline-offset-2">
                          <HighlightText text={endpoint.path} tokens={tokens} />
                        </span>
                        {endpoint.status === "typed" &&
                        endpoint.name !== endpoint.path ? (
                          <span className="text-xs font-medium text-muted-foreground">
                            <HighlightText
                              text={endpoint.name}
                              tokens={tokens}
                            />
                          </span>
                        ) : null}
                      </div>
                      {endpoint.status === "typed" && endpoint.summary ? (
                        <p className="mt-0.5 line-clamp-1 text-xs text-muted-foreground">
                          <InlineMd
                            db={db}
                            text={cleanEndpointSummary(
                              endpoint.summary,
                              endpoint.path
                            )}
                            links={false}
                            tokens={tokens}
                          />
                        </p>
                      ) : null}
                    </div>
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-1.5 pl-[86px] sm:pl-0">
                    {fields.map((f) => (
                      <Badge key={f} tone="get">
                        → $.{f}
                      </Badge>
                    ))}
                  </div>
                </a>
              ))}
            </div>
          )}
        </section>
      ) : null}

      {/* Consumed By */}
      {showConsumers ? (
        <section className="space-y-3">
          <div className="flex items-baseline justify-between border-b border-border pb-2">
            <h2 className="text-sm font-semibold tracking-tight">
              Consumed By
            </h2>
            <span className="font-mono text-xs text-muted-foreground tabular-nums">
              {consumers.length} endpoint{consumers.length === 1 ? "" : "s"}
            </span>
          </div>

          {consumers.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No matching consumer endpoints documented.
            </p>
          ) : (
            <div className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-card">
              {consumers.map(({ endpoint, params }) => (
                <a
                  key={endpoint.id}
                  href={`#endpoint/${encodeURIComponent(endpoint.id)}`}
                  className="group flex flex-col gap-2 px-4 py-3 transition-colors hover:bg-accent/50 sm:flex-row sm:items-center sm:justify-between sm:gap-4"
                >
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    <div className="w-[74px] shrink-0 pt-0.5">
                      <MethodBadge method={endpoint.method} />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-baseline gap-2">
                        <span className="font-mono text-[13px] font-medium text-foreground break-all group-hover:underline underline-offset-2">
                          <HighlightText text={endpoint.path} tokens={tokens} />
                        </span>
                        {endpoint.status === "typed" &&
                        endpoint.name !== endpoint.path ? (
                          <span className="text-xs font-medium text-muted-foreground">
                            <HighlightText
                              text={endpoint.name}
                              tokens={tokens}
                            />
                          </span>
                        ) : null}
                      </div>
                      {endpoint.status === "typed" && endpoint.summary ? (
                        <p className="mt-0.5 line-clamp-1 text-xs text-muted-foreground">
                          <InlineMd
                            db={db}
                            text={cleanEndpointSummary(
                              endpoint.summary,
                              endpoint.path
                            )}
                            links={false}
                            tokens={tokens}
                          />
                        </p>
                      ) : null}
                    </div>
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-1.5 pl-[86px] sm:pl-0">
                    {params.map((pm) => (
                      <Badge key={`${pm.location}:${pm.name}`} tone="neutral">
                        {pm.name} · {pm.location}
                      </Badge>
                    ))}
                  </div>
                </a>
              ))}
            </div>
          )}
        </section>
      ) : null}

      {/* Request Schemas */}
      {showSchemas ? (
        <section className="space-y-3">
          <div className="flex items-baseline justify-between border-b border-border pb-2">
            <h2 className="text-sm font-semibold tracking-tight">
              Used in Request Schemas
            </h2>
            <span className="font-mono text-xs text-muted-foreground tabular-nums">
              {schemas.length}
            </span>
          </div>

          <div className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-card">
            {schemas.map(({ schema, field }) => (
              <a
                key={`${schema.id}:${field}`}
                href={`#schemas/${encodeURIComponent(schema.id)}`}
                className="flex items-center justify-between gap-4 px-4 py-3 transition-colors hover:bg-accent/50"
              >
                <div className="min-w-0">
                  <div className="font-mono text-xs font-semibold text-foreground">
                    {schema.name}.{field}
                  </div>
                  {schema.description ? (
                    <p className="mt-0.5 truncate text-xs text-muted-foreground">
                      <InlineMd
                        db={db}
                        text={schema.description}
                        links={false}
                      />
                    </p>
                  ) : null}
                </div>
                <ArrowRight className="size-3.5 shrink-0 text-muted-foreground" />
              </a>
            ))}
          </div>
        </section>
      ) : null}
    </div>
  );
}

export function VariablesPage({
  db,
  selectedVarId,
}: {
  db: IndexedSpec;
  selectedVarId: string;
}) {
  const [query, setQuery] = useState("");
  const [mode, setMode] = useState<"flow" | "all" | "inputs">("flow");

  const resolvedSelected = selectedVarId
    ? db.varById.get(selectedVarId) ??
      db.varById.get(db.varByAlias.get(selectedVarId.toLowerCase()) || "")
    : undefined;

  const tokens = useMemo(() => tokenizeQuery(query), [query]);

  const flowCount = useMemo(
    () => db.sharedVars.filter((v) => v.hasFlow).length,
    [db.sharedVars]
  );

  const filtered = useMemo(() => {
    return db.sharedVars.filter((v) => {
      if (mode === "flow" && !v.hasFlow) return false;
      if (mode === "inputs" && v.hasFlow) return false;
      if (!tokens.length) return true;
      const hay = normalizeSearchText(
        `${v.id} ${v.aliases.join(" ")} ${v.producers.slice(0, 8).map((p) => `${p.endpoint.name} ${p.endpoint.path}`).join(" ")} ${v.consumers.slice(0, 8).map((c) => `${c.endpoint.name} ${c.endpoint.path}`).join(" ")}`
      );
      return matchesAllTokens(hay, tokens);
    });
  }, [db.sharedVars, mode, tokens]);

  if (resolvedSelected) {
    return <VariableDetail db={db} variable={resolvedSelected} />;
  }

  return (
    <div className="mx-auto max-w-5xl space-y-6 pb-16">
      <header className="space-y-1.5 border-b border-border pb-5">
        <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <a href="#overview" className="hover:text-foreground">
            Overview
          </a>
          <span>/</span>
          <span className="text-foreground">Shared Variables</span>
        </div>
        <h1 className="text-2xl font-bold tracking-tight text-foreground">
          Shared Protocol Variables
        </h1>
        <p className="max-w-3xl text-sm leading-relaxed text-muted-foreground">
          Cross-endpoint variable graph linking response fields (such as{" "}
          <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
            fs_id
          </code>
          ,{" "}
          <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
            path
          </code>
          ,{" "}
          <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
            taskid
          </code>
          ,{" "}
          <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
            cursor
          </code>
          ) to every endpoint and request schema that accepts them.
        </p>
      </header>

      <div className="flex flex-wrap items-center gap-2.5">
        <div className="relative min-w-[200px] flex-1 max-w-md">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search variables or aliases (e.g. fsid, fid_list, taskid)..."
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

        <Tabs
          value={mode}
          onValueChange={(v) => setMode(v as "flow" | "all" | "inputs")}
        >
          <TabsList>
            <TabsTrigger value="flow">Data Flow ({flowCount})</TabsTrigger>
            <TabsTrigger value="all">
              All ({db.sharedVars.length})
            </TabsTrigger>
            <TabsTrigger value="inputs">
              Shared Inputs ({db.sharedVars.length - flowCount})
            </TabsTrigger>
          </TabsList>
        </Tabs>

        <span className="ml-auto font-mono text-xs text-muted-foreground tabular-nums">
          {filtered.length} variable{filtered.length === 1 ? "" : "s"}
        </span>
      </div>

      {filtered.length === 0 ? (
        <div className="rounded-lg border border-border py-12 text-center text-sm text-muted-foreground">
          No variables match "{query}".
        </div>
      ) : (
        <div className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-card">
          {filtered.map((v) => {
            const uniqueProd = new Set(v.producers.map((p) => p.endpoint.id))
              .size;
            const uniqueCons = new Set(v.consumers.map((c) => c.endpoint.id))
              .size;
            const otherAliases = v.aliases.filter(
              (a) => a.toLowerCase() !== v.id
            );
            return (
              <a
                key={v.id}
                href={`#variables/${encodeURIComponent(v.id)}`}
                className="group flex flex-col gap-2 px-4 py-3 transition-colors hover:bg-accent/50 sm:flex-row sm:items-center sm:justify-between sm:gap-4"
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <Link2 className="size-3.5 shrink-0 text-muted-foreground" />
                    <span className="font-mono text-sm font-semibold text-foreground group-hover:underline underline-offset-2">
                      <HighlightText text={v.id} tokens={tokens} />
                    </span>
                    {v.tokenId ? (
                      <Badge tone="solid">token</Badge>
                    ) : null}
                  </div>
                  {otherAliases.length > 0 ? (
                    <div className="flex flex-wrap items-center gap-1 pl-5.5 text-[11px] text-muted-foreground">
                      <span>Aliases:</span>
                      {otherAliases.slice(0, 7).map((al) => (
                        <code
                          key={al}
                          className="rounded bg-muted px-1 py-0.25 font-mono text-foreground/85"
                        >
                          <HighlightText text={al} tokens={tokens} />
                        </code>
                      ))}
                      {otherAliases.length > 7 ? (
                        <span className="font-mono">
                          +{otherAliases.length - 7}
                        </span>
                      ) : null}
                    </div>
                  ) : null}
                </div>

                <div className="flex shrink-0 flex-wrap items-center gap-1.5 pl-5.5 sm:pl-0">
                  {uniqueProd > 0 ? (
                    <Badge tone="get">
                      {uniqueProd} producer{uniqueProd === 1 ? "" : "s"}
                    </Badge>
                  ) : null}
                  {uniqueCons > 0 ? (
                    <Badge tone="post">
                      {uniqueCons} consumer{uniqueCons === 1 ? "" : "s"}
                    </Badge>
                  ) : null}
                  {v.schemas.length > 0 ? (
                    <Badge tone="neutral">
                      {v.schemas.length} schema
                      {v.schemas.length === 1 ? "" : "s"}
                    </Badge>
                  ) : null}
                </div>
              </a>
            );
          })}
        </div>
      )}
    </div>
  );
}
