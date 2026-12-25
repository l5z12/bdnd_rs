import { useState } from "react";
import {
  ArrowRight,
  ChevronRight,
  Code2,
  GitBranch,
  Globe,
  KeyRound,
  Lock,
  Rocket,
  Search,
} from "lucide-react";
import type { IndexedSpec } from "@/lib/spec";
import { Badge, Button, CopyButton } from "@/components/ui/primitives";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
  Tabs,
  TabsList,
  TabsTrigger,
} from "@/components/ui/radix";
import { InlineMd } from "@/components/RichText";
import { cn } from "@/lib/utils";

export function OverviewPage({
  db,
  onOpenSearch,
}: {
  db: IndexedSpec;
  onOpenSearch: () => void;
}) {
  const [catTab, setCatTab] = useState<"all" | "typed" | "catalog">("all");
  const [artifactsOpen, setArtifactsOpen] = useState(false);
  const total = db.spec.endpoints.length;
  const pct = total ? ((db.typedCount / total) * 100).toFixed(1) : "0.0";
  const typedCatsCount = db.categories.filter((c) => c.typedCount > 0).length;

  const visibleCats = db.showTypedStatus
    ? db.categories.filter((c) => {
        if (catTab === "typed") return c.typedCount > 0;
        if (catTab === "catalog") return c.typedCount === 0;
        return true;
      })
    : db.categories;

  const foundations = [
    {
      href: "#tokens",
      title: "Tokens & Auth DAG",
      count: db.spec.tokens.length,
      icon: KeyRound,
      desc: "Acquisition order and provenance for device, session, and operation tokens.",
    },
    {
      href: "#profiles",
      title: "Transport Profiles",
      count: db.spec.profiles.length,
      icon: Globe,
      desc: "Base hosts, User-Agent strings, cookie templates, and signed query suffixes.",
    },
    {
      href: "#algorithms",
      title: window.APIDOC_CALCULATOR ? "Crypto & Calculator" : "Algorithms",
      count: db.spec.algorithms.length,
      icon: Lock,
      desc: "Verified Rust #[cfg(test)] vectors and interactive signing & decryption tools.",
    },
    {
      href: "#encodings",
      title: "Wire Encodings",
      count: db.spec.encodings.length,
      icon: Code2,
      desc: "Exact serialization rules for paths, JSON-in-form fields, and checksums.",
    },
  ];

  const stats = [
    { label: "Endpoints", value: total, href: "#endpoints" },
    ...(db.showTypedStatus
      ? [{ label: `Typed (${pct}%)`, value: db.typedCount, href: "#typed" }]
      : []),
    {
      label: "Profiles",
      value: db.spec.profiles.length,
      href: "#profiles",
    },
    {
      label: "Tokens",
      value: db.spec.tokens.length,
      href: "#tokens",
    },
    {
      label: "Constants",
      value: db.spec.constants.length,
      href: "#constants",
    },
    {
      label: "Algorithms",
      value: db.spec.algorithms.length,
      href: "#algorithms",
    },
  ];

  return (
    <div className="mx-auto max-w-5xl space-y-10 pb-16">
      {/* Clean editorial hero */}
      <section className="space-y-5 border-b border-border pb-8">
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
          {db.spec.client_version ? (
            <Badge tone="neutral">Client v{db.spec.client_version}</Badge>
          ) : null}
          {db.spec.sdk_version ? (
            <Badge tone="neutral">SDK v{db.spec.sdk_version}</Badge>
          ) : null}
          {db.spec.kernel_version ? (
            <Badge tone="neutral">Kernel v{db.spec.kernel_version}</Badge>
          ) : null}
          <Badge tone="neutral">{db.crateLabel}</Badge>
        </div>

        <div className="space-y-2.5">
          <h1 className="text-3xl font-bold tracking-tight text-foreground sm:text-[32px]">
            {db.spec.title}
          </h1>
          <p className="max-w-2xl text-[15px] leading-relaxed text-muted-foreground">
            Generated via static AST analysis of{" "}
            <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[13px] text-foreground">
              {db.crateLabel}
            </code>{" "}
            request structs, response schemas, and verified{" "}
            <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[13px] text-foreground">
              #[cfg(test)]
            </code>{" "}
            signing vectors.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <Button variant="default" asChild>
            <a href="#quickstart">
              <Rocket className="size-3.5" />
              <span>Quickstart Guide</span>
            </a>
          </Button>
          <Button variant="outline" asChild>
            <a href="#endpoints">
              Browse Endpoints <ArrowRight className="size-3.5" />
            </a>
          </Button>
          <Button variant="ghost" onClick={onOpenSearch}>
            <Search className="size-3.5" />
            <span>Quick Search</span>
          </Button>
        </div>

        {/* Restrained single-row typographic summary strip */}
        <div
          className={cn(
            "grid grid-cols-2 gap-4 pt-3 sm:grid-cols-3",
            stats.length === 6 ? "lg:grid-cols-6" : "lg:grid-cols-5"
          )}
        >
          {stats.map((stat) => (
            <a
              key={stat.label}
              href={stat.href}
              className="group rounded-lg border border-border bg-card px-3.5 py-3 transition-colors hover:border-foreground/25"
            >
              <div className="font-mono text-xl font-semibold tracking-tight text-foreground tabular-nums">
                {stat.value}
              </div>
              <div className="mt-0.5 text-xs text-muted-foreground group-hover:text-foreground transition-colors">
                {stat.label}
              </div>
            </a>
          ))}
        </div>
      </section>

      {/* Multi-Step Workflows (Promoted) */}
      {db.spec.workflows.length > 0 ? (
        <section className="space-y-3.5">
          <div className="flex items-center justify-between">
            <h2 className="text-base font-semibold tracking-tight">
              Start with a Workflow
            </h2>
            <a
              href="#workflows"
              className="text-xs text-muted-foreground hover:text-foreground"
            >
              View all →
            </a>
          </div>
          <div className="divide-y divide-border rounded-lg border border-border bg-card">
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

      {/* Protocol Foundations */}
      <section className="space-y-3.5">
        <h2 className="text-base font-semibold tracking-tight">
          Protocol Foundations
        </h2>
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {foundations.map((f) => {
            const Icon = f.icon;
            return (
              <a
                key={f.href}
                href={f.href}
                className="group flex flex-col justify-between rounded-lg border border-border bg-card p-4 transition-colors hover:border-foreground/25"
              >
                <div>
                  <div className="mb-3 flex items-center justify-between">
                    <div className="inline-flex size-8 items-center justify-center rounded-md border border-border bg-muted/60 text-foreground">
                      <Icon className="size-4" />
                    </div>
                    <span className="font-mono text-xs text-muted-foreground tabular-nums">
                      {f.count}
                    </span>
                  </div>
                  <div className="text-sm font-semibold text-foreground">
                    {f.title}
                  </div>
                  <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
                    {f.desc}
                  </p>
                </div>
              </a>
            );
          })}
        </div>
      </section>

      {/* API Categories */}
      <section className="space-y-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-baseline gap-2">
            <h2 className="text-base font-semibold tracking-tight">
              API Categories
            </h2>
            <span className="font-mono text-xs text-muted-foreground tabular-nums">
              {db.categories.length} groups
            </span>
          </div>
          {db.showTypedStatus ? (
            <Tabs
              value={catTab}
              onValueChange={(v) => setCatTab(v as "all" | "typed" | "catalog")}
            >
              <TabsList>
                <TabsTrigger value="all">
                  All ({db.categories.length})
                </TabsTrigger>
                <TabsTrigger value="typed">
                  Typed ({typedCatsCount})
                </TabsTrigger>
                <TabsTrigger value="catalog">
                  Catalog ({db.categories.length - typedCatsCount})
                </TabsTrigger>
              </TabsList>
            </Tabs>
          ) : null}
        </div>

        <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
          {visibleCats.map((cat) => {
            const ratio = cat.endpoints.length
              ? Math.round((cat.typedCount / cat.endpoints.length) * 100)
              : 0;
            return (
              <a
                key={cat.slug}
                href={`#category/${cat.slug}`}
                className="group flex flex-col justify-between rounded-lg border border-border bg-card p-3.5 transition-colors hover:border-foreground/25"
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-2">
                      {cat.num < 999 ? (
                        <span className="font-mono text-[11px] text-muted-foreground tabular-nums">
                          {String(cat.num).padStart(2, "0")}
                        </span>
                      ) : null}
                      <span className="truncate text-sm font-medium text-foreground">
                        {cat.shortLabel}
                      </span>
                    </div>
                    <Badge
                      tone={
                        db.showTypedStatus && cat.typedCount > 0
                          ? "get"
                          : "neutral"
                      }
                      className="shrink-0"
                    >
                      {db.showTypedStatus && cat.typedCount > 0
                        ? `${cat.typedCount}/${cat.endpoints.length}`
                        : cat.endpoints.length}
                    </Badge>
                  </div>
                  <p className="mt-1.5 line-clamp-2 text-xs leading-relaxed text-muted-foreground">
                    {cat.description ? (
                      <InlineMd
                        db={db}
                        text={cat.description.split("\n\n")[0]}
                        links={false}
                      />
                    ) : (
                      cat.name
                    )}
                  </p>
                </div>
                {db.showTypedStatus ? (
                  <div className="mt-3 h-1 w-full overflow-hidden rounded-full bg-muted">
                    <div
                      className="h-full rounded-full bg-emerald-500/80 dark:bg-emerald-400/80"
                      style={{ width: `${ratio}%` }}
                    />
                  </div>
                ) : null}
              </a>
            );
          })}
        </div>
      </section>

      {/* Reference Artifacts (collapsed by default) */}
      {db.spec.artifacts.length > 0 ? (
        <section>
          <Collapsible open={artifactsOpen} onOpenChange={setArtifactsOpen}>
            <div className="rounded-lg border border-border bg-card">
              <CollapsibleTrigger asChild>
                <button
                  type="button"
                  className="flex w-full items-center justify-between gap-3 px-4 py-3 text-left transition-colors hover:bg-accent/40 cursor-pointer"
                >
                  <div className="flex items-center gap-2">
                    <ChevronRight
                      className={cn(
                        "size-4 text-muted-foreground transition-transform",
                        artifactsOpen && "rotate-90"
                      )}
                    />
                    <h2 className="text-sm font-semibold tracking-tight">
                      Reference Artifacts (SHA-256)
                    </h2>
                    <span className="font-mono text-xs text-muted-foreground tabular-nums">
                      ({db.spec.artifacts.length})
                    </span>
                  </div>
                  <span className="text-xs text-muted-foreground">
                    {artifactsOpen ? "Hide" : "Show"}
                  </span>
                </button>
              </CollapsibleTrigger>
              <CollapsibleContent className="border-t border-border">
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="border-b border-border bg-muted/40 text-muted-foreground">
                      <tr>
                        <th className="px-4 py-2.5 font-medium">Artifact</th>
                        <th className="px-4 py-2.5 font-medium">SHA-256</th>
                        <th className="w-20 px-4 py-2.5" />
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      {db.spec.artifacts.map((a) => (
                        <tr key={a.name}>
                          <td className="px-4 py-2.5 font-mono font-medium text-foreground whitespace-nowrap">
                            {a.name}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-muted-foreground break-all">
                            {a.sha256}
                          </td>
                          <td className="px-4 py-2.5 text-right">
                            <CopyButton
                              text={a.sha256}
                              label="Copy"
                              variant="ghost"
                            />
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </CollapsibleContent>
            </div>
          </Collapsible>
        </section>
      ) : null}
    </div>
  );
}
