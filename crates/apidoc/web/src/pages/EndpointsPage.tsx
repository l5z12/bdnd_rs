import { useEffect, useMemo, useState } from "react";
import { RotateCcw, Search, X } from "lucide-react";
import type { EndpointSpec } from "@/types/spec";
import {
  getDisplayPath,
  matchesAllTokens,
  tokenizeQuery,
  type IndexedSpec,
} from "@/lib/spec";
import { cleanEndpointSummary } from "@/lib/cleanText";
import { renderHighlightedUrl } from "@/lib/highlight";
import { Badge, Button, Input, MethodBadge } from "@/components/ui/primitives";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@/components/ui/radix";
import { BlockMd, HighlightText, InlineMd, RefHover } from "@/components/RichText";

export function EndpointsPage({
  db,
  title,
  description,
  sourceList,
  scopeKey,
  showCategoryCol,
  initialProfile,
  onClearInitialProfile,
}: {
  db: IndexedSpec;
  title: string;
  description?: string;
  sourceList: EndpointSpec[];
  scopeKey: string;
  showCategoryCol: boolean;
  initialProfile: string | null;
  onClearInitialProfile: () => void;
}) {
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState<"all" | "typed" | "cataloged">("all");
  const [method, setMethod] = useState<"all" | "GET" | "POST">("all");
  const [profile, setProfile] = useState<string>("all");

  useEffect(() => {
    setQuery("");
    setStatus("all");
    setMethod("all");
    setProfile(initialProfile || "all");
    if (initialProfile) onClearInitialProfile();
  }, [scopeKey, initialProfile, onClearInitialProfile]);

  const tokens = useMemo(() => tokenizeQuery(query), [query]);

  const rows = useMemo(() => {
    const idx = showCategoryCol ? db.epGlobalSearch : db.epLocalSearch;
    return sourceList.filter((ep) => {
      if (status !== "all" && ep.status !== status) return false;
      if (method !== "all" && !ep.method.toUpperCase().includes(method))
        return false;
      if (profile !== "all" && ep.profile !== profile) return false;
      if (!tokens.length) return true;
      return matchesAllTokens(idx.get(ep.id) || "", tokens);
    });
  }, [
    sourceList,
    status,
    method,
    profile,
    tokens,
    showCategoryCol,
    db.epGlobalSearch,
    db.epLocalSearch,
  ]);

  const hasFilters =
    query.trim() !== "" ||
    status !== "all" ||
    method !== "all" ||
    profile !== "all";

  const resetFilters = () => {
    setQuery("");
    setStatus("all");
    setMethod("all");
    setProfile("all");
  };

  const typedInScope = useMemo(
    () => sourceList.filter((e) => e.status === "typed").length,
    [sourceList]
  );

  return (
    <div className="mx-auto max-w-5xl space-y-5 pb-16">
      <div className="space-y-1.5 border-b border-border pb-4">
        <div className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <a href="#overview" className="hover:text-foreground">
            Overview
          </a>
          <span>/</span>
          <a href="#endpoints" className="hover:text-foreground">
            Endpoints
          </a>
          <span>/</span>
          <span className="truncate text-foreground">
            <InlineMd db={db} text={title} links={false} />
          </span>
        </div>
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h1 className="text-2xl font-bold tracking-tight">
            <InlineMd db={db} text={title} links={false} />
          </h1>
          <span className="font-mono text-xs text-muted-foreground tabular-nums">
            {db.showTypedStatus
              ? `${typedInScope} typed · ${sourceList.length - typedInScope} cataloged`
              : `${sourceList.length} endpoint${sourceList.length === 1 ? "" : "s"}`}
          </span>
        </div>
        {description ? (
          <div className="max-w-3xl text-sm leading-relaxed text-muted-foreground">
            <BlockMd db={db} text={description} />
          </div>
        ) : null}
      </div>

      {/* Filter toolbar */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-[200px] flex-1">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by path, struct, parameter, field, or DLL..."
            className="pl-8 pr-7 text-xs"
          />
          {query ? (
            <button
              type="button"
              onClick={() => setQuery("")}
              aria-label="Clear filter"
              className="absolute right-1.5 top-1/2 inline-flex size-5 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer"
            >
              <X className="size-3.5" />
            </button>
          ) : null}
        </div>

        {db.showTypedStatus ? (
          <Tabs
            value={status}
            onValueChange={(v) => setStatus(v as "all" | "typed" | "cataloged")}
          >
            <TabsList>
              <TabsTrigger value="all">All</TabsTrigger>
              <TabsTrigger value="typed">Typed</TabsTrigger>
              <TabsTrigger value="cataloged">Catalog</TabsTrigger>
            </TabsList>
          </Tabs>
        ) : null}

        <Tabs
          value={method}
          onValueChange={(v) => setMethod(v as "all" | "GET" | "POST")}
        >
          <TabsList>
            <TabsTrigger value="all">Any</TabsTrigger>
            <TabsTrigger value="GET">GET</TabsTrigger>
            <TabsTrigger value="POST">POST</TabsTrigger>
          </TabsList>
        </Tabs>

        <Select value={profile} onValueChange={setProfile}>
          <SelectTrigger className="w-[148px]" aria-label="Filter by profile">
            <SelectValue placeholder="All Profiles" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">All Profiles</SelectItem>
            {db.spec.profiles.map((p) => (
              <SelectItem key={p.id} value={p.id}>
                {p.id}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>

        {hasFilters ? (
          <Button variant="ghost" size="sm" onClick={resetFilters}>
            <RotateCcw className="size-3" />
            <span>Reset</span>
          </Button>
        ) : null}

        <span className="ml-auto font-mono text-xs text-muted-foreground tabular-nums">
          {rows.length} of {sourceList.length}
        </span>
      </div>

      {/* Endpoint List (zero horizontal overflow) */}
      <div className="overflow-hidden rounded-lg border border-border bg-card">
        {rows.length === 0 ? (
          <div className="py-12 text-center text-sm text-muted-foreground">
            <p>No endpoints match the current filters.</p>
            {hasFilters ? (
              <Button
                variant="outline"
                size="sm"
                onClick={resetFilters}
                className="mt-3"
              >
                Reset filters
              </Button>
            ) : null}
          </div>
        ) : (
          <div className="divide-y divide-border">
            {rows.map((ep) => {
              const isTyped = ep.status === "typed";
              const cat = db.catByRaw.get(ep.category);
              return (
                <a
                  key={ep.id}
                  href={`#endpoint/${encodeURIComponent(ep.id)}`}
                  className="group flex flex-col gap-2 px-4 py-3 transition-colors hover:bg-accent/50 sm:flex-row sm:items-center sm:justify-between sm:gap-4"
                >
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    <div className="w-[74px] shrink-0 pt-0.5">
                      <MethodBadge method={ep.method} />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                        <span className="font-mono text-[13px] font-medium text-foreground break-all group-hover:underline underline-offset-2">
                          {tokens.length ? (
                            <HighlightText
                              text={getDisplayPath(ep)}
                              tokens={tokens}
                            />
                          ) : (
                            renderHighlightedUrl(getDisplayPath(ep), "adaptive")
                          )}
                        </span>
                        {isTyped && ep.name && ep.name !== ep.path ? (
                          <span className="text-xs font-medium text-muted-foreground">
                            <HighlightText text={ep.name} tokens={tokens} />
                          </span>
                        ) : null}
                      </div>
                      {isTyped && ep.summary ? (
                        <p className="mt-0.5 line-clamp-1 text-xs text-muted-foreground">
                          <InlineMd
                            db={db}
                            text={cleanEndpointSummary(ep.summary, ep.path)}
                            links={false}
                            tokens={tokens}
                          />
                        </p>
                      ) : null}
                    </div>
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-1.5 pl-[86px] sm:pl-0">
                    {db.showTypedStatus ? (
                      isTyped ? (
                        <Badge tone="get">Typed</Badge>
                      ) : (
                        <Badge tone="neutral">Catalog</Badge>
                      )
                    ) : null}
                    <RefHover db={db} tip={`profile:${ep.profile}`}>
                      <Badge tone="neutral">{ep.profile}</Badge>
                    </RefHover>
                    {showCategoryCol && cat ? (
                      <Badge tone="neutral" className="hidden md:inline-flex">
                        {cat.shortLabel}
                      </Badge>
                    ) : null}
                  </div>
                </a>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
