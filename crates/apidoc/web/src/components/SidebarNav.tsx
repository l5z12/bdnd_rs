import { useEffect, useRef, useState } from "react";
import {
  BookOpen,
  Braces,
  CheckCircle2,
  ChevronRight,
  Code2,
  GitBranch,
  Globe,
  Hash,
  KeyRound,
  Layers,
  Link2,
  Lock,
  Rocket,
} from "lucide-react";
import type { CategoryGroup, EndpointSpec, ParsedRoute } from "@/types/spec";
import { getDisplayPath, getResourcePrefix, type IndexedSpec } from "@/lib/spec";
import { cn } from "@/lib/utils";

function methodDotColor(method: string): string {
  const up = method.toUpperCase();
  if (up.includes("/")) return "bg-violet-500";
  if (up.startsWith("POST")) return "bg-blue-500";
  if (up.startsWith("GET")) return "bg-emerald-500";
  return "bg-zinc-400";
}

function EndpointTreeRow({
  ep,
  active,
  onNavigate,
}: {
  ep: EndpointSpec;
  active: boolean;
  onNavigate: () => void;
}) {
  return (
    <a
      href={`#endpoint/${encodeURIComponent(ep.id)}`}
      data-nav-active={active ? "true" : undefined}
      onClick={onNavigate}
      title={`${ep.method} ${getDisplayPath(ep)}`}
      className={cn(
        "flex items-center gap-2 rounded-md px-2 py-1 text-[12.5px] transition-colors outline-none focus-visible:ring-1 focus-visible:ring-ring",
        active
          ? "bg-accent font-medium text-foreground"
          : "text-muted-foreground hover:bg-accent/50 hover:text-foreground"
      )}
    >
      <span
        className={cn(
          "size-1.5 shrink-0 rounded-full",
          methodDotColor(ep.method)
        )}
      />
      <span className="truncate">{ep.status === "typed" ? ep.name : getDisplayPath(ep)}</span>
    </a>
  );
}

function CategoryTreeItem({
  cat,
  route,
  activeCatSlug,
  showTypedStatus,
  onNavigate,
}: {
  cat: CategoryGroup;
  route: ParsedRoute;
  activeCatSlug: string;
  showTypedStatus: boolean;
  onNavigate: () => void;
}) {
  const isCatActive = route.kind === "category" && route.arg === cat.slug;
  const isContainingActive = activeCatSlug === cat.slug;
  const [expanded, setExpanded] = useState(isContainingActive);

  useEffect(() => {
    if (isContainingActive) setExpanded(true);
  }, [isContainingActive]);

  const typedEndpoints = cat.endpoints.filter((e) => e.status === "typed");
  const activeCatalogEp =
    route.kind === "endpoint" && isContainingActive
      ? cat.endpoints.find((e) => e.id === route.arg && e.status !== "typed")
      : undefined;
  const hasTree = typedEndpoints.length > 0 || Boolean(activeCatalogEp);

  // Group large categories (>15 endpoints) by resource path prefix
  const shouldGroup = typedEndpoints.length > 15;
  const prefixGroups = shouldGroup
    ? Array.from(
        typedEndpoints.reduce((map, ep) => {
          const prefix = getResourcePrefix(ep);
          const list = map.get(prefix) ?? [];
          list.push(ep);
          map.set(prefix, list);
          return map;
        }, new Map<string, EndpointSpec[]>())
      ).sort((a, b) => a[0].localeCompare(b[0]))
    : [];

  return (
    <div>
      <div
        className={cn(
          "group flex items-center gap-1 rounded-md px-1.5 py-1 text-[13px] transition-colors",
          isCatActive || (isContainingActive && !hasTree)
            ? "bg-accent font-medium text-foreground"
            : isContainingActive
              ? "font-medium text-foreground"
              : "text-muted-foreground hover:bg-accent/60 hover:text-foreground"
        )}
      >
        {hasTree ? (
          <button
            type="button"
            onClick={() => setExpanded((v) => !v)}
            aria-label={`Toggle ${cat.shortLabel} endpoints`}
            aria-expanded={expanded}
            className="inline-flex size-5 shrink-0 items-center justify-center rounded hover:bg-accent text-muted-foreground cursor-pointer"
          >
            <ChevronRight
              className={cn(
                "size-3.5 transition-transform",
                expanded && "rotate-90"
              )}
            />
          </button>
        ) : (
          <span className="w-5 shrink-0" />
        )}

        <a
          href={`#category/${cat.slug}`}
          data-nav-active={
            isCatActive || (isContainingActive && !hasTree) ? "true" : undefined
          }
          onClick={onNavigate}
          title={
            showTypedStatus
              ? `${cat.fullLabel} (${cat.typedCount} typed / ${cat.endpoints.length} total)`
              : `${cat.fullLabel} (${cat.endpoints.length} endpoints)`
          }
          className="flex min-w-0 flex-1 items-center justify-between gap-2 py-0.5 outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          <span className="truncate">{cat.shortLabel}</span>
          <span
            className={cn(
              "shrink-0 font-mono text-[11px] tabular-nums",
              showTypedStatus && cat.typedCount > 0
                ? "text-emerald-600 dark:text-emerald-400"
                : "text-muted-foreground/70"
            )}
          >
            {showTypedStatus && cat.typedCount > 0
              ? `${cat.typedCount}/${cat.endpoints.length}`
              : cat.endpoints.length}
          </span>
        </a>
      </div>

      {hasTree && expanded ? (
        <div className="ml-3.5 mt-0.5 space-y-0.5 border-l border-border pl-2.5 pb-1">
          {shouldGroup
            ? prefixGroups.map(([prefix, list]) => (
                <div key={prefix} className="pt-1 first:pt-0">
                  <div className="px-2 pb-0.5 font-mono text-[10.5px] font-medium text-muted-foreground/75 truncate">
                    {prefix}
                  </div>
                  <div className="space-y-0.5">
                    {list.map((ep) => (
                      <EndpointTreeRow
                        key={ep.id}
                        ep={ep}
                        active={route.kind === "endpoint" && route.arg === ep.id}
                        onNavigate={onNavigate}
                      />
                    ))}
                  </div>
                </div>
              ))
            : typedEndpoints.map((ep) => (
                <EndpointTreeRow
                  key={ep.id}
                  ep={ep}
                  active={route.kind === "endpoint" && route.arg === ep.id}
                  onNavigate={onNavigate}
                />
              ))}
          {activeCatalogEp ? (
            <EndpointTreeRow
              ep={activeCatalogEp}
              active
              onNavigate={onNavigate}
            />
          ) : null}
          {cat.endpoints.length > typedEndpoints.length ? (
            <a
              href={`#category/${cat.slug}`}
              onClick={onNavigate}
              className="block rounded-md px-2 py-1 text-[11.5px] text-muted-foreground/80 hover:text-foreground"
            >
              +{cat.endpoints.length - typedEndpoints.length} cataloged →
            </a>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

export function SidebarNav({
  db,
  route,
  onNavigate,
}: {
  db: IndexedSpec;
  route: ParsedRoute;
  onNavigate: () => void;
}) {
  const activeCatSlug =
    route.kind === "endpoint"
      ? db.catByRaw.get(db.epById.get(route.arg)?.category || "")?.slug || ""
      : route.kind === "category"
        ? route.arg
        : "";

  const coreCats = db.categories.filter((c) => c.group === "core");
  const extraCats = db.categories.filter((c) => c.group !== "core");
  const activeInExtra = extraCats.some((c) => c.slug === activeCatSlug);

  const [extraOpen, setExtraOpen] = useState(() => {
    if (activeInExtra) return true;
    return localStorage.getItem("apidoc_extra_collapsed") !== "1";
  });

  const navRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (activeInExtra) setExtraOpen(true);
  }, [activeInExtra]);

  useEffect(() => {
    const activeEl = navRef.current?.querySelector('[data-nav-active="true"]');
    activeEl?.scrollIntoView({ block: "nearest" });
  }, [route.kind, route.arg]);

  const toggleExtra = () => {
    setExtraOpen((prev) => {
      const next = !prev;
      localStorage.setItem("apidoc_extra_collapsed", next ? "0" : "1");
      return next;
    });
  };

  const renderLinks = (
    items: readonly {
      kind: string;
      label: string;
      icon: React.ComponentType<{ className?: string }>;
      count: number | null;
    }[]
  ) => (
    <div className="space-y-0.5">
      {items.map((item) => {
        const Icon = item.icon;
        const active = route.kind === item.kind;
        return (
          <a
            key={item.kind}
            href={`#${item.kind}`}
            onClick={onNavigate}
            className={cn(
              "flex items-center justify-between gap-2 rounded-md px-2 py-1.5 text-[13px] transition-colors",
              active
                ? "bg-accent font-medium text-foreground"
                : "text-muted-foreground hover:bg-accent/60 hover:text-foreground"
            )}
          >
            <span className="flex min-w-0 items-center gap-2">
              <Icon className="size-3.5 shrink-0 opacity-75" />
              <span className="truncate">{item.label}</span>
            </span>
            {item.count !== null ? (
              <span className="font-mono text-[11px] text-muted-foreground/80 tabular-nums">
                {item.count}
              </span>
            ) : null}
          </a>
        );
      })}
    </div>
  );

  const startLinks = [
    { kind: "overview", label: "Overview", icon: BookOpen, count: null },
    { kind: "quickstart", label: "Quickstart", icon: Rocket, count: null },
    {
      kind: "workflows",
      label: "Workflows",
      icon: GitBranch,
      count: db.spec.workflows.length,
    },
  ] as const;

  const protocolLinks = [
    {
      kind: "tokens",
      label: "Tokens & Auth",
      icon: KeyRound,
      count: db.spec.tokens.length,
    },
    {
      kind: "profiles",
      label: "Transport Profiles",
      icon: Globe,
      count: db.spec.profiles.length,
    },
    {
      kind: "algorithms",
      label: window.APIDOC_CALCULATOR ? "Crypto & Calculator" : "Algorithms",
      icon: Lock,
      count: db.spec.algorithms.length,
    },
  ] as const;

  const referenceLinks = [
    {
      kind: "constants",
      label: "Constants & Enums",
      icon: Hash,
      count: db.spec.constants.length,
    },
    ...(db.spec.schemas?.length
      ? [
          {
            kind: "schemas",
            label: "Request Schemas",
            icon: Braces,
            count: db.spec.schemas.length,
          },
        ]
      : []),
    {
      kind: "encodings",
      label: "Wire Encodings",
      icon: Code2,
      count: db.spec.encodings.length,
    },
    ...(db.sharedVars.length
      ? [
          {
            kind: "variables",
            label: "Shared Variables",
            icon: Link2,
            count: db.sharedVars.filter((v) => v.hasFlow).length,
          },
        ]
      : []),
  ] as const;

  return (
    <nav ref={navRef} className="flex flex-col gap-5 p-3 pb-10" aria-label="Documentation">
      <div>
        <div className="mb-1 px-2 text-[11px] font-semibold tracking-wider text-muted-foreground/80 uppercase">
          Start Here
        </div>
        {renderLinks(startLinks)}
      </div>

      <div>
        <div className="mb-1 px-2 text-[11px] font-semibold tracking-wider text-muted-foreground/80 uppercase">
          Protocol
        </div>
        {renderLinks(protocolLinks)}
      </div>

      <div>
        <div className="mb-1 px-2 text-[11px] font-semibold tracking-wider text-muted-foreground/80 uppercase">
          Endpoints
        </div>
        <div className="space-y-0.5">
          <a
            href="#endpoints"
            onClick={onNavigate}
            className={cn(
              "flex items-center justify-between gap-2 rounded-md px-2 py-1.5 text-[13px] transition-colors",
              route.kind === "endpoints"
                ? "bg-accent font-medium text-foreground"
                : "text-muted-foreground hover:bg-accent/60 hover:text-foreground"
            )}
          >
            <span className="flex min-w-0 items-center gap-2">
              <Layers className="size-3.5 shrink-0 opacity-75" />
              <span className="truncate">All Endpoints</span>
            </span>
            <span className="font-mono text-[11px] text-muted-foreground/80 tabular-nums">
              {db.spec.endpoints.length}
            </span>
          </a>
          {db.showTypedStatus ? (
            <a
              href="#typed"
              onClick={onNavigate}
              className={cn(
                "flex items-center justify-between gap-2 rounded-md px-2 py-1.5 text-[13px] transition-colors",
                route.kind === "typed"
                  ? "bg-accent font-medium text-foreground"
                  : "text-muted-foreground hover:bg-accent/60 hover:text-foreground"
              )}
            >
              <span className="flex min-w-0 items-center gap-2">
                <CheckCircle2 className="size-3.5 shrink-0 text-emerald-600 dark:text-emerald-400" />
                <span className="truncate">Typed in Rust</span>
              </span>
              <span className="font-mono text-[11px] text-emerald-600 dark:text-emerald-400 tabular-nums">
                {db.typedCount}
              </span>
            </a>
          ) : null}

          <div className="pt-1.5 space-y-0.5">
            {coreCats.map((cat) => (
              <CategoryTreeItem
                key={cat.slug}
                cat={cat}
                route={route}
                activeCatSlug={activeCatSlug}
                showTypedStatus={db.showTypedStatus}
                onNavigate={onNavigate}
              />
            ))}
          </div>
        </div>
      </div>

      {extraCats.length > 0 ? (
        <div>
          <button
            type="button"
            onClick={toggleExtra}
            aria-expanded={extraOpen}
            className="mb-1 flex w-full items-center justify-between rounded-md px-2 py-1 text-[11px] font-semibold tracking-wider text-muted-foreground/80 uppercase hover:text-foreground cursor-pointer"
          >
            <span>Extended &amp; Enterprise</span>
            <ChevronRight
              className={cn(
                "size-3.5 transition-transform",
                extraOpen && "rotate-90"
              )}
            />
          </button>
          {extraOpen ? (
            <div className="space-y-0.5">
              {extraCats.map((cat) => (
                <CategoryTreeItem
                  key={cat.slug}
                  cat={cat}
                  route={route}
                  activeCatSlug={activeCatSlug}
                  showTypedStatus={db.showTypedStatus}
                  onNavigate={onNavigate}
                />
              ))}
            </div>
          ) : null}
        </div>
      ) : null}

      <div>
        <div className="mb-1 px-2 text-[11px] font-semibold tracking-wider text-muted-foreground/80 uppercase">
          Reference
        </div>
        {renderLinks(referenceLinks)}
      </div>
    </nav>
  );
}
