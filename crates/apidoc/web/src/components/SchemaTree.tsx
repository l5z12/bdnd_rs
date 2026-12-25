import { useState } from "react";
import { ChevronRight, Link2 } from "lucide-react";
import type { JsonSchemaNode } from "@/types/spec";
import {
  describeSchemaNode,
  resolveVarId,
  type IndexedSpec,
} from "@/lib/spec";
import { cleanFieldDesc } from "@/lib/cleanText";
import { renderHighlightedRustType } from "@/lib/highlight";
import { InlineMd, RefHover } from "@/components/RichText";
import { cn } from "@/lib/utils";

function extractBaseType(typeLabel: string): string {
  return typeLabel
    .replace(/\s*\|\s*null$/i, "")
    .replace(/\[\]$/, "")
    .trim();
}

function SchemaBranch({
  db,
  name,
  typeLabel,
  required,
  description,
  nested,
  defs,
  depth,
}: {
  db: IndexedSpec;
  name: string;
  typeLabel: string;
  required: boolean;
  description?: string;
  nested: JsonSchemaNode | null;
  defs: Record<string, JsonSchemaNode>;
  depth: number;
}) {
  const [open, setOpen] = useState(depth < 1);
  const baseType = extractBaseType(typeLabel);
  const enumVariants = db.enumByTy.get(baseType) ?? null;
  const hasChildren =
    !enumVariants?.length &&
    Boolean(nested && hasRenderableChildren(nested, defs));
  const varId = resolveVarId(db, name);
  const sharedVar = varId ? db.varById.get(varId) : null;
  const consumerCount = sharedVar
    ? new Set(sharedVar.consumers.map((c) => c.endpoint.id)).size
    : 0;
  const linkableVar =
    sharedVar && sharedVar.hasFlow && consumerCount > 0 ? sharedVar : null;

  return (
    <div className="border-b border-border/70 py-2.5 last:border-b-0">
      <div className="flex items-start gap-1.5">
        {hasChildren ? (
          <button
            type="button"
            onClick={() => setOpen((v) => !v)}
            aria-expanded={open}
            className="mt-0.5 inline-flex size-4 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer"
          >
            <ChevronRight
              className={cn(
                "size-3.5 transition-transform",
                open && "rotate-90"
              )}
            />
          </button>
        ) : (
          <span className="w-4 shrink-0" />
        )}
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <div className="flex flex-wrap items-baseline gap-2">
              {linkableVar ? (
                <RefHover db={db} tip={`var:${linkableVar.id}`}>
                  <a
                    href={`#variables/${encodeURIComponent(linkableVar.id)}`}
                    className="font-mono text-[13px] font-semibold text-foreground underline decoration-dotted decoration-muted-foreground/70 underline-offset-3 hover:decoration-solid"
                  >
                    {name}
                  </a>
                </RefHover>
              ) : (
                <span className="font-mono text-[13px] font-semibold text-foreground">
                  {name}
                </span>
              )}
              {enumVariants?.length ? (
                <RefHover db={db} tip={`enum:${baseType}`}>
                  <a
                    href={`#constants/${encodeURIComponent(enumVariants[0].id)}`}
                    className="font-mono text-xs text-foreground underline decoration-dotted decoration-muted-foreground underline-offset-3 hover:decoration-solid"
                  >
                    {renderHighlightedRustType(typeLabel, "adaptive")}
                  </a>
                </RefHover>
              ) : (
                <span className="font-mono text-xs text-muted-foreground">
                  {renderHighlightedRustType(typeLabel, "adaptive")}
                </span>
              )}
              {required ? (
                <span className="font-mono text-[11px] font-medium text-amber-600 dark:text-amber-400">
                  required
                </span>
              ) : null}
            </div>
            {linkableVar ? (
              <RefHover db={db} tip={`var:${linkableVar.id}`}>
                <a
                  href={`#variables/${encodeURIComponent(linkableVar.id)}`}
                  className="inline-flex items-center gap-1 font-mono text-[11px] text-muted-foreground hover:text-foreground"
                >
                  <Link2 className="size-3 shrink-0" />
                  <span>
                    {linkableVar.id} · {consumerCount} use
                    {consumerCount === 1 ? "" : "s"}
                  </span>
                </a>
              </RefHover>
            ) : null}
          </div>
          {description ? (
            <p className="mt-0.5 text-[13px] leading-relaxed text-muted-foreground">
              <InlineMd db={db} text={cleanFieldDesc(description, name)} />
            </p>
          ) : null}
          {enumVariants?.length ? (
            <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
              <span>Values:</span>
              {enumVariants.map((v) => {
                const variantShort = v.name.split("::").pop() || "";
                const isNumeric = /^-?\d+$/.test(v.value);
                return (
                  <RefHover key={v.id} db={db} tip={`enum:${baseType}`}>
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
          {hasChildren && open && nested ? (
            <div className="mt-2 border-l border-border pl-3.5">
              <SchemaTree
                db={db}
                schema={nested}
                defs={defs}
                depth={depth + 1}
              />
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function hasRenderableChildren(
  schema: JsonSchemaNode,
  defs: Record<string, JsonSchemaNode>
): boolean {
  if (schema.$ref) {
    const target = defs[schema.$ref.replace("#/definitions/", "")];
    return Boolean(target && hasRenderableChildren(target, defs));
  }
  return Boolean(
    (schema.properties && Object.keys(schema.properties).length > 0) ||
      schema.oneOf?.length ||
      schema.anyOf?.length
  );
}

export function SchemaTree({
  db,
  schema,
  defs = {},
  depth = 0,
}: {
  db: IndexedSpec;
  schema: JsonSchemaNode | null | undefined;
  defs?: Record<string, JsonSchemaNode>;
  depth?: number;
}) {
  if (!schema || depth > 5) return null;

  if (schema.$ref) {
    const target = defs[schema.$ref.replace("#/definitions/", "")];
    return target ? (
      <SchemaTree db={db} schema={target} defs={defs} depth={depth + 1} />
    ) : null;
  }

  const variants = schema.oneOf || schema.anyOf;
  if (Array.isArray(variants) && variants.length > 0) {
    return (
      <div>
        {variants.map((variant, i) => {
          const d = describeSchemaNode(variant);
          const variantName =
            variant.title ||
            (Array.isArray(variant.enum) && variant.enum.length === 1
              ? String(variant.enum[0])
              : `Variant ${i + 1}`);
          return (
            <SchemaBranch
              key={i}
              db={db}
              name={variantName}
              typeLabel={d.label}
              required={false}
              description={variant.description}
              nested={variant}
              defs={defs}
              depth={depth}
            />
          );
        })}
      </div>
    );
  }

  if (schema.properties) {
    const req = new Set(schema.required || []);
    return (
      <div>
        {Object.entries(schema.properties).map(([key, prop]) => {
          const d = describeSchemaNode(prop);
          return (
            <SchemaBranch
              key={key}
              db={db}
              name={key}
              typeLabel={d.label}
              required={req.has(key)}
              description={prop.description}
              nested={d.nested}
              defs={defs}
              depth={depth}
            />
          );
        })}
      </div>
    );
  }

  return (
    <p className="py-2 text-xs text-muted-foreground">No documented fields.</p>
  );
}
