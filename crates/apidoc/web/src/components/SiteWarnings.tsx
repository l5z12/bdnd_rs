import { useState } from "react";
import { AlertCircle, AlertTriangle, Info, OctagonAlert, X } from "lucide-react";
import type { IndexedSpec } from "@/lib/spec";
import type { SiteWarning } from "@/types/spec";
import { InlineMd } from "@/components/RichText";
import { cn } from "@/lib/utils";

const STORAGE_KEY = "apidoc_dismissed_warnings";

type NormalizedLevel = "warning" | "important" | "danger" | "info";

function normalizeLevel(raw?: string): NormalizedLevel {
  switch ((raw || "warning").trim().toLowerCase()) {
    case "important":
      return "important";
    case "danger":
    case "caution":
    case "error":
      return "danger";
    case "info":
    case "note":
      return "info";
    default:
      return "warning";
  }
}

function warningFingerprint(w: SiteWarning, level: NormalizedLevel): string {
  return `${level}|${w.title ?? ""}|${w.message}`;
}

function loadDismissed(): Set<string> {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return new Set();
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed)
      ? new Set(parsed.filter((x): x is string => typeof x === "string"))
      : new Set();
  } catch {
    return new Set();
  }
}

function saveDismissed(keys: Set<string>): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(Array.from(keys)));
  } catch {
    // ignore storage errors
  }
}

const LEVEL_STYLES: Record<
  NormalizedLevel,
  {
    box: string;
    icon: string;
    title: string;
    Icon: typeof AlertTriangle;
  }
> = {
  warning: {
    box: "border-amber-500/35 bg-amber-500/8 text-foreground dark:border-amber-400/30 dark:bg-amber-500/10",
    icon: "text-amber-600 dark:text-amber-400",
    title: "text-amber-800 dark:text-amber-300",
    Icon: AlertTriangle,
  },
  important: {
    box: "border-violet-500/35 bg-violet-500/8 text-foreground dark:border-violet-400/30 dark:bg-violet-500/10",
    icon: "text-violet-600 dark:text-violet-400",
    title: "text-violet-800 dark:text-violet-300",
    Icon: AlertCircle,
  },
  danger: {
    box: "border-rose-500/35 bg-rose-500/8 text-foreground dark:border-rose-400/30 dark:bg-rose-500/10",
    icon: "text-rose-600 dark:text-rose-400",
    title: "text-rose-800 dark:text-rose-300",
    Icon: OctagonAlert,
  },
  info: {
    box: "border-sky-500/35 bg-sky-500/8 text-foreground dark:border-sky-400/30 dark:bg-sky-500/10",
    icon: "text-sky-600 dark:text-sky-400",
    title: "text-sky-800 dark:text-sky-300",
    Icon: Info,
  },
};

export function SiteWarnings({ db }: { db: IndexedSpec }) {
  const warnings = db.spec.warnings;
  const [dismissed, setDismissed] = useState<Set<string>>(() =>
    typeof window !== "undefined" ? loadDismissed() : new Set()
  );

  if (!warnings?.length) return null;

  const visible = warnings
    .map((w) => {
      const level = normalizeLevel(w.level);
      const key = warningFingerprint(w, level);
      return { w, level, key };
    })
    .filter(({ w, key }) => w.dismissible === false || !dismissed.has(key));

  if (!visible.length) return null;

  const dismiss = (key: string) => {
    setDismissed((prev) => {
      const next = new Set(prev);
      next.add(key);
      saveDismissed(next);
      return next;
    });
  };

  return (
    <div
      className="mx-auto mb-6 max-w-5xl space-y-3"
      role="region"
      aria-label="Site notices"
    >
      {visible.map(({ w, level, key }) => {
        const style = LEVEL_STYLES[level];
        const Icon = style.Icon;
        const lines = w.message
          .split("\n")
          .map((l) => l.trim())
          .filter(Boolean);
        return (
          <div
            key={key}
            role="alert"
            className={cn(
              "relative flex items-start gap-3 rounded-lg border px-4 py-3 text-sm leading-relaxed",
              style.box
            )}
          >
            <Icon className={cn("mt-0.5 size-4 shrink-0", style.icon)} />
            <div className="min-w-0 flex-1 space-y-1">
              {w.title?.trim() ? (
                <div
                  className={cn(
                    "text-xs font-semibold uppercase tracking-wide",
                    style.title
                  )}
                >
                  {w.title.trim()}
                </div>
              ) : null}
              <div className="space-y-1 text-[13px] leading-relaxed text-foreground/90">
                {lines.map((line, i) => (
                  <p key={i}>
                    <InlineMd db={db} text={line} />
                  </p>
                ))}
              </div>
            </div>
            {w.dismissible !== false ? (
              <button
                type="button"
                onClick={() => dismiss(key)}
                title="Dismiss"
                aria-label="Dismiss notice"
                className="shrink-0 rounded-md p-1 text-muted-foreground transition-colors hover:bg-background/60 hover:text-foreground cursor-pointer"
              >
                <X className="size-4" />
              </button>
            ) : null}
          </div>
        );
      })}
    </div>
  );
}
