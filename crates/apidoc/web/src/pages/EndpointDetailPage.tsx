import { useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  ChevronRight,
  Info,
  KeyRound,
  WrapText,
} from "lucide-react";
import type { ParamLocation, ParamSpec, ValueSource } from "@/types/spec";
import {
  getDisplayPath,
  getEffectiveHost,
  resolveVarId,
  unwrapInnerType,
  type IndexedSpec,
} from "@/lib/spec";
import { cleanEndpointSummary, cleanParamDesc } from "@/lib/cleanText";
import {
  buildCurlCommand,
  buildRawHttp,
  renderHighlightedCurl,
  renderHighlightedHttp,
  renderHighlightedJson,
  renderHighlightedRust,
  renderHighlightedRustType,
  renderHighlightedSigning,
  renderHighlightedUrl,
  renderHighlightedValue,
} from "@/lib/highlight";
import {
  Badge,
  Button,
  CopyButton,
  MethodBadge,
  Separator,
} from "@/components/ui/primitives";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@/components/ui/radix";
import {
  BlockMd,
  IdentChip,
  InlineMd,
  RefBadge,
  RefHover,
} from "@/components/RichText";
import { SchemaTree } from "@/components/SchemaTree";
import { cn } from "@/lib/utils";

const DYNAMIC_LOCATION_GROUPS: { id: ParamLocation; label: string }[] = [
  { id: "header", label: "HTTP Headers" },
  { id: "query", label: "Query Parameters" },
  { id: "form", label: "Form Body" },
  { id: "json_body", label: "JSON Body" },
  { id: "raw_bytes", label: "Raw Binary Body" },
];

function ParamTypeLink({ db, ty }: { db: IndexedSpec; ty: string }) {
  const inner = unwrapInnerType(ty);
  if (db.enumByTy.has(inner)) {
    const first = db.enumByTy.get(inner)![0];
    return (
      <RefHover db={db} tip={`enum:${inner}`}>
        <a
          href={`#constants/${encodeURIComponent(first.id)}`}
          className="font-mono text-xs text-foreground underline decoration-dotted decoration-muted-foreground underline-offset-3 hover:decoration-solid"
        >
          {renderHighlightedRustType(ty, "adaptive")}
        </a>
      </RefHover>
    );
  }
  if (db.schemaByName.has(inner)) {
    const sid = db.schemaByName.get(inner)!;
    return (
      <RefHover db={db} tip={`schema:${sid}`}>
        <a
          href={`#schemas/${encodeURIComponent(sid)}`}
          className="font-mono text-xs text-foreground underline decoration-dotted decoration-muted-foreground underline-offset-3 hover:decoration-solid"
        >
          {renderHighlightedRustType(ty, "adaptive")}
        </a>
      </RefHover>
    );
  }
  if (db.encByType.has(inner)) {
    const eid = db.encByType.get(inner)!;
    return (
      <RefHover db={db} tip={`encoding:${eid}`}>
        <a
          href={`#encodings/${encodeURIComponent(eid)}`}
          className="font-mono text-xs text-foreground underline decoration-dotted decoration-muted-foreground underline-offset-3 hover:decoration-solid"
        >
          {renderHighlightedRustType(ty, "adaptive")}
        </a>
      </RefHover>
    );
  }
  return (
    <span className="font-mono text-xs text-muted-foreground">
      {renderHighlightedRustType(ty, "adaptive")}
    </span>
  );
}

function ParamSourceChip({
  db,
  source,
}: {
  db: IndexedSpec;
  source: ValueSource;
}) {
  if (!source || source.kind === "user_input") return null;
  if (source.kind === "constant") {
    return <Badge tone="neutral">fixed: {source.value}</Badge>;
  }
  if (source.kind === "const_ref") {
    const c = db.constById.get(source.const_id);
    return (
      <RefBadge
        db={db}
        tip={`const:${source.const_id}`}
        label={c ? `${c.name} = ${c.value}` : source.const_id}
      />
    );
  }
  if (source.kind === "token") {
    return (
      <RefBadge
        db={db}
        tip={`token:${source.token_id}`}
        label={`token: ${source.token_id}`}
      />
    );
  }
  if (source.kind === "produced_by") {
    return (
      <RefBadge
        db={db}
        tip={`endpoint:${source.endpoint_id}`}
        label={`← ${source.endpoint_id}.${source.field}`}
      />
    );
  }
  if (source.kind === "computed_by") {
    return (
      <RefBadge
        db={db}
        tip={`algo:${source.algorithm_id}`}
        label={`algo: ${source.algorithm_id}`}
      />
    );
  }
  return null;
}

function ParamRow({ db, param }: { db: IndexedSpec; param: ParamSpec }) {
  const [schemaOpen, setSchemaOpen] = useState(false);
  const innerTy = unwrapInnerType(param.ty);
  const tySchemaId = db.schemaByName.get(innerTy);
  const tySchema = tySchemaId ? db.schemaById.get(tySchemaId) : null;
  const isLinkableParam =
    param.source.kind !== "constant" &&
    param.source.kind !== "const_ref" &&
    param.source.kind !== "computed_by" &&
    innerTy !== "bool";
  const varId = isLinkableParam ? resolveVarId(db, param.name) : null;
  const sharedVar = varId ? db.varById.get(varId) : null;
  const prodCount = sharedVar
    ? new Set(sharedVar.producers.map((p) => p.endpoint.id)).size
    : 0;
  const showVarChip =
    Boolean(sharedVar) &&
    param.source.kind === "user_input" &&
    (prodCount > 0 || sharedVar?.id !== param.name.toLowerCase());

  const fixedValue =
    param.source.kind === "constant"
      ? param.source.value
      : param.source.kind === "const_ref"
        ? db.constById.get(param.source.const_id)?.value
        : undefined;

  const enumVariants = db.enumByTy.get(innerTy) ?? null;

  const cleanedDesc = param.description
    ? cleanParamDesc(param.description, param.name, fixedValue ?? param.example)
    : "";

  // Don't repeat `Example: foo` when `fixed: foo`, `Const = foo`, or inline enum `Values:` already displays it
  const showEnumValues = Boolean(enumVariants?.length) && fixedValue === undefined;
  const showExample =
    Boolean(param.example) &&
    !showEnumValues &&
    (fixedValue === undefined || param.example !== fixedValue);
  const isLongExample =
    showExample &&
    (param.example.length > 64 ||
      param.example.startsWith("{") ||
      param.example.startsWith("["));

  return (
    <div className="py-3.5 first:pt-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-baseline gap-2 min-w-0">
          {sharedVar ? (
            <RefHover db={db} tip={`var:${sharedVar.id}`}>
              <a
                href={`#variables/${encodeURIComponent(sharedVar.id)}`}
                className="font-mono text-[13.5px] font-semibold text-foreground underline decoration-dotted decoration-muted-foreground/70 underline-offset-3 hover:decoration-solid break-all"
              >
                {param.name}
              </a>
            </RefHover>
          ) : (
            <span className="font-mono text-[13.5px] font-semibold text-foreground break-all">
              {param.name}
            </span>
          )}
          <ParamTypeLink db={db} ty={param.ty} />
          {param.required ? (
            <span className="font-mono text-[11px] font-medium text-amber-600 dark:text-amber-400">
              required
            </span>
          ) : (
            <span className="font-mono text-[11px] text-muted-foreground/70">
              optional
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {param.encoding && param.encoding !== "plain" ? (
            <RefBadge
              db={db}
              tip={`encoding:${param.encoding}`}
              label={param.encoding}
            />
          ) : null}
          <ParamSourceChip db={db} source={param.source} />
          {showVarChip && sharedVar ? (
            <RefBadge
              db={db}
              tip={`var:${sharedVar.id}`}
              label={
                prodCount > 0
                  ? `${sharedVar.id} · ${prodCount} producer${prodCount === 1 ? "" : "s"}`
                  : `var: ${sharedVar.id}`
              }
            />
          ) : null}
        </div>
      </div>

      {cleanedDesc ? (
        <p className="mt-1.5 text-[13.5px] leading-relaxed text-muted-foreground">
          <InlineMd db={db} text={cleanedDesc} />
        </p>
      ) : null}

      {showEnumValues && enumVariants ? (
        <div className="mt-2 flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
          <span>Values:</span>
          {enumVariants.map((v) => {
            const variantShort = v.name.split("::").pop() || "";
            const isNumeric = /^-?\d+$/.test(v.value);
            return (
              <RefHover key={v.id} db={db} tip={`enum:${innerTy}`}>
                <a
                  href={`#constants/${encodeURIComponent(v.id)}`}
                  className="inline-flex items-baseline gap-1 rounded border border-border bg-muted/50 px-1.5 py-0.5 font-mono text-[11px] text-foreground transition-colors hover:border-foreground/30 hover:bg-accent"
                >
                  <span className="font-semibold">{v.value}</span>
                  {isNumeric && variantShort ? (
                    <span className="text-[10.5px] font-normal text-muted-foreground">
                      {variantShort}
                    </span>
                  ) : null}
                </a>
              </RefHover>
            );
          })}
        </div>
      ) : null}

      {showExample ? (
        isLongExample ? (
          <div className="mt-2 flex items-start justify-between gap-2 rounded-md border border-border bg-muted/40 px-2.5 py-1.5">
            <code className="min-w-0 font-mono text-[11.5px] leading-relaxed text-foreground break-all">
              {renderHighlightedValue(param.example, "adaptive")}
            </code>
            <CopyButton text={param.example} variant="ghost" />
          </div>
        ) : (
          <div className="mt-1.5 flex items-baseline gap-1.5 text-xs text-muted-foreground">
            <span>Example:</span>
            <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11.5px] text-foreground break-all">
              {renderHighlightedValue(param.example, "adaptive")}
            </code>
          </div>
        )
      ) : null}

      {tySchema ? (
        <Collapsible open={schemaOpen} onOpenChange={setSchemaOpen}>
          <CollapsibleTrigger asChild>
            <button
              type="button"
              className="mt-2 inline-flex items-center gap-1 rounded-md border border-border bg-muted/40 px-2 py-1 text-xs font-medium text-foreground hover:bg-accent cursor-pointer"
            >
              <ChevronRight
                className={cn(
                  "size-3.5 transition-transform",
                  schemaOpen && "rotate-90"
                )}
              />
              <span>
                Item schema:{" "}
                <span className="font-mono">{tySchema.name}</span>
              </span>
            </button>
          </CollapsibleTrigger>
          <CollapsibleContent className="mt-2 rounded-lg border border-border bg-muted/20 px-3 py-1">
            <SchemaTree
              db={db}
              schema={tySchema.schema}
              defs={tySchema.schema.definitions || {}}
            />
          </CollapsibleContent>
        </Collapsible>
      ) : null}
    </div>
  );
}

function FixedQuerySection({
  db,
  params,
  defaultOpen,
}: {
  db: IndexedSpec;
  params: ParamSpec[];
  defaultOpen: boolean;
}) {
  const [open, setOpen] = useState(defaultOpen);

  return (
    <Collapsible open={open} onOpenChange={setOpen}>
      <div className="rounded-lg border border-border bg-muted/20">
        <CollapsibleTrigger asChild>
          <button
            type="button"
            className="flex w-full items-center justify-between gap-3 px-3.5 py-2.5 text-left transition-colors hover:bg-accent/50 cursor-pointer"
          >
            <div className="flex min-w-0 items-center gap-2">
              <ChevronRight
                className={cn(
                  "size-3.5 shrink-0 text-muted-foreground transition-transform",
                  open && "rotate-90"
                )}
              />
              <span className="text-[11px] font-semibold tracking-wider text-muted-foreground uppercase">
                Fixed Query Parameters
              </span>
              <span className="font-mono text-[11px] text-muted-foreground tabular-nums">
                ({params.length})
              </span>
            </div>
            {!open ? (
              <div className="hidden min-w-0 items-center gap-1.5 overflow-hidden sm:flex">
                {params.slice(0, 3).map((p) => (
                  <code
                    key={p.name}
                    className="truncate rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground"
                  >
                    <span className="syn-key">{p.name}</span>
                    <span className="syn-punct">=</span>
                    {renderHighlightedValue(p.example, "adaptive")}
                  </code>
                ))}
                {params.length > 3 ? (
                  <span className="font-mono text-[11px] text-muted-foreground">
                    +{params.length - 3}
                  </span>
                ) : null}
              </div>
            ) : null}
          </button>
        </CollapsibleTrigger>
        <CollapsibleContent className="border-t border-border px-3.5">
          <div className="divide-y divide-border">
            {params.map((pm) => (
              <ParamRow key={`fq:${pm.name}`} db={db} param={pm} />
            ))}
          </div>
        </CollapsibleContent>
      </div>
    </Collapsible>
  );
}

export function EndpointDetailPage({
  db,
  endpointId,
}: {
  db: IndexedSpec;
  endpointId: string;
}) {
  const ep = db.epById.get(endpointId);
  const [codeTab, setCodeTab] = useState<"http" | "curl" | "rust">("http");
  const defaultHttpVariant =
    ep?.wire_example && ep.wire_example.full_url !== ep.wire_example.logical_url
      ? "logical"
      : "full";
  const [httpVariant, setHttpVariant] = useState<"full" | "logical">(
    defaultHttpVariant
  );
  const [wrap, setWrap] = useState(true);
  const [schemaView, setSchemaView] = useState<"tree" | "json">("tree");

  if (!ep) {
    return (
      <div className="mx-auto max-w-2xl py-20 text-center">
        <p className="text-sm text-muted-foreground">
          Endpoint <code className="font-mono">{endpointId}</code> not found.
        </p>
        <Button asChild variant="outline" className="mt-4">
          <a href="#endpoints">Browse all endpoints</a>
        </Button>
      </div>
    );
  }

  const prof = db.profById.get(ep.profile);
  const cat = db.catByRaw.get(ep.category);
  const isCatalog = ep.status !== "typed";
  const showLead = !isCatalog || !ep.response_fields.length;
  const effectiveHost = getEffectiveHost(db, ep);
  const displayPath = getDisplayPath(ep);

  // Group dynamic parameters and Fixed Query parameters
  const dynamicGroups = DYNAMIC_LOCATION_GROUPS.map((g) => ({
    ...g,
    items: ep.params.filter((p) => p.location === g.id),
  })).filter((g) => g.items.length > 0);
  const fixedQueryParams = ep.params.filter((p) => p.location === "fixed_query");
  const fixedHasDiscriminator = fixedQueryParams.some((p) =>
    ["method", "a", "opera", "do", "type"].includes(p.name)
  );
  const defaultFixedOpen =
    dynamicGroups.length === 0 ||
    fixedQueryParams.length <= 4 ||
    fixedHasDiscriminator;

  const isBinaryResponse =
    ep.response_schema?.title === "BinaryStreamResponse";
  const responseExampleJson =
    !isBinaryResponse && ep.response_example
      ? JSON.stringify(ep.response_example, null, 2)
      : "";

  // Unified code tabs availability
  const hasWire = Boolean(ep.wire_example);
  const hasRust = Boolean(ep.rust_snippet);
  const activeTab =
    codeTab === "rust" && !hasRust
      ? "http"
      : codeTab === "curl" && !hasWire
        ? "http"
        : codeTab;

  let codeRaw = "";
  let codeContent: React.ReactNode = null;
  if (activeTab === "rust" && ep.rust_snippet) {
    codeRaw = ep.rust_snippet;
    codeContent = renderHighlightedRust(ep.rust_snippet);
  } else if (activeTab === "curl" && ep.wire_example) {
    codeRaw = buildCurlCommand(ep.wire_example);
    codeContent = renderHighlightedCurl(codeRaw);
  } else if (ep.wire_example) {
    const url =
      httpVariant === "full"
        ? ep.wire_example.full_url
        : ep.wire_example.logical_url;
    codeRaw = buildRawHttp(ep.wire_example, url);
    codeContent = renderHighlightedHttp(
      ep.wire_example.method,
      url,
      ep.wire_example.headers,
      ep.wire_example.body_preview,
      ep.wire_example.body_content_type
    );
  } else if (prof) {
    const sampleUrl = ep.path.startsWith("http")
      ? ep.path
      : prof.host + ep.path;
    const headers: [string, string][] = [["User-Agent", prof.user_agent_example]];
    if (prof.cookies !== "None") {
      const ck = prof.cookies.replace(/^Cookie:\s*/i, "");
      headers.push(["Cookie", ck]);
    }
    codeRaw = `${ep.method} ${sampleUrl}\nUser-Agent: ${prof.user_agent_example}${prof.cookies !== "None" ? `\n${prof.cookies}` : ""}`;
    codeContent = renderHighlightedHttp(ep.method, sampleUrl, headers);
  }

  const hasRichSchema = Boolean(
    ep.response_schema &&
      (ep.response_schema.properties ||
        ep.response_schema.$ref ||
        ep.response_schema.oneOf ||
        ep.response_schema.anyOf)
  );
  const rawSchemaJson = hasRichSchema
    ? JSON.stringify(ep.response_schema, null, 2)
    : "";

  // Sibling prev/next
  let prev = null;
  let next = null;
  if (cat) {
    const idx = cat.endpoints.findIndex((e) => e.id === ep.id);
    if (idx > 0) prev = cat.endpoints[idx - 1];
    if (idx >= 0 && idx + 1 < cat.endpoints.length)
      next = cat.endpoints[idx + 1];
  }

  return (
    <div className="mx-auto max-w-6xl pb-16">
      {/* Breadcrumb */}
      <div className="mb-4 flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
        <a href="#overview" className="hover:text-foreground">
          Overview
        </a>
        <span>/</span>
        {cat ? (
          <>
            <a href={`#category/${cat.slug}`} className="hover:text-foreground">
              {cat.shortLabel}
            </a>
            <span>/</span>
          </>
        ) : null}
        <span className="font-mono text-foreground break-all">{displayPath}</span>
      </div>

      {/* Main 2-column docs layout */}
      <div className="grid grid-cols-1 items-start gap-8 lg:grid-cols-[minmax(0,1fr)_400px] xl:grid-cols-[minmax(0,1fr)_450px]">
        {/* Left: Specification */}
        <div className="min-w-0 space-y-8">
          {/* Header */}
          <header className="space-y-3.5">
            {db.showTypedStatus ? (
              <div className="flex flex-wrap items-center gap-2">
                <Badge tone={isCatalog ? "neutral" : "get"}>
                  {isCatalog ? "Cataloged" : "Typed in Rust"}
                </Badge>
                <RefBadge
                  db={db}
                  tip={`profile:${ep.profile}`}
                  label={ep.profile}
                />
              </div>
            ) : (
              <div className="flex flex-wrap items-center gap-2">
                <RefBadge
                  db={db}
                  tip={`profile:${ep.profile}`}
                  label={ep.profile}
                />
              </div>
            )}

            <h1 className="text-2xl font-bold tracking-tight text-foreground break-words">
              {ep.name && ep.name !== ep.path ? ep.name : displayPath}
            </h1>

            {showLead && ep.summary ? (
              <p className="text-[14.5px] leading-relaxed text-muted-foreground">
                <InlineMd
                  db={db}
                  text={cleanEndpointSummary(ep.summary, ep.path)}
                />
              </p>
            ) : null}

            {/* Clean single URL bar */}
            <div className="flex items-center justify-between gap-2 rounded-lg border border-border bg-muted/40 px-3 py-2">
              <div className="flex min-w-0 items-center gap-2.5">
                <MethodBadge method={ep.method} className="shrink-0" />
                <code className="min-w-0 font-mono text-[13px] break-all">
                  {effectiveHost && !ep.path.startsWith("http") ? (
                    <span className="text-muted-foreground">{effectiveHost}</span>
                  ) : null}
                  {renderHighlightedUrl(displayPath, "adaptive")}
                </code>
              </div>
              <div className="flex shrink-0 items-center gap-1">
                <CopyButton text={displayPath} label="Copy" variant="ghost" />
                <CopyButton
                  text={window.location.href}
                  label="Link"
                  ariaLabel="Copy permalink"
                  variant="ghost"
                  className="text-muted-foreground"
                />
              </div>
            </div>

            {/* Auth & Signing summary block */}
            <div className="rounded-lg border border-border bg-muted/25 px-3.5 py-2.5 text-xs space-y-1.5">
              <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span className="inline-flex items-center gap-1.5 font-medium text-foreground">
                  <KeyRound className="size-3.5 text-muted-foreground" />
                  Auth &amp; Signing
                </span>
                {prof ? (
                  <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-foreground break-words">
                    {renderHighlightedSigning(prof.signing_scheme, "adaptive")}
                  </code>
                ) : null}
              </div>
              {ep.required_tokens.length > 0 ? (
                <div className="flex flex-wrap items-center gap-1.5 pt-0.5 text-muted-foreground">
                  <span>Tokens:</span>
                  {ep.required_tokens.map((tok) => (
                    <RefBadge key={tok} db={db} tip={`token:${tok}`} label={tok} />
                  ))}
                </div>
              ) : (
                <div className="text-muted-foreground">
                  No session token required for this endpoint.
                </div>
              )}
            </div>
          </header>

          {isCatalog ? (
            <div className="flex items-start gap-2.5 rounded-lg border border-border bg-muted/30 px-3.5 py-3 text-xs leading-relaxed text-muted-foreground">
              <Info className="mt-0.5 size-4 shrink-0 text-foreground" />
              <div className="min-w-0">
                Cataloged from static binary/ASAR extraction (
                <code className="font-mono text-foreground break-all">
                  {ep.source_bins}
                </code>
                ). Request and response structs are not yet typed in{" "}
                <code className="font-mono text-foreground">{db.crateLabel}</code>.
              </div>
            </div>
          ) : null}

          {ep.remarks ? (
            <div className="flex items-start gap-2.5 rounded-lg border border-border bg-muted/30 px-3.5 py-3 text-[13px] text-muted-foreground">
              <Info className="mt-0.5 size-4 shrink-0 text-foreground" />
              <div className="min-w-0">
                <BlockMd db={db} text={ep.remarks} />
              </div>
            </div>
          ) : null}

          {ep.returns ? (
            <div className="text-[13.5px] text-muted-foreground">
              <span className="font-semibold text-foreground">Returns: </span>
              <InlineMd db={db} text={ep.returns} />
            </div>
          ) : null}

          {/* Parameters */}
          <section className="space-y-4">
            <div className="flex items-baseline justify-between border-b border-border pb-2">
              <h2 className="text-base font-semibold tracking-tight">
                Parameters
              </h2>
              <span className="font-mono text-xs text-muted-foreground tabular-nums">
                {ep.params.length}
              </span>
            </div>

            {dynamicGroups.length === 0 && fixedQueryParams.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No endpoint-specific parameters beyond the transport profile's
                automatic query suffix and cookies.
              </p>
            ) : (
              <div className="space-y-6">
                {fixedQueryParams.length > 0 && fixedHasDiscriminator ? (
                  <FixedQuerySection
                    key={`fq-sec:${ep.id}`}
                    db={db}
                    params={fixedQueryParams}
                    defaultOpen={defaultFixedOpen}
                  />
                ) : null}

                {dynamicGroups.map((group) => (
                  <div key={group.id}>
                    <div className="mb-1 flex items-center justify-between text-[11px] font-semibold tracking-wider text-muted-foreground uppercase">
                      <span>{group.label}</span>
                      <span className="font-mono tabular-nums">
                        {group.items.length}
                      </span>
                    </div>
                    <div className="divide-y divide-border border-t border-border">
                      {group.items.map((pm) => (
                        <ParamRow
                          key={`${pm.location}:${pm.name}`}
                          db={db}
                          param={pm}
                        />
                      ))}
                    </div>
                  </div>
                ))}

                {fixedQueryParams.length > 0 && !fixedHasDiscriminator ? (
                  <FixedQuerySection
                    key={`fq-sec:${ep.id}`}
                    db={db}
                    params={fixedQueryParams}
                    defaultOpen={defaultFixedOpen}
                  />
                ) : null}
              </div>
            )}
          </section>

          {/* Response Codes */}
          {ep.responses && ep.responses.length > 0 ? (
            <section className="space-y-3">
              <h2 className="border-b border-border pb-2 text-base font-semibold tracking-tight">
                Response Codes
              </h2>
              <div className="divide-y divide-border">
                {ep.responses.map((r, idx) => {
                  const isOk =
                    r.code === "0" ||
                    r.code === "200" ||
                    r.code === "206" ||
                    r.code === "200/206" ||
                    r.code === "110000";
                  return (
                    <div
                      key={`${r.code}-${idx}`}
                      className="flex items-baseline gap-3.5 py-2.5 text-[13.5px]"
                    >
                      <Badge
                        tone={isOk ? "get" : "warn"}
                        className="min-w-16 w-auto justify-center shrink-0 px-2"
                      >
                        {r.code}
                      </Badge>
                      <div className="min-w-0 text-muted-foreground">
                        <InlineMd db={db} text={r.description} />
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
          ) : null}

          {/* Response Schema */}
          {hasRichSchema && ep.response_schema ? (
            <section className="space-y-3">
              <div className="flex items-center justify-between border-b border-border pb-2">
                <h2 className="text-base font-semibold tracking-tight">
                  Response Schema
                </h2>
                <Tabs
                  value={schemaView}
                  onValueChange={(v) => setSchemaView(v as "tree" | "json")}
                >
                  <TabsList>
                    <TabsTrigger value="tree">Tree</TabsTrigger>
                    <TabsTrigger value="json">JSON</TabsTrigger>
                  </TabsList>
                </Tabs>
              </div>
              {schemaView === "tree" ? (
                <SchemaTree
                  db={db}
                  schema={ep.response_schema}
                  defs={ep.response_schema.definitions || {}}
                />
              ) : (
                <div className="overflow-hidden rounded-lg border border-code-border bg-code-bg">
                  <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3 py-1.5">
                    <span className="font-mono text-[11px] text-zinc-400">
                      schema.json
                    </span>
                    <CopyButton
                      text={rawSchemaJson}
                      label="Copy"
                      variant="code"
                    />
                  </div>
                  <pre className="max-h-[460px] overflow-auto p-3.5 font-mono text-xs leading-relaxed text-code-fg whitespace-pre-wrap break-words">
                    {renderHighlightedJson(rawSchemaJson)}
                  </pre>
                </div>
              )}
            </section>
          ) : ep.response_fields.length > 0 ? (
            <section className="space-y-3">
              <h2 className="border-b border-border pb-2 text-base font-semibold tracking-tight">
                Response Fields
              </h2>
              <div className="flex flex-wrap gap-1.5">
                {ep.response_fields.map((f) => {
                  const vid = resolveVarId(db, f);
                  if (vid && db.varById.get(vid)?.hasFlow) {
                    return <RefBadge key={f} db={db} tip={`var:${vid}`} label={f} />;
                  }
                  return (
                    <code
                      key={f}
                      className="rounded-md border border-border bg-muted/50 px-2 py-0.5 font-mono text-xs text-foreground"
                    >
                      {f}
                    </code>
                  );
                })}
              </div>
            </section>
          ) : null}

          {/* See Also */}
          {ep.see_also && ep.see_also.length > 0 ? (
            <section className="space-y-3">
              <h2 className="border-b border-border pb-2 text-base font-semibold tracking-tight">
                See Also
              </h2>
              <div className="flex flex-wrap gap-1.5">
                {ep.see_also.map((ref) => (
                  <IdentChip key={ref} db={db} name={ref} />
                ))}
              </div>
            </section>
          ) : null}

          {/* Prev / Next */}
          {prev || next ? (
            <>
              <Separator />
              <nav
                className="grid grid-cols-1 gap-3 sm:grid-cols-2"
                aria-label="Adjacent endpoints"
              >
                {prev ? (
                  <a
                    href={`#endpoint/${encodeURIComponent(prev.id)}`}
                    className="group flex flex-col gap-1 rounded-lg border border-border p-3 transition-colors hover:border-foreground/25"
                  >
                    <span className="inline-flex items-center gap-1 text-[11px] text-muted-foreground">
                      <ArrowLeft className="size-3" /> Previous
                    </span>
                    <span className="truncate font-mono text-xs font-medium text-foreground">
                      {prev.status === "typed" ? prev.name : prev.path}
                    </span>
                  </a>
                ) : (
                  <div />
                )}
                {next ? (
                  <a
                    href={`#endpoint/${encodeURIComponent(next.id)}`}
                    className="group flex flex-col items-end gap-1 rounded-lg border border-border p-3 text-right transition-colors hover:border-foreground/25"
                  >
                    <span className="inline-flex items-center gap-1 text-[11px] text-muted-foreground">
                      Next <ArrowRight className="size-3" />
                    </span>
                    <span className="max-w-full truncate font-mono text-xs font-medium text-foreground">
                      {next.status === "typed" ? next.name : next.path}
                    </span>
                  </a>
                ) : null}
              </nav>
            </>
          ) : null}
        </div>

        {/* Right: Single Unified Sticky Inspector */}
        <aside className="min-w-0 space-y-4 lg:sticky lg:top-6">
          {codeContent ? (
            <div className="overflow-hidden rounded-xl border border-code-border bg-code-bg shadow-sm">
              <Tabs
                value={activeTab}
                onValueChange={(v) => setCodeTab(v as "http" | "curl" | "rust")}
              >
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-code-border bg-code-header px-3 py-2">
                  <TabsList className="h-7 bg-zinc-900/90 p-0.5 text-zinc-400">
                    <TabsTrigger
                      value="http"
                      className="h-6 px-2 text-[11.5px] data-[state=active]:bg-zinc-800 data-[state=active]:text-white"
                    >
                      HTTP
                    </TabsTrigger>
                    {hasWire ? (
                      <TabsTrigger
                        value="curl"
                        className="h-6 px-2 text-[11.5px] data-[state=active]:bg-zinc-800 data-[state=active]:text-white"
                      >
                        cURL
                      </TabsTrigger>
                    ) : null}
                    {hasRust ? (
                      <TabsTrigger
                        value="rust"
                        className="h-6 px-2 text-[11.5px] data-[state=active]:bg-zinc-800 data-[state=active]:text-white"
                      >
                        Rust
                      </TabsTrigger>
                    ) : null}
                  </TabsList>

                  <div className="flex items-center gap-1.5">
                    {activeTab === "http" && hasWire ? (
                      <button
                        type="button"
                        onClick={() =>
                          setHttpVariant((v) =>
                            v === "full" ? "logical" : "full"
                          )
                        }
                        className="rounded border border-zinc-700/70 bg-zinc-800/60 px-2 py-0.5 font-mono text-[10.5px] text-zinc-300 hover:bg-zinc-700/80 hover:text-white cursor-pointer"
                        title="Toggle signed vs logical query string"
                      >
                        {httpVariant === "full" ? "Signed" : "Logical"}
                      </button>
                    ) : null}
                    <Button
                      variant="code"
                      size="icon-xs"
                      onClick={() => setWrap((w) => !w)}
                      title={wrap ? "Disable line wrap" : "Enable line wrap"}
                      className={cn(wrap && "border-zinc-500 text-white")}
                    >
                      <WrapText className="size-3.5" />
                    </Button>
                    <CopyButton text={codeRaw} label="Copy" variant="code" />
                  </div>
                </div>

                <TabsContent value={activeTab} className="m-0">
                  <pre
                    className={cn(
                      "max-h-[56vh] overflow-auto p-4 font-mono text-[12px] leading-relaxed text-code-fg",
                      wrap ? "whitespace-pre-wrap break-all" : "whitespace-pre"
                    )}
                  >
                    {codeContent}
                  </pre>
                </TabsContent>
              </Tabs>
            </div>
          ) : null}

          {isBinaryResponse ? (
            <div className="overflow-hidden rounded-xl border border-code-border bg-code-bg shadow-sm">
              <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3.5 py-2">
                <span className="font-mono text-[11.5px] font-medium text-zinc-200">
                  Response Example
                </span>
                <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                  200 OK
                </span>
              </div>
              <div className="p-4 font-mono text-[12px] text-zinc-300 space-y-1">
                <div>
                  <span className="text-sky-300">Content-Type</span>
                  <span className="text-zinc-500">: </span>
                  <span className="text-teal-300">application/octet-stream</span>
                </div>
                <div className="text-zinc-400">
                  <span className="italic text-zinc-500">&lt;raw binary stream&gt;</span>{" "}
                  <span className="text-zinc-500">-</span>{" "}
                  {renderHighlightedRust("client.execute_bytes(...)", "dark")}
                </div>
              </div>
            </div>
          ) : responseExampleJson ? (
            <div className="overflow-hidden rounded-xl border border-code-border bg-code-bg shadow-sm">
              <div className="flex items-center justify-between border-b border-code-border bg-code-header px-3.5 py-2">
                <div className="flex items-center gap-2">
                  <span className="font-mono text-[11.5px] font-medium text-zinc-200">
                    Response Example
                  </span>
                  <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                    200 OK
                  </span>
                </div>
                <CopyButton
                  text={responseExampleJson}
                  label="Copy"
                  variant="code"
                />
              </div>
              <pre
                className={cn(
                  "max-h-[40vh] overflow-auto p-4 font-mono text-[12px] leading-relaxed text-code-fg",
                  wrap ? "whitespace-pre-wrap break-words" : "whitespace-pre"
                )}
              >
                {renderHighlightedJson(responseExampleJson)}
              </pre>
            </div>
          ) : null}

          {prof ? (
            <div className="rounded-xl border border-border bg-card p-4 text-xs">
              <div className="mb-3 flex items-center justify-between gap-2">
                <div className="font-medium text-foreground">
                  Profile{" "}
                  <code className="ml-1 rounded bg-muted px-1.5 py-0.5 font-mono text-[11px]">
                    {prof.id}
                  </code>
                </div>
                <a
                  href={`#profiles/${encodeURIComponent(prof.id)}`}
                  className="text-muted-foreground hover:text-foreground"
                >
                  Inspect →
                </a>
              </div>
              <dl className="space-y-2 text-muted-foreground">
                <div className="flex gap-2">
                  <dt className="w-14 shrink-0">Host</dt>
                  <dd className="min-w-0 font-mono text-foreground break-all">
                    {renderHighlightedUrl(effectiveHost || prof.host, "adaptive")}
                  </dd>
                </div>
                <div className="flex gap-2">
                  <dt className="w-14 shrink-0">Signing</dt>
                  <dd className="min-w-0 font-mono text-foreground break-words">
                    {renderHighlightedSigning(prof.signing_scheme, "adaptive")}
                  </dd>
                </div>
                {ep.ref_addr ? (
                  <div className="flex gap-2">
                    <dt className="w-14 shrink-0">Source</dt>
                    <dd className="min-w-0 font-mono text-foreground break-all">
                      {ep.ref_addr}
                    </dd>
                  </div>
                ) : null}
              </dl>
            </div>
          ) : null}
        </aside>
      </div>
    </div>
  );
}
