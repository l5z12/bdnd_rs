import { useState } from "react";
import { ArrowRight, ChevronRight, GitBranch, KeyRound, Rocket, Terminal } from "lucide-react";
import { getDisplayPath, type IndexedSpec } from "@/lib/spec";
import {
  buildCurlCommand,
  buildRawHttp,
  renderHighlightedCurl,
  renderHighlightedHttp,
  renderHighlightedJson,
  renderHighlightedRust,
  renderHighlightedSigning,
  renderHighlightedUrl,
} from "@/lib/highlight";
import { Badge, Button, CopyButton, MethodBadge } from "@/components/ui/primitives";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/radix";
import {
  IdentChip,
  InlineMd,
  ProducerDisplay,
  RefBadge,
  TemplateVars,
} from "@/components/RichText";

import { cn } from "@/lib/utils";

function TokenStageRow({
  db,
  stage,
  label,
  items,
}: {
  db: IndexedSpec;
  stage: number;
  label: string;
  items: IndexedSpec["spec"]["tokens"];
}) {
  const [expanded, setExpanded] = useState(false);

  const uniqueEpProducers = Array.from(
    new Map(
      items
        .filter((t) => Boolean(t.produced_by_endpoint))
        .map((t) => [t.produced_by_endpoint!, t])
    ).values()
  );

  return (
    <div className="px-4 py-3 space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <KeyRound className="size-3.5 shrink-0 text-muted-foreground" />
          <span className="text-xs font-semibold text-foreground">
            Stage {stage}: {label}
          </span>
        </div>
        <div className="flex flex-wrap justify-end gap-1">
          {items.map((t) => (
            <RefBadge key={t.id} db={db} tip={`token:${t.id}`} label={t.name} />
          ))}
        </div>
      </div>

      {uniqueEpProducers.length > 0 && !expanded ? (
        <div className="space-y-1 pl-5 text-[11.5px] text-muted-foreground">
          {uniqueEpProducers.map((t) => (
            <div key={t.produced_by_endpoint}>
              <ProducerDisplay
                db={db}
                producedBy={t.produced_by}
                endpointId={t.produced_by_endpoint}
              />
            </div>
          ))}
        </div>
      ) : null}

      <div className="pl-5">
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          aria-expanded={expanded}
          className="inline-flex items-center gap-1 text-[11.5px] font-medium text-muted-foreground hover:text-foreground cursor-pointer"
        >
          <ChevronRight
            className={cn(
              "size-3.5 transition-transform",
              expanded && "rotate-90"
            )}
          />
          <span>
            {expanded
              ? "Hide sources"
              : `Show all ${items.length} source${items.length === 1 ? "" : "s"}`}
          </span>
        </button>

        {expanded ? (
          <div className="mt-2 space-y-1.5 rounded-md border border-border bg-muted/20 p-2.5 text-[11.5px]">
            {items.map((t) => (
              <div
                key={t.id}
                className="flex flex-col gap-1 sm:flex-row sm:items-baseline sm:gap-2"
              >
                <div className="shrink-0">
                  <RefBadge db={db} tip={`token:${t.id}`} label={t.name} />
                </div>
                <div className="min-w-0 text-muted-foreground">
                  <ProducerDisplay
                    db={db}
                    producedBy={t.produced_by}
                    endpointId={t.produced_by_endpoint}
                  />
                </div>
              </div>
            ))}
          </div>
        ) : null}
      </div>
    </div>
  );
}

export function QuickstartPage({ db }: { db: IndexedSpec }) {
  const [reqTab, setReqTab] = useState<"http" | "curl" | "rust">("http");

  // Group session/auth tokens by stage (first 3 stages are usually bootstrap)
  const stageMap = new Map<number, { label: string; ids: string[]; items: typeof db.spec.tokens }>();
  for (const tok of db.spec.tokens) {
    const cur = stageMap.get(tok.stage) ?? { label: tok.stage_label, ids: [], items: [] };
    cur.ids.push(tok.id);
    cur.items.push(tok);
    stageMap.set(tok.stage, cur);
  }
  const stages = Array.from(stageMap.entries()).sort((a, b) => a[0] - b[0]);

  // Pick a clean, read-only sample endpoint with a wire example & response example
  const sampleEp =
    db.spec.endpoints.find(
      (e) =>
        e.method.toUpperCase() === "GET" &&
        e.wire_example &&
        e.response_example &&
        (e.id.includes("uinfo") || e.id.includes("quota") || e.path.includes("uinfo") || e.path.includes("quota"))
    ) ||
    db.spec.endpoints.find((e) => e.wire_example && e.response_example) ||
    db.spec.endpoints[0];

  const primaryProfiles = db.spec.profiles.slice(0, 4);
  const bootstrapWorkflow =
    db.spec.workflows.find((w) => /login|bootstrap|auth/i.test(`${w.id} ${w.name}`)) ||
    db.spec.workflows[0] ||
    null;

  const respExampleJson = sampleEp?.response_example
    ? JSON.stringify(sampleEp.response_example, null, 2)
    : "";

  let sampleRaw = "";
  let sampleCode: React.ReactNode = null;
  if (sampleEp) {
    if (reqTab === "rust" && sampleEp.rust_snippet) {
      sampleRaw = sampleEp.rust_snippet;
      sampleCode = renderHighlightedRust(sampleEp.rust_snippet);
    } else if (reqTab === "curl" && sampleEp.wire_example) {
      sampleRaw = buildCurlCommand(sampleEp.wire_example);
      sampleCode = renderHighlightedCurl(sampleRaw);
    } else if (sampleEp.wire_example) {
      sampleRaw = buildRawHttp(sampleEp.wire_example, sampleEp.wire_example.logical_url);
      sampleCode = renderHighlightedHttp(
        sampleEp.wire_example.method,
        sampleEp.wire_example.logical_url,
        sampleEp.wire_example.headers,
        sampleEp.wire_example.body_preview,
        sampleEp.wire_example.body_content_type
      );
    }
  }

  return (
    <div className="mx-auto max-w-4xl space-y-10 pb-16">
      <header className="space-y-2 border-b border-border pb-6">
        <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <a href="#overview" className="hover:text-foreground">
            Overview
          </a>
          <span>/</span>
          <span className="text-foreground">Quickstart</span>
        </div>
        <div className="flex items-center gap-2.5">
          <Rocket className="size-5 text-foreground" />
          <h1 className="text-2xl font-bold tracking-tight text-foreground">
            Quickstart Guide
          </h1>
        </div>
        <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground">
          Follow these steps to authenticate, sign requests, bootstrap session state, and make your
          first API call using{" "}
          <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
            {db.crateLabel}
          </code>{" "}
          or raw HTTP.
        </p>
      </header>

      {/* Step 1: Auth & Signing */}
      <section className="space-y-3.5">
        <div className="flex items-center gap-2.5">
          <span className="inline-flex size-6 items-center justify-center rounded-full border border-border bg-muted font-mono text-xs font-semibold">
            1
          </span>
          <h2 className="text-base font-semibold tracking-tight">
            Auth &amp; Signing Profiles
          </h2>
        </div>
        <p className="text-sm text-muted-foreground">
          Requests are routed through a transport profile that attaches the target host,{" "}
          <code className="rounded bg-muted px-1 py-0.5 font-mono text-xs text-foreground">
            User-Agent
          </code>
          , session cookies, and signing query suffix.
        </p>
        <div className="grid gap-3 sm:grid-cols-2">
          {primaryProfiles.map((p) => (
            <a
              key={p.id}
              href={`#profiles/${encodeURIComponent(p.id)}`}
              className="rounded-lg border border-border bg-card p-3.5 transition-colors hover:border-foreground/25 space-y-1.5"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono text-xs font-semibold text-foreground">
                  {p.id}
                </span>
                <Badge tone="neutral">{p.host.replace(/^https?:\/\//, "")}</Badge>
              </div>
              <div className="font-mono text-[11px] text-muted-foreground break-words">
                {renderHighlightedSigning(p.signing_scheme, "adaptive")}
              </div>
              <div className="font-mono text-[11px] text-muted-foreground/80 truncate">
                <TemplateVars db={db} text={p.cookies} mode="cookie" />
              </div>
            </a>
          ))}
        </div>
        <div className="flex flex-wrap gap-2 text-xs">
          <Button variant="outline" size="sm" asChild>
            <a href="#profiles">All {db.spec.profiles.length} Profiles →</a>
          </Button>
          <Button variant="outline" size="sm" asChild>
            <a href="#algorithms">
              Crypto &amp; {db.spec.algorithms.length} Algorithms →
            </a>
          </Button>
        </div>
      </section>

      {/* Step 2: Session Bootstrap Order */}
      <section className="space-y-3.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2.5">
            <span className="inline-flex size-6 items-center justify-center rounded-full border border-border bg-muted font-mono text-xs font-semibold">
              2
            </span>
            <h2 className="text-base font-semibold tracking-tight">
              Session Bootstrap Order
            </h2>
          </div>
          <a
            href="#tokens"
            className="text-xs text-muted-foreground hover:text-foreground"
          >
            View full Token DAG →
          </a>
        </div>

        <div className="overflow-hidden rounded-lg border border-border bg-card divide-y divide-border">
          {stages.map(([stage, info]) => (
            <TokenStageRow
              key={stage}
              db={db}
              stage={stage}
              label={info.label}
              items={info.items}
            />
          ))}
        </div>

        {bootstrapWorkflow ? (
          <div className="rounded-lg border border-border bg-card p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <GitBranch className="size-3.5 text-muted-foreground" />
                <span className="text-sm font-semibold text-foreground">
                  {bootstrapWorkflow.name}
                </span>
              </div>
              <a
                href={`#workflows/${encodeURIComponent(bootstrapWorkflow.id)}`}
                className="text-xs text-muted-foreground hover:text-foreground"
              >
                Open workflow →
              </a>
            </div>
            <p className="text-xs leading-relaxed text-muted-foreground">
              <InlineMd db={db} text={bootstrapWorkflow.summary} />
            </p>
            <ol className="space-y-2">
              {bootstrapWorkflow.steps.map((s) => {
                const ep = s.endpoint_id ? db.epById.get(s.endpoint_id) : null;
                return (
                  <li
                    key={s.order}
                    className="flex flex-col gap-1.5 rounded-md border border-border bg-muted/20 px-3 py-2.5 text-xs sm:flex-row sm:items-start sm:justify-between"
                  >
                    <div className="min-w-0 space-y-1">
                      <div className="flex items-center gap-2">
                        <span className="inline-flex size-5 shrink-0 items-center justify-center rounded-full border border-border bg-background font-mono text-[10.5px] font-semibold">
                          {s.order}
                        </span>
                        <span className="font-medium text-foreground">
                          {s.title}
                        </span>
                      </div>
                      {s.produces.length > 0 ? (
                        <div className="flex flex-wrap items-center gap-1 pl-7">
                          <span className="text-[10.5px] text-muted-foreground">
                            Produces:
                          </span>
                          {s.produces.map((p) => (
                            <IdentChip key={p} db={db} name={p} />
                          ))}
                        </div>
                      ) : null}
                    </div>
                    {s.endpoint_id ? (
                      <a
                        href={`#endpoint/${encodeURIComponent(s.endpoint_id)}`}
                        className="inline-flex shrink-0 items-center gap-1.5 pl-7 hover:underline sm:pl-0"
                      >
                        {ep ? (
                          <MethodBadge method={ep.method} className="text-[10px]" />
                        ) : null}
                        <code className="font-mono text-[11px] text-foreground break-all">
                          {renderHighlightedUrl(
                            ep ? getDisplayPath(ep) : s.endpoint_id,
                            "adaptive"
                          )}
                        </code>
                      </a>
                    ) : (
                      <Badge tone="neutral" className="self-start sm:self-center">
                        Local
                      </Badge>
                    )}
                  </li>
                );
              })}
            </ol>
          </div>
        ) : null}
      </section>

      {/* Step 3: First Request */}
      {sampleEp ? (
        <section className="space-y-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <span className="inline-flex size-6 items-center justify-center rounded-full border border-border bg-muted font-mono text-xs font-semibold">
                3
              </span>
              <h2 className="text-base font-semibold tracking-tight">
                Make Your First Request
              </h2>
            </div>
            <a
              href={`#endpoint/${encodeURIComponent(sampleEp.id)}`}
              className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground hover:text-foreground"
            >
              <MethodBadge method={sampleEp.method} className="text-[10px]" />
              <code className="font-mono">
                {renderHighlightedUrl(getDisplayPath(sampleEp), "adaptive")}
              </code>
              <ArrowRight className="size-3" />
            </a>
          </div>

          <div className="overflow-hidden rounded-xl border border-code-border bg-code-bg">
            <Tabs
              value={reqTab}
              onValueChange={(v) => setReqTab(v as "http" | "curl" | "rust")}
            >
              <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3 py-2">
                <TabsList className="h-7 bg-zinc-900/90 p-0.5 text-zinc-400">
                  <TabsTrigger
                    value="http"
                    className="h-6 px-2 text-[11.5px] data-[state=active]:bg-zinc-800 data-[state=active]:text-white"
                  >
                    HTTP
                  </TabsTrigger>
                  {sampleEp.wire_example ? (
                    <TabsTrigger
                      value="curl"
                      className="h-6 px-2 text-[11.5px] data-[state=active]:bg-zinc-800 data-[state=active]:text-white"
                    >
                      cURL
                    </TabsTrigger>
                  ) : null}
                  {sampleEp.rust_snippet ? (
                    <TabsTrigger
                      value="rust"
                      className="h-6 px-2 text-[11.5px] data-[state=active]:bg-zinc-800 data-[state=active]:text-white"
                    >
                      Rust
                    </TabsTrigger>
                  ) : null}
                </TabsList>
                <CopyButton text={sampleRaw} label="Copy" variant="code" />
              </div>
              <TabsContent value={reqTab} className="m-0">
                <pre className="max-h-[360px] overflow-auto p-4 font-mono text-[12px] leading-relaxed text-code-fg whitespace-pre-wrap break-all">
                  {sampleCode}
                </pre>
              </TabsContent>
            </Tabs>
          </div>

          {respExampleJson ? (
            <div className="overflow-hidden rounded-xl border border-code-border bg-code-bg">
              <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3.5 py-2">
                <span className="inline-flex items-center gap-2 font-mono text-[11px] text-zinc-300">
                  <Terminal className="size-3.5 text-emerald-400" />
                  <span>Response Example</span>
                  <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] text-emerald-300">
                    200 OK
                  </span>
                </span>
                <CopyButton text={respExampleJson} label="Copy" variant="code" />
              </div>
              <pre className="max-h-[320px] overflow-auto p-4 font-mono text-[12px] leading-relaxed text-code-fg whitespace-pre-wrap break-words">
                {renderHighlightedJson(respExampleJson)}
              </pre>
            </div>
          ) : null}
        </section>
      ) : null}

      {/* Step 4: End-to-End Workflows */}
      {db.spec.workflows.length > 0 ? (
        <section className="space-y-3.5">
          <div className="flex items-center gap-2.5">
            <span className="inline-flex size-6 items-center justify-center rounded-full border border-border bg-muted font-mono text-xs font-semibold">
              4
            </span>
            <h2 className="text-base font-semibold tracking-tight">
              End-to-End Workflows
            </h2>
          </div>
          <div className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-card">
            {db.spec.workflows.map((w) => (
              <a
                key={w.id}
                href={`#workflows/${encodeURIComponent(w.id)}`}
                className="flex items-center justify-between gap-4 px-4 py-3 transition-colors hover:bg-accent/50"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <GitBranch className="size-3.5 shrink-0 text-muted-foreground" />
                    <span className="truncate text-sm font-medium text-foreground">
                      {w.name}
                    </span>
                  </div>
                  <p className="mt-0.5 truncate text-xs text-muted-foreground">
                    <InlineMd db={db} text={w.summary} links={false} />
                  </p>
                </div>
                <Badge tone="neutral" className="shrink-0">
                  {w.steps.length} steps
                </Badge>
              </a>
            ))}
          </div>
        </section>
      ) : null}
    </div>
  );
}
