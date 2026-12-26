import { useEffect, useMemo, useState } from "react";
import { Command } from "cmdk";
import { Search, X } from "lucide-react";
import {
  getDisplayPath,
  matchesAllTokens,
  normalizeSearchText,
  tokenizeQuery,
  type IndexedSpec,
} from "@/lib/spec";
import { cleanEndpointSummary } from "@/lib/cleanText";
import { Badge, MethodBadge } from "@/components/ui/primitives";
import { Dialog, DialogContent } from "@/components/ui/radix";
import { HighlightText } from "@/components/RichText";
import { cn } from "@/lib/utils";

type ScopeId =
  | "all"
  | "category"
  | "endpoint"
  | "variable"
  | "token"
  | "const"
  | "algo"
  | "profile"
  | "workflow";

const SCOPES: { id: ScopeId; label: string }[] = [
  { id: "all", label: "All" },
  { id: "endpoint", label: "Endpoints" },
  { id: "variable", label: "Variables" },
  { id: "category", label: "Categories" },
  { id: "token", label: "Tokens" },
  { id: "const", label: "Constants" },
  { id: "algo", label: "Algorithms" },
  { id: "profile", label: "Profiles" },
  { id: "workflow", label: "Workflows" },
];

interface Hit {
  id: string;
  scope: Exclude<ScopeId, "all">;
  score: number;
  hash: string;
  method?: string;
  badge?: string;
  title: string;
  sub: string;
}

export function CommandPalette({
  db,
  open,
  onOpenChange,
  onNavigate,
}: {
  db: IndexedSpec;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onNavigate: (hash: string) => void;
}) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<ScopeId>("all");

  useEffect(() => {
    if (open) {
      setQuery("");
      setScope("all");
    }
  }, [open]);

  const { scopedHits, counts, tokens } = useMemo(() => {
    const normQuery = normalizeSearchText(query);
    const toks = tokenizeQuery(query);
    const allHits: Hit[] = [];

    if (matchesAllTokens("quickstart getting started bootstrap auth setup", toks)) {
      allHits.push({
        id: "page:quickstart",
        scope: "workflow",
        score: toks.length ? 120 : 14,
        hash: "#quickstart",
        badge: "GUIDE",
        title: "Quickstart Guide",
        sub: "Auth profiles, session bootstrap, first request & workflows",
      });
    }

    for (const c of db.categories) {
      const hay = normalizeSearchText(
        `${c.num} ${c.fullLabel} ${c.shortLabel} ${c.slug} ${c.description} category`
      );
      if (matchesAllTokens(hay, toks)) {
        const exact =
          normQuery &&
          (normalizeSearchText(c.fullLabel) === normQuery ||
            normalizeSearchText(c.name) === normQuery ||
            normalizeSearchText(c.shortLabel) === normQuery);
        const titleHit =
          normQuery &&
          (normalizeSearchText(c.fullLabel).includes(normQuery) ||
            normalizeSearchText(c.shortLabel).includes(normQuery));
        allHits.push({
          id: `cat:${c.slug}`,
          scope: "category",
          score: toks.length
            ? exact
              ? 160
              : titleHit
                ? 110
                : 75
            : c.group === "core"
              ? 12
              : 6,
          hash: `#category/${c.slug}`,
          badge: "CATEGORY",
          title: c.fullLabel.replace(/\[`([^`]+)`\]/g, "$1").replace(/`/g, ""),
          sub: db.showTypedStatus
            ? `${c.endpoints.length} endpoints · ${c.typedCount} typed`
            : `${c.endpoints.length} endpoints`,
        });
      }
    }

    for (const a of db.spec.algorithms) {
      const hay = normalizeSearchText(
        `${a.id} ${a.name} ${a.rust_name || ""} ${a.summary} ${a.formula} ${Object.keys(a.constants).join(" ")} ${a.ref_addr}`
      );
      if (matchesAllTokens(hay, toks)) {
        const exact =
          normQuery &&
          (a.id.toLowerCase() === normQuery ||
            a.name.toLowerCase() === normQuery);
        const nameHit =
          normQuery &&
          (a.id.toLowerCase().includes(normQuery) ||
            a.name.toLowerCase().includes(normQuery));
        allHits.push({
          id: `algo:${a.id}`,
          scope: "algo",
          score: toks.length ? (exact ? 140 : nameHit ? 85 : 35) : 5,
          hash: `#algorithms/${encodeURIComponent(a.id)}`,
          badge: "ALGO",
          title: `${a.id} - ${a.name.replace(/\[`([^`]+)`\]/g, "$1").replace(/`/g, "")}`,
          sub: a.summary.replace(/\[`([^`]+)`\]/g, "$1").replace(/`/g, ""),
        });
      }
    }

    for (const v of db.sharedVars) {
      const hay = normalizeSearchText(
        `${v.id} ${v.aliases.join(" ")} shared variable`
      );
      if (matchesAllTokens(hay, toks)) {
        const exact =
          normQuery &&
          (v.id === normQuery ||
            v.aliases.some((a) => a.toLowerCase() === normQuery));
        const nameHit =
          normQuery &&
          (v.id.includes(normQuery) ||
            v.aliases.some((a) => a.toLowerCase().includes(normQuery)));
        const prodCnt = new Set(v.producers.map((p) => p.endpoint.id)).size;
        const consCnt = new Set(v.consumers.map((c) => c.endpoint.id)).size;
        const otherAl = v.aliases.filter((a) => a.toLowerCase() !== v.id);
        allHits.push({
          id: `var:${v.id}`,
          scope: "variable",
          score: toks.length
            ? (exact ? 155 : nameHit ? 95 : 34) + (v.hasFlow ? 12 : 0)
            : v.hasFlow
              ? 8
              : 2,
          hash: `#variables/${encodeURIComponent(v.id)}`,
          badge: "VAR",
          title:
            otherAl.length > 0
              ? `${v.id} (${otherAl.slice(0, 4).join(", ")}${otherAl.length > 4 ? ", …" : ""})`
              : v.id,
          sub: `${prodCnt} producer${prodCnt === 1 ? "" : "s"} · ${consCnt} consumer${consCnt === 1 ? "" : "s"}${v.schemas.length ? ` · ${v.schemas.length} schema${v.schemas.length === 1 ? "" : "s"}` : ""}`,
        });
      }
    }

    for (const t of db.spec.tokens) {
      const hay = normalizeSearchText(
        `${t.id} ${t.name} ${t.ty} ${t.stage_label} ${t.produced_by} ${t.description}`
      );
      if (matchesAllTokens(hay, toks)) {
        const exact =
          normQuery &&
          (t.id.toLowerCase() === normQuery ||
            t.name.toLowerCase() === normQuery);
        const nameHit =
          normQuery &&
          (t.id.toLowerCase().includes(normQuery) ||
            t.name.toLowerCase().includes(normQuery));
        allHits.push({
          id: `tok:${t.id}`,
          scope: "token",
          score: toks.length ? (exact ? 135 : nameHit ? 80 : 32) : 4,
          hash: `#tokens/${encodeURIComponent(t.id)}`,
          badge: "TOKEN",
          title: `${t.name} (${t.ty})`,
          sub: `Stage ${t.stage} · ${t.stage_label}`,
        });
      }
    }

    for (const c of db.spec.constants || []) {
      const hay = normalizeSearchText(
        `${c.id} ${c.name} ${c.rust_path} ${c.value} ${c.group} ${c.ref_addr} ${c.description}`
      );
      if (matchesAllTokens(hay, toks)) {
        const exactVal =
          normQuery &&
          (c.value.toLowerCase() === normQuery ||
            c.name.toLowerCase() === normQuery);
        const nameHit = normQuery && c.name.toLowerCase().includes(normQuery);
        allHits.push({
          id: `const:${c.id}`,
          scope: "const",
          score: toks.length ? (exactVal ? 130 : nameHit ? 75 : 30) : 3,
          hash: `#constants/${encodeURIComponent(c.id)}`,
          badge: "CONST",
          title: `${c.name} = ${c.value}`,
          sub: `${c.group}${c.ref_addr ? ` · ${c.ref_addr}` : ""}`,
        });
      }
    }

    for (const s of db.spec.schemas || []) {
      const props = Object.keys(s.schema?.properties || {}).join(" ");
      const hay = normalizeSearchText(
        `${s.id} ${s.name} ${s.rust_path} ${s.description} ${props}`
      );
      if (matchesAllTokens(hay, toks)) {
        const nameHit =
          normQuery &&
          (s.name.toLowerCase().includes(normQuery) ||
            s.id.toLowerCase().includes(normQuery));
        allHits.push({
          id: `schema:${s.id}`,
          scope: "const",
          score: toks.length ? (nameHit ? 90 : 30) : 3,
          hash: `#schemas/${encodeURIComponent(s.id)}`,
          badge: "SCHEMA",
          title: s.name,
          sub: (s.description || s.rust_path).replace(/`/g, ""),
        });
      }
    }

    for (const p of db.spec.profiles) {
      const hay = normalizeSearchText(
        `${p.id} ${p.name} ${p.host} ${p.signing_scheme} ${p.auto_query_params.join(" ")} ${p.description}`
      );
      if (matchesAllTokens(hay, toks)) {
        const nameHit =
          normQuery &&
          (p.id.toLowerCase().includes(normQuery) ||
            p.name.toLowerCase().includes(normQuery));
        allHits.push({
          id: `prof:${p.id}`,
          scope: "profile",
          score: toks.length ? (nameHit ? 82 : 28) : 3,
          hash: `#profiles/${encodeURIComponent(p.id)}`,
          badge: "PROFILE",
          title: `${p.id} - ${p.name}`,
          sub: `${p.host} · ${p.signing_scheme}`,
        });
      }
    }

    for (const e of db.spec.encodings) {
      const hay = normalizeSearchText(
        `${e.id} ${e.name} ${e.rust_type} ${e.rule}`
      );
      if (matchesAllTokens(hay, toks)) {
        const nameHit =
          normQuery &&
          (e.id.toLowerCase().includes(normQuery) ||
            e.rust_type.toLowerCase().includes(normQuery));
        allHits.push({
          id: `enc:${e.id}`,
          scope: "profile",
          score: toks.length ? (nameHit ? 70 : 24) : 2,
          hash: `#encodings/${encodeURIComponent(e.id)}`,
          badge: "ENCODING",
          title: `${e.id} (${e.rust_type})`,
          sub: e.name,
        });
      }
    }

    for (const w of db.spec.workflows) {
      const hay = normalizeSearchText(
        `${w.id} ${w.name} ${w.summary} ${w.steps.map((s) => `${s.title} ${s.detail}`).join(" ")}`
      );
      if (matchesAllTokens(hay, toks)) {
        const nameHit = normQuery && w.name.toLowerCase().includes(normQuery);
        allHits.push({
          id: `wf:${w.id}`,
          scope: "workflow",
          score: toks.length ? (nameHit ? 78 : 26) : 4,
          hash: `#workflows/${encodeURIComponent(w.id)}`,
          badge: "WORKFLOW",
          title: w.name,
          sub: w.summary.replace(/`/g, ""),
        });
      }
    }

    for (const ep of db.spec.endpoints) {
      const hay = db.epGlobalSearch.get(ep.id) || "";
      if (matchesAllTokens(hay, toks)) {
        const exactPath =
          normQuery &&
          (ep.path.toLowerCase() === normQuery ||
            ep.id.toLowerCase() === normQuery ||
            ep.name.toLowerCase() === normQuery);
        const nameHit =
          normQuery &&
          (ep.name.toLowerCase().includes(normQuery) ||
            ep.id.toLowerCase().includes(normQuery));
        const pathHit = normQuery && ep.path.toLowerCase().includes(normQuery);
        const displayPath = getDisplayPath(ep);
        const cat = db.catByRaw.get(ep.category);
        allHits.push({
          id: `ep:${ep.id}`,
          scope: "endpoint",
          score:
            (ep.status === "typed" ? 18 : 0) +
            (exactPath ? 120 : 0) +
            (nameHit ? 65 : 0) +
            (pathHit ? 40 : 0),
          hash: `#endpoint/${encodeURIComponent(ep.id)}`,
          method: ep.method,
          title:
            ep.status === "typed" && ep.name !== ep.path
              ? `${ep.name} - ${displayPath}`
              : displayPath,
          sub:
            ep.status === "typed"
              ? `${cat ? cat.shortLabel : ep.id} · ${cleanEndpointSummary(ep.summary, ep.path).replace(/`/g, "")}`
              : cat
                ? cat.fullLabel
                : ep.category,
        });
      }
    }

    allHits.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title));

    const cnt: Record<string, number> = { all: allHits.length };
    for (const h of allHits) cnt[h.scope] = (cnt[h.scope] || 0) + 1;

    const filtered =
      scope === "all" ? allHits : allHits.filter((h) => h.scope === scope);
    return {
      scopedHits: filtered.slice(0, 60),
      counts: cnt,
      tokens: toks,
    };
  }, [db, query, scope]);

  const visibleScopes = useMemo(() => {
    if (!query.trim()) return SCOPES;
    return SCOPES.filter(
      (s) => s.id === "all" || s.id === scope || (counts[s.id] || 0) > 0
    );
  }, [query, scope, counts]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Tab") {
      e.preventDefault();
      const idx = visibleScopes.findIndex((s) => s.id === scope);
      const next =
        (idx + (e.shiftKey ? -1 : 1) + visibleScopes.length) %
        visibleScopes.length;
      setScope(visibleScopes[next].id);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        aria-label="Search documentation"
        onKeyDown={handleKeyDown}
        className="p-0"
      >
        <Command shouldFilter={false} loop className="flex max-h-[76vh] flex-col">
          <div className="flex items-center gap-2.5 border-b border-border px-3.5 py-2.5">
            <Search className="size-4 shrink-0 text-muted-foreground" />
            <Command.Input
              value={query}
              onValueChange={setQuery}
              placeholder="Search endpoints, parameters, tokens, constants..."
              autoFocus
              className="flex-1 bg-transparent text-sm text-foreground placeholder:text-muted-foreground outline-none"
            />
            {query ? (
              <button
                type="button"
                onClick={() => setQuery("")}
                aria-label="Clear search"
                className="inline-flex size-6 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer"
              >
                <X className="size-3.5" />
              </button>
            ) : null}
            <kbd className="rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground">
              ESC
            </kbd>
          </div>

          <div className="flex flex-wrap items-center gap-1 border-b border-border bg-muted/40 px-3 py-2">
            {visibleScopes.map((s) => (
              <button
                key={s.id}
                type="button"
                onClick={() => setScope(s.id)}
                className={cn(
                  "inline-flex shrink-0 items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium transition-colors cursor-pointer",
                  scope === s.id
                    ? "border-foreground/20 bg-background text-foreground shadow-xs"
                    : "border-transparent text-muted-foreground hover:text-foreground"
                )}
              >
                <span>{s.label}</span>
                <span className="font-mono text-[10px] opacity-70 tabular-nums">
                  {counts[s.id] || 0}
                </span>
              </button>
            ))}
          </div>

          <Command.List className="min-h-0 flex-1 overflow-y-auto p-1.5">
            {scopedHits.length === 0 ? (
              <div className="py-10 text-center text-sm text-muted-foreground">
                No matches found{scope !== "all" ? ` in ${scope}` : ""}.
                {scope !== "all" ? (
                  <div className="mt-2">
                    <button
                      type="button"
                      onClick={() => setScope("all")}
                      className="text-xs font-medium text-foreground underline underline-offset-4 cursor-pointer"
                    >
                      Search all scopes
                    </button>
                  </div>
                ) : null}
              </div>
            ) : (
              scopedHits.map((hit) => (
                <Command.Item
                  key={hit.id}
                  value={hit.id}
                  onSelect={() => {
                    onOpenChange(false);
                    onNavigate(hit.hash);
                  }}
                  className="flex items-center justify-between gap-3 rounded-md px-3 py-2 text-sm cursor-pointer aria-selected:bg-accent aria-selected:text-accent-foreground"
                >
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-mono text-[12.5px] font-medium text-foreground">
                      <HighlightText text={hit.title} tokens={tokens} />
                    </div>
                    <div className="mt-0.5 truncate text-xs text-muted-foreground">
                      <HighlightText text={hit.sub} tokens={tokens} />
                    </div>
                  </div>
                  {hit.method ? (
                    <MethodBadge method={hit.method} className="shrink-0" />
                  ) : (
                    <Badge tone="neutral" className="shrink-0 text-[10px]">
                      {hit.badge}
                    </Badge>
                  )}
                </Command.Item>
              ))
            )}
          </Command.List>

          <div className="flex items-center justify-between border-t border-border bg-muted/40 px-3.5 py-2 text-[11px] text-muted-foreground">
            <div className="flex items-center gap-2">
              <span>
                <kbd className="rounded border border-border bg-background px-1 font-mono text-[10px]">
                  ↑↓
                </kbd>{" "}
                navigate
              </span>
              <span>
                <kbd className="rounded border border-border bg-background px-1 font-mono text-[10px]">
                  ↵
                </kbd>{" "}
                open
              </span>
              <span>
                <kbd className="rounded border border-border bg-background px-1 font-mono text-[10px]">
                  Tab
                </kbd>{" "}
                scope
              </span>
            </div>
            <span className="font-mono tabular-nums">
              {counts[scope] || 0} matches
            </span>
          </div>
        </Command>
      </DialogContent>
    </Dialog>
  );
}
