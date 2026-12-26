import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Download, ExternalLink, Menu, Moon, Search, Sun } from "lucide-react";
import type { ProtocolSpec } from "@/types/spec";
import { buildIndex, parseHashRoute } from "@/lib/spec";
import { Button } from "@/components/ui/primitives";
import { ScrollArea, Sheet } from "@/components/ui/radix";
import { SidebarNav } from "@/components/SidebarNav";
import { CommandPalette } from "@/components/CommandPalette";
import { SiteWarnings } from "@/components/SiteWarnings";
import { OverviewPage } from "@/pages/OverviewPage";
import { QuickstartPage } from "@/pages/QuickstartPage";
import { EndpointsPage } from "@/pages/EndpointsPage";
import { EndpointDetailPage } from "@/pages/EndpointDetailPage";
import { VariablesPage } from "@/pages/VariablesPage";
import {
  AlgorithmsPage,
  ConstantsPage,
  EncodingsPage,
  ProfilesPage,
  SchemasPage,
  TokensPage,
  WorkflowsPage,
} from "@/pages/ReferencePages";

function isTypingTarget(el: Element | null): boolean {
  if (!el) return false;
  const tag = el.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    (el as HTMLElement).isContentEditable
  );
}

const SPA_ROUTE_KINDS = new Set([
  "overview",
  "quickstart",
  "profiles",
  "tokens",
  "variables",
  "constants",
  "encodings",
  "schemas",
  "algorithms",
  "workflows",
  "endpoints",
  "typed",
  "category",
  "endpoint",
]);

function routeFromLocation(siteRootUrl: string, fallbackRoute: string): string {
  const hash = window.location.hash || "";
  if (hash.startsWith("#")) {
    const raw = hash.slice(1);
    const kind = raw.split("/")[0];
    if (SPA_ROUTE_KINDS.has(kind)) {
      return hash;
    }
  }

  if (window.location.protocol !== "file:") {
    try {
      const rootPath = new URL(siteRootUrl).pathname.replace(/\/?$/, "/");
      const pathname = window.location.pathname;
      if (pathname.startsWith(rootPath)) {
        let rel = pathname.slice(rootPath.length);
        rel = rel.replace(/(?:^|\/)index\.html$/, "").replace(/^\/+|\/+$/g, "");
        if (!rel) {
          return "#overview";
        }
        const firstSeg = rel.split("/")[0];
        if (SPA_ROUTE_KINDS.has(firstSeg)) {
          if (hash.startsWith(`#item-${firstSeg}-`)) {
            const id = hash.slice(`#item-${firstSeg}-`.length);
            return `#${firstSeg}/${id}`;
          }
          return `#${rel}`;
        }
      }
    } catch {
      // fall through to static route
    }
  }

  const fb = (fallbackRoute || "overview").replace(/^#/, "");
  const fbKind = fb.split("/")[0];
  if (hash.startsWith(`#item-${fbKind}-`)) {
    const id = hash.slice(`#item-${fbKind}-`.length);
    return `#${fbKind}/${id}`;
  }
  return `#${fb}`;
}

function urlForHashRoute(hash: string, siteRootUrl: string): string {
  const route = parseHashRoute(hash);
  let rel = "";
  let anchor = "";
  if (route.kind === "overview") {
    rel = "";
  } else if (
    route.kind === "quickstart" ||
    route.kind === "endpoints" ||
    route.kind === "typed"
  ) {
    rel = `${route.kind}/`;
  } else if (
    route.kind === "profiles" ||
    route.kind === "tokens" ||
    route.kind === "constants" ||
    route.kind === "encodings" ||
    route.kind === "schemas" ||
    route.kind === "algorithms" ||
    route.kind === "workflows"
  ) {
    rel = `${route.kind}/`;
    if (route.arg) {
      anchor = `#item-${route.kind}-${encodeURIComponent(route.arg)}`;
    }
  } else if (route.kind === "variables") {
    rel = route.arg
      ? `variables/${encodeURIComponent(route.arg)}/`
      : "variables/";
  } else if (route.kind === "category") {
    rel = route.arg
      ? `category/${encodeURIComponent(route.arg)}/`
      : "endpoints/";
  } else if (route.kind === "endpoint") {
    rel = route.arg
      ? `endpoint/${encodeURIComponent(route.arg)}/`
      : "endpoints/";
  }
  try {
    const resolved = new URL(rel, siteRootUrl);
    return `${resolved.pathname}${anchor}`;
  } catch {
    return hash;
  }
}

export function App({
  spec,
  siteRootUrl,
  initialRoute,
}: {
  spec: ProtocolSpec;
  siteRootUrl?: string;
  initialRoute?: string;
}) {
  const effectiveRoot = siteRootUrl || new URL("/", window.location.href).href;
  const fallback = initialRoute || "overview";
  const db = useMemo(() => buildIndex(spec), [spec]);
  const [hash, setHash] = useState(() =>
    routeFromLocation(effectiveRoot, fallback)
  );
  const [searchOpen, setSearchOpen] = useState(false);
  const [mobileNavOpen, setMobileNavOpen] = useState(false);
  const [pendingProfile, setPendingProfile] = useState<string | null>(null);
  const [theme, setTheme] = useState<"light" | "dark">(() =>
    document.documentElement.classList.contains("dark")
      ? "dark"
      : document.documentElement.getAttribute("data-theme") === "light"
        ? "light"
        : window.matchMedia("(prefers-color-scheme: dark)").matches
          ? "dark"
          : "light"
  );
  const mainRef = useRef<HTMLDivElement>(null);

  const route = useMemo(() => parseHashRoute(hash), [hash]);

  const openapiHref = useMemo(() => {
    try {
      return new URL("openapi.json", effectiveRoot).pathname;
    } catch {
      return "openapi.json";
    }
  }, [effectiveRoot]);

  const logoHref = useMemo(() => {
    if (!spec.logo) return null;
    try {
      return new URL(spec.logo, effectiveRoot).href;
    } catch {
      return spec.logo;
    }
  }, [spec.logo, effectiveRoot]);

  const repoInfo = useMemo(() => {
    const raw = spec.repository?.trim();
    if (!raw || !/^https?:\/\//i.test(raw)) return null;
    try {
      const u = new URL(raw);
      const host = u.hostname.toLowerCase();
      const isGitHub = host === "github.com" || host.endsWith(".github.com");
      return {
        href: u.href,
        isGitHub,
        label: isGitHub ? "View on GitHub" : "View repository",
      };
    } catch {
      return null;
    }
  }, [spec.repository]);

  useEffect(() => {
    const sync = () => {
      setHash(routeFromLocation(effectiveRoot, fallback));
      setMobileNavOpen(false);
    };
    window.addEventListener("popstate", sync);
    window.addEventListener("hashchange", sync);
    return () => {
      window.removeEventListener("popstate", sync);
      window.removeEventListener("hashchange", sync);
    };
  }, [effectiveRoot, fallback]);

  // Keep document.title synchronized with active route
  useEffect(() => {
    let label = "";
    if (route.kind === "quickstart") label = "Quickstart";
    else if (route.kind === "profiles") label = "Transport Profiles";
    else if (route.kind === "tokens") label = "Tokens & Auth DAG";
    else if (route.kind === "variables")
      label = route.arg ? `${route.arg} - Shared Variables` : "Shared Variables";
    else if (route.kind === "constants") label = "Constants & Enums";
    else if (route.kind === "encodings") label = "Wire Encodings";
    else if (route.kind === "schemas") label = "Schemas";
    else if (route.kind === "algorithms") label = "Algorithms";
    else if (route.kind === "workflows") label = "Workflows";
    else if (route.kind === "endpoints") label = "All Endpoints";
    else if (route.kind === "typed") label = "Typed in Rust";
    else if (route.kind === "category")
      label =
        (db.catBySlug.get(route.arg)?.fullLabel || "Category").replace(
          /`/g,
          ""
        );
    else if (route.kind === "endpoint") {
      const ep = db.epById.get(route.arg);
      label = ep ? `${ep.name} (${ep.method} ${ep.path})` : route.arg;
    }
    document.title = label ? `${label} - ${spec.title}` : spec.title;
  }, [route, db, spec.title]);

  // Scroll to deep-linked item or top of main pane on route change
  useEffect(() => {
    const deepKinds = new Set([
      "profiles",
      "tokens",
      "constants",
      "encodings",
      "schemas",
      "algorithms",
      "workflows",
    ]);
    if (route.arg && deepKinds.has(route.kind)) {
      const id = `item-${route.kind}-${route.arg}`;
      requestAnimationFrame(() => {
        const target = document.getElementById(id);
        if (target) {
          target.scrollIntoView({ behavior: "smooth", block: "center" });
          target.classList.add("apidoc-flash");
          window.setTimeout(() => target.classList.remove("apidoc-flash"), 1600);
        }
      });
      return;
    }
    if (mainRef.current) mainRef.current.scrollTop = 0;
  }, [route.kind, route.arg]);

  // Global keyboard shortcuts (Ctrl/Cmd+K and '/')
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((prev) => !prev);
      } else if (e.key === "/" && !isTypingTarget(document.activeElement)) {
        e.preventDefault();
        setSearchOpen(true);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Sync system theme if user hasn't explicitly chosen
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = (e: MediaQueryListEvent) => {
      if (!localStorage.getItem("apidoc_theme")) {
        const next = e.matches ? "dark" : "light";
        document.documentElement.classList.toggle("dark", next === "dark");
        document.documentElement.setAttribute("data-theme", next);
        setTheme(next);
      }
    };
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, []);

  const toggleTheme = () => {
    const next = theme === "dark" ? "light" : "dark";
    document.documentElement.classList.toggle("dark", next === "dark");
    document.documentElement.setAttribute("data-theme", next);
    localStorage.setItem("apidoc_theme", next);
    setTheme(next);
  };

  const navigate = useCallback(
    (nextHash: string) => {
      setMobileNavOpen(false);
      if (window.location.protocol !== "file:") {
        const targetUrl = urlForHashRoute(nextHash, effectiveRoot);
        if (
          `${window.location.pathname}${window.location.hash}` !== targetUrl
        ) {
          window.history.pushState({ hash: nextHash }, "", targetUrl);
        }
        setHash(nextHash);
        return;
      }
      if (window.location.hash === nextHash) {
        setHash(nextHash);
      } else {
        window.location.hash = nextHash;
      }
    },
    [effectiveRoot]
  );

  const handleRootClick = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (
        e.defaultPrevented ||
        e.button !== 0 ||
        e.metaKey ||
        e.ctrlKey ||
        e.shiftKey ||
        e.altKey
      ) {
        return;
      }
      const anchor = (e.target as HTMLElement | null)?.closest("a[href]");
      if (!anchor) return;
      if (anchor.hasAttribute("download") || anchor.getAttribute("target")) {
        return;
      }
      const href = anchor.getAttribute("href");
      if (!href || !href.startsWith("#") || href.startsWith("#item-")) return;
      const kind = href.slice(1).split("/")[0];
      if (!SPA_ROUTE_KINDS.has(kind)) return;
      e.preventDefault();
      navigate(href);
    },
    [navigate]
  );

  const browseProfile = useCallback(
    (profileId: string) => {
      setPendingProfile(profileId);
      navigate("#endpoints");
    },
    [navigate]
  );

  const clearPendingProfile = useCallback(() => setPendingProfile(null), []);

  const exportSpec = () => {
    const blob = new Blob([JSON.stringify(spec, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${(db.brand || "apidoc").replace(/[^a-z0-9_-]+/gi, "_")}-spec.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  };

  const isMac = /Mac|iPhone|iPad/i.test(
    navigator.platform || navigator.userAgent || ""
  );

  let pageContent: React.ReactNode;
  if (route.kind === "quickstart") {
    pageContent = <QuickstartPage db={db} />;
  } else if (route.kind === "profiles") {
    pageContent = <ProfilesPage db={db} onBrowseProfile={browseProfile} />;
  } else if (route.kind === "tokens") {
    pageContent = <TokensPage db={db} />;
  } else if (route.kind === "variables") {
    pageContent = <VariablesPage db={db} selectedVarId={route.arg} />;
  } else if (route.kind === "constants") {
    pageContent = <ConstantsPage db={db} />;
  } else if (route.kind === "encodings") {
    pageContent = <EncodingsPage db={db} />;
  } else if (route.kind === "schemas") {
    pageContent = <SchemasPage db={db} />;
  } else if (route.kind === "algorithms") {
    pageContent = <AlgorithmsPage db={db} />;
  } else if (route.kind === "workflows") {
    pageContent = <WorkflowsPage db={db} />;
  } else if (route.kind === "endpoints") {
    pageContent = (
      <EndpointsPage
        db={db}
        title="All Endpoints"
        description="Browse and filter every documented HTTP endpoint across all transport profiles and categories."
        sourceList={db.spec.endpoints}
        scopeKey="all"
        showCategoryCol
        initialProfile={pendingProfile}
        onClearInitialProfile={clearPendingProfile}
      />
    );
  } else if (route.kind === "typed") {
    if (!db.showTypedStatus) {
      pageContent = (
        <EndpointsPage
          db={db}
          title="All Endpoints"
          description="Browse and filter every documented HTTP endpoint across all transport profiles and categories."
          sourceList={db.spec.endpoints}
          scopeKey="all"
          showCategoryCol
          initialProfile={pendingProfile}
          onClearInitialProfile={clearPendingProfile}
        />
      );
    } else {
      pageContent = (
        <EndpointsPage
          db={db}
          title={`Typed in Rust (${db.crateLabel})`}
          description={`Endpoints with strongly typed request and response structs in \`${db.crateLabel}\`.`}
          sourceList={db.spec.endpoints.filter((e) => e.status === "typed")}
          scopeKey="typed"
          showCategoryCol
          initialProfile={pendingProfile}
          onClearInitialProfile={clearPendingProfile}
        />
      );
    }
  } else if (route.kind === "category") {
    const cat = db.catBySlug.get(route.arg);
    pageContent = cat ? (
      <EndpointsPage
        db={db}
        title={cat.fullLabel}
        description={cat.description}
        sourceList={cat.endpoints}
        scopeKey={`cat:${cat.slug}`}
        showCategoryCol={false}
        initialProfile={pendingProfile}
        onClearInitialProfile={clearPendingProfile}
      />
    ) : (
      <OverviewPage db={db} onOpenSearch={() => setSearchOpen(true)} />
    );
  } else if (route.kind === "endpoint") {
    pageContent = (
      <EndpointDetailPage key={route.arg} db={db} endpointId={route.arg} />
    );
  } else {
    pageContent = (
      <OverviewPage db={db} onOpenSearch={() => setSearchOpen(true)} />
    );
  }

  return (
    <div
      className="flex h-full flex-col bg-background text-foreground"
      onClick={handleRootClick}
    >
      {/* Header */}
      <header className="sticky top-0 z-30 flex h-13 shrink-0 items-center justify-between gap-4 border-b border-border bg-background/90 px-4 backdrop-blur-md">
        <div className="flex min-w-0 items-center gap-2.5">
          <Button
            variant="ghost"
            size="icon"
            className="md:hidden"
            onClick={() => setMobileNavOpen(true)}
            aria-label="Open navigation"
          >
            <Menu className="size-4" />
          </Button>
          <a
            href="#overview"
            className="flex items-center gap-2 font-mono text-sm font-semibold tracking-tight text-foreground"
          >
            {logoHref ? (
              <img
                src={logoHref}
                alt=""
                width={24}
                height={24}
                className="size-6 shrink-0 rounded-md"
              />
            ) : (
              <span className="inline-flex size-6 items-center justify-center rounded-md bg-primary text-[11px] font-bold text-primary-foreground">
                {db.brand.slice(0, 2)}
              </span>
            )}
            <span className="truncate">{db.brand}</span>
          </a>
          {spec.client_version ? (
            <span className="hidden rounded-full border border-border bg-muted/60 px-2 py-0.5 font-mono text-[11px] text-muted-foreground sm:inline-block">
              v{spec.client_version}
            </span>
          ) : null}
        </div>

        {/* Search Trigger */}
        <button
          type="button"
          onClick={() => setSearchOpen(true)}
          className="flex h-8 w-full max-w-[380px] min-w-0 items-center justify-between gap-2 rounded-md border border-input bg-muted/40 px-2.5 text-xs text-muted-foreground transition-colors hover:bg-accent hover:text-foreground cursor-pointer"
        >
          <span className="flex min-w-0 items-center gap-2">
            <Search className="size-3.5 shrink-0" />
            <span className="truncate">Search documentation...</span>
          </span>
          <kbd className="hidden shrink-0 rounded border border-border bg-background px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground sm:inline-block">
            {isMac ? "⌘K" : "Ctrl K"}
          </kbd>
        </button>

        <div className="flex shrink-0 items-center gap-1.5">
          <Button
            variant="ghost"
            size="sm"
            asChild
            className="hidden sm:inline-flex"
          >
            <a
              href={openapiHref}
              download="openapi.json"
              title="Download OpenAPI 3.1.0 specification"
            >
              <Download className="size-3.5" />
              <span>openapi.json</span>
            </a>
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={exportSpec}
            title="Download embedded spec.json"
            className="hidden sm:inline-flex"
          >
            <Download className="size-3.5" />
            <span>spec.json</span>
          </Button>
          {repoInfo ? (
            <Button variant="ghost" size="icon" asChild>
              <a
                href={repoInfo.href}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={repoInfo.label}
                title={repoInfo.label}
              >
                {repoInfo.isGitHub ? (
                  <svg
                    viewBox="0 0 24 24"
                    fill="currentColor"
                    className="size-4"
                    aria-hidden="true"
                  >
                    <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12" />
                  </svg>
                ) : (
                  <ExternalLink className="size-4" />
                )}
              </a>
            </Button>
          ) : null}
          <Button
            variant="ghost"
            size="icon"
            onClick={toggleTheme}
            aria-label={
              theme === "dark" ? "Switch to light mode" : "Switch to dark mode"
            }
            title={
              theme === "dark" ? "Switch to light mode" : "Switch to dark mode"
            }
          >
            {theme === "dark" ? (
              <Sun className="size-4" />
            ) : (
              <Moon className="size-4" />
            )}
          </Button>
        </div>
      </header>

      {/* Main Shell */}
      <div className="flex min-h-0 flex-1">
        <aside className="hidden w-[272px] shrink-0 border-r border-border bg-sidebar md:flex md:flex-col">
          <ScrollArea className="min-h-0 flex-1">
            <SidebarNav db={db} route={route} onNavigate={() => {}} />
          </ScrollArea>
        </aside>

        <main
          ref={mainRef}
          className="min-w-0 flex-1 overflow-y-auto px-5 py-7 sm:px-8 lg:px-10"
        >
          <SiteWarnings db={db} />
          {pageContent}
        </main>
      </div>

      {/* Mobile Drawer */}
      <Sheet
        open={mobileNavOpen}
        onOpenChange={setMobileNavOpen}
        title={db.brand}
      >
        <SidebarNav
          db={db}
          route={route}
          onNavigate={() => setMobileNavOpen(false)}
        />
      </Sheet>

      {/* Command Palette */}
      <CommandPalette
        db={db}
        open={searchOpen}
        onOpenChange={setSearchOpen}
        onNavigate={navigate}
      />
    </div>
  );
}
