import type {
  AlgorithmSpec,
  CategoryGroup,
  ConstSpec,
  EncodingSpec,
  EndpointSpec,
  JsonSchemaNode,
  ParsedRoute,
  ProfileSpec,
  ProtocolSpec,
  SharedVar,
  TokenSpec,
  TypeSchemaSpec,
  VarConsumerRef,
  VarProducerRef,
  VarSchemaRef,
} from "@/types/spec";

export interface IndexedSpec {
  spec: ProtocolSpec;
  crateLabel: string;
  brand: string;
  categories: CategoryGroup[];
  catByRaw: Map<string, CategoryGroup>;
  catBySlug: Map<string, CategoryGroup>;
  epById: Map<string, EndpointSpec>;
  epByName: Map<string, string>;
  profById: Map<string, ProfileSpec>;
  profStats: Map<string, { total: number; typed: number }>;
  tokById: Map<string, TokenSpec>;
  constById: Map<string, ConstSpec>;
  constByName: Map<string, string>;
  enumByTy: Map<string, ConstSpec[]>;
  encById: Map<string, EncodingSpec>;
  encByType: Map<string, string>;
  schemaById: Map<string, TypeSchemaSpec>;
  schemaByName: Map<string, string>;
  schemaUsage: Map<string, EndpointSpec[]>;
  algoById: Map<string, AlgorithmSpec>;
  algoByRustName: Map<string, string>;
  epLocalSearch: Map<string, string>;
  epGlobalSearch: Map<string, string>;
  typedCount: number;
  showTypedStatus: boolean;
  sharedVars: SharedVar[];
  varById: Map<string, SharedVar>;
  varByAlias: Map<string, string>;
}

const DEFAULT_IGNORED_VAR_NAMES = new Set([
  "errno",
  "errmsg",
  "error_code",
  "error_msg",
  "request_id",
  "show_msg",
  "data",
  "list",
  "info",
  "result",
  "has_more",
  "total",
  "count",
  "method",
  "action",
  "type",
  "page",
  "num",
  "start",
  "limit",
  "order",
  "desc",
  "from",
  "status",
  "key",
  "st",
  "sign",
  "timestamp",
  "time",
  "size",
  "mtime",
  "extra",
  "guid",
  "product_id",
  "payload",
  "param",
  "query",
]);

const RPC_DISCRIMINATORS = new Set(["method", "a", "opera", "do"]);

export function getEffectiveHost(db: IndexedSpec, ep: EndpointSpec): string {
  if (ep.wire_example?.logical_url) {
    const m = /^(https?:\/\/[^/?#]+)/i.exec(ep.wire_example.logical_url);
    if (m) return m[1];
  }
  if (ep.path.startsWith("http://") || ep.path.startsWith("https://")) {
    const m = /^(https?:\/\/[^/?#]+)/i.exec(ep.path);
    if (m) return m[1];
  }
  return db.profById.get(ep.profile)?.host || "";
}

export function getDisplayPath(ep: EndpointSpec): string {
  const rawPath = ep.path;
  const fixed = ep.params.filter((p) => p.location === "fixed_query" && p.example);
  const picks = fixed.filter((p) => RPC_DISCRIMINATORS.has(p.name));
  if (picks.some((p) => p.name === "method")) {
    const ty = fixed.find((p) => p.name === "type");
    if (ty) picks.push(ty);
  }
  if (picks.length === 0) return rawPath;
  const sep = rawPath.includes("?") ? "&" : "?";
  const suffix = picks.map((p) => `${p.name}=${p.example}`).join("&");
  return `${rawPath}${sep}${suffix}`;
}

export function getResourcePrefix(ep: EndpointSpec): string {
  const clean = ep.path
    .replace(/^https?:\/\/[^/]+/i, "")
    .split("?")[0]
    .replace(/^\/+/, "");
  const segs = clean.split("/").filter(Boolean);
  if (segs.length === 0) return "root";
  if (segs.length === 1) return `/${segs[0]}`;
  return `/${segs.slice(0, Math.min(2, segs.length - 1)).join("/")}`;
}

function collectSchemaPropNames(
  node: JsonSchemaNode | null | undefined,
  defs: Record<string, JsonSchemaNode>,
  out: Set<string>,
  depth = 0
) {
  if (!node || depth > 4) return;
  if (node.$ref) {
    const target = defs[node.$ref.replace("#/definitions/", "")];
    if (target) collectSchemaPropNames(target, defs, out, depth + 1);
  }
  if (node.properties) {
    for (const [k, v] of Object.entries(node.properties)) {
      out.add(k);
      collectSchemaPropNames(v, defs, out, depth + 1);
    }
  }
  if (node.items) {
    collectSchemaPropNames(node.items, defs, out, depth + 1);
  }
  for (const variant of node.anyOf || node.oneOf || []) {
    collectSchemaPropNames(variant, defs, out, depth + 1);
  }
}

export function normalizeSearchText(str: string | null | undefined): string {
  return String(str ?? "")
    .toLowerCase()
    .replace(/[`]/g, "")
    .replace(/[,;&()]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export function tokenizeQuery(query: string): string[] {
  const cleaned = normalizeSearchText(query).replace(
    /(^|\s)(\d+)\.(?=\s|$)/g,
    "$1$2"
  );
  return cleaned
    .split(/\s+/)
    .map((t) => t.replace(/^[.,;:!?]+|[.,;:!?]+$/g, ""))
    .filter(Boolean);
}

export function matchesAllTokens(haystack: string, tokens: string[]): boolean {
  if (!tokens.length) return true;
  for (const tok of tokens) {
    if (!haystack.includes(tok)) return false;
  }
  return true;
}

export function unwrapInnerType(ty: string): string {
  let inner = String(ty || "").trim();
  while (/^(Option|Vec)<.+>$/.test(inner)) {
    inner = inner.replace(/^(Option|Vec)<(.+)>$/, "$2").trim();
  }
  return inner.split("::").pop() || inner;
}

export function buildIndex(spec: ProtocolSpec): IndexedSpec {
  const catMetaMap = new Map(
    (spec.category_meta || []).map((m) => [String(m.match_key), m])
  );
  const hasExplicitGroups = (spec.category_meta || []).some((m) =>
    Boolean(m.group)
  );
  const catByRaw = new Map<string, CategoryGroup>();

  for (const ep of spec.endpoints) {
    if (!catByRaw.has(ep.category)) {
      const match = /^(\d+)\.\s*(.*)$/.exec(ep.category);
      const num = match ? parseInt(match[1], 10) : 999;
      const cleanFull = (match ? match[2] : ep.category).replace(/`/g, "");
      const meta =
        (match && catMetaMap.get(match[1])) ||
        catMetaMap.get(ep.category) ||
        catMetaMap.get(cleanFull);
      const slug = match
        ? `cat-${num}`
        : `cat-${cleanFull.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
      catByRaw.set(ep.category, {
        num,
        slug,
        raw: ep.category,
        name: cleanFull,
        fullLabel: match ? `${num}. ${cleanFull}` : cleanFull,
        shortLabel: meta?.short_label || cleanFull,
        group: meta?.group || (hasExplicitGroups ? "extra" : "core"),
        description: meta?.description || "",
        endpoints: [],
        typedCount: 0,
      });
    }
    const cat = catByRaw.get(ep.category)!;
    cat.endpoints.push(ep);
    if (ep.status === "typed") cat.typedCount += 1;
  }

  const categories = Array.from(catByRaw.values()).sort(
    (a, b) => a.num - b.num || a.name.localeCompare(b.name)
  );
  for (const cat of categories) {
    cat.endpoints.sort((a, b) => {
      if (a.status !== b.status) return a.status === "typed" ? -1 : 1;
      return a.path.localeCompare(b.path);
    });
  }

  const catBySlug = new Map(categories.map((c) => [c.slug, c]));
  const epById = new Map(spec.endpoints.map((e) => [e.id, e]));
  const epByName = new Map(
    spec.endpoints.filter((e) => e.status === "typed").map((e) => [e.name, e.id])
  );
  const profById = new Map(spec.profiles.map((p) => [p.id, p]));
  const profStats = new Map<string, { total: number; typed: number }>();
  for (const p of spec.profiles) profStats.set(p.id, { total: 0, typed: 0 });
  for (const ep of spec.endpoints) {
    const s = profStats.get(ep.profile) ?? { total: 0, typed: 0 };
    s.total += 1;
    if (ep.status === "typed") s.typed += 1;
    profStats.set(ep.profile, s);
  }

  const tokById = new Map(spec.tokens.map((t) => [t.id, t]));
  const constById = new Map((spec.constants || []).map((c) => [c.id, c]));
  const constByName = new Map((spec.constants || []).map((c) => [c.name, c.id]));
  const enumByTy = new Map<string, ConstSpec[]>();
  for (const c of spec.constants || []) {
    if (!c.name.includes("::")) continue;
    const list = enumByTy.get(c.ty) ?? [];
    list.push(c);
    enumByTy.set(c.ty, list);
  }

  const encById = new Map(spec.encodings.map((e) => [e.id, e]));
  const encByType = new Map(
    spec.encodings.map((e) => [
      e.rust_type.split("<")[0].split("(")[0].trim(),
      e.id,
    ])
  );

  const schemaById = new Map((spec.schemas || []).map((s) => [s.id, s]));
  const schemaByName = new Map((spec.schemas || []).map((s) => [s.name, s.id]));
  const schemaUsage = new Map<string, EndpointSpec[]>();
  for (const ep of spec.endpoints) {
    for (const pm of ep.params) {
      const sid = schemaByName.get(unwrapInnerType(pm.ty));
      if (!sid) continue;
      const list = schemaUsage.get(sid) ?? [];
      if (!list.some((x) => x.id === ep.id)) list.push(ep);
      schemaUsage.set(sid, list);
    }
  }

  const algoById = new Map(spec.algorithms.map((a) => [a.id, a]));
  const algoByRustName = new Map<string, string>();
  for (const a of spec.algorithms) {
    if (!a.rust_name) continue;
    algoByRustName.set(a.rust_name, a.id);
    const shortName = a.rust_name.split("::").pop();
    if (shortName && !algoByRustName.has(shortName)) {
      algoByRustName.set(shortName, a.id);
    }
  }

  const ignoredVars = new Set(DEFAULT_IGNORED_VAR_NAMES);
  for (const name of spec.ignored_vars || []) {
    const clean = name.trim().toLowerCase();
    if (clean) ignoredVars.add(clean);
  }

  const epLocalSearch = new Map<string, string>();
  const epGlobalSearch = new Map<string, string>();
  let typedCount = 0;
  for (const ep of spec.endpoints) {
    if (ep.status === "typed") typedCount += 1;
    const displayPath = getDisplayPath(ep);
    const localText = normalizeSearchText(
      [
        ep.method,
        ep.path,
        displayPath,
        ep.id,
        ep.name,
        ep.summary,
        ep.remarks || "",
        ep.profile,
        ep.source_bins,
        ...ep.params.map((p) => `${p.name} ${p.description}`),
        ...ep.response_fields,
      ].join(" ")
    );
    const cat = catByRaw.get(ep.category);
    const catText = cat
      ? `${cat.num} ${cat.fullLabel} ${cat.shortLabel}`
      : ep.category;
    epLocalSearch.set(ep.id, localText);
    epGlobalSearch.set(ep.id, normalizeSearchText(`${localText} ${catText}`));
  }

  // Build automatic shared-variable producer / consumer / schema graph
  const lowerAliases = new Map<string, string>();
  for (const [alias, target] of Object.entries(spec.var_aliases || {})) {
    lowerAliases.set(alias.toLowerCase(), target.toLowerCase());
  }
  const canonicalizeVar = (raw: string): string => {
    const leaf = raw
      .trim()
      .split(".")
      .pop()!
      .replace(/\[\]$/, "")
      .toLowerCase();
    return lowerAliases.get(leaf) ?? leaf;
  };

  interface VarBucket {
    aliases: Set<string>;
    producers: Map<string, VarProducerRef>;
    consumers: Map<string, VarConsumerRef>;
    schemas: Map<string, VarSchemaRef>;
  }
  const buckets = new Map<string, VarBucket>();
  const getBucket = (canon: string): VarBucket => {
    let b = buckets.get(canon);
    if (!b) {
      b = {
        aliases: new Set(),
        producers: new Map(),
        consumers: new Map(),
        schemas: new Map(),
      };
      buckets.set(canon, b);
    }
    return b;
  };

  for (const ep of spec.endpoints) {
    for (const pm of ep.params) {
      if (
        pm.source.kind === "constant" ||
        pm.source.kind === "const_ref" ||
        pm.source.kind === "computed_by" ||
        unwrapInnerType(pm.ty) === "bool"
      ) {
        continue;
      }
      for (const part of pm.name.split(/\s*\/\s*/)) {
        const cleaned = part.trim();
        const canon = canonicalizeVar(cleaned);
        if (canon.length < 2 || ignoredVars.has(canon)) continue;
        const b = getBucket(canon);
        b.aliases.add(cleaned);
        const key = `${ep.id}:${pm.location}:${pm.name}`;
        if (!b.consumers.has(key)) {
          b.consumers.set(key, {
            endpoint: ep,
            param: pm.name,
            location: pm.location,
          });
        }
      }
    }

    const rfields = new Set<string>();
    for (const rf of ep.response_fields || []) rfields.add(rf);
    if (ep.response_schema) {
      collectSchemaPropNames(
        ep.response_schema,
        ep.response_schema.definitions || {},
        rfields
      );
    }
    for (const rf of rfields) {
      const leaf = rf.split(".").pop()!.replace(/\[\]$/, "");
      const canon = canonicalizeVar(leaf);
      if (canon.length < 2 || ignoredVars.has(canon)) continue;
      const b = getBucket(canon);
      b.aliases.add(leaf);
      const key = `${ep.id}:${leaf}`;
      if (!b.producers.has(key)) {
        b.producers.set(key, { endpoint: ep, field: leaf });
      }
    }
  }

  for (const sc of spec.schemas || []) {
    const props = new Set<string>();
    collectSchemaPropNames(sc.schema, sc.schema.definitions || {}, props);
    for (const prop of props) {
      const canon = canonicalizeVar(prop);
      if (canon.length < 2 || ignoredVars.has(canon)) continue;
      const b = getBucket(canon);
      b.aliases.add(prop);
      const key = `${sc.id}:${prop}`;
      if (!b.schemas.has(key)) {
        b.schemas.set(key, { schema: sc, field: prop });
      }
    }
  }

  const epSort = (a: EndpointSpec, b: EndpointSpec) => {
    if (a.status !== b.status) return a.status === "typed" ? -1 : 1;
    return a.path.localeCompare(b.path);
  };

  const sharedVars: SharedVar[] = [];
  const varById = new Map<string, SharedVar>();
  const varByAlias = new Map<string, string>();

  for (const [id, b] of buckets.entries()) {
    const prodEps = new Set(Array.from(b.producers.values()).map((x) => x.endpoint.id));
    const consEps = new Set(Array.from(b.consumers.values()).map((x) => x.endpoint.id));
    const allEps = new Set([...prodEps, ...consEps]);
    const hasFlow = prodEps.size >= 1 && consEps.size >= 1;
    if (!hasFlow && consEps.size < 2) {
      continue;
    }

    const producers = Array.from(b.producers.values()).sort((a, z) =>
      epSort(a.endpoint, z.endpoint)
    );
    const consumers = Array.from(b.consumers.values()).sort((a, z) =>
      epSort(a.endpoint, z.endpoint)
    );
    const schemas = Array.from(b.schemas.values()).sort((a, z) =>
      a.schema.name.localeCompare(z.schema.name)
    );
    const aliases = Array.from(b.aliases).sort((a, z) => a.localeCompare(z));
    const tokenId = tokById.has(id) ? id : undefined;

    const sv: SharedVar = {
      id,
      aliases,
      producers,
      consumers,
      schemas,
      hasFlow,
      endpointCount: allEps.size,
      tokenId,
    };
    sharedVars.push(sv);
    varById.set(id, sv);
    varByAlias.set(id, id);
    for (const al of aliases) varByAlias.set(al.toLowerCase(), id);
  }

  for (const [alias, target] of lowerAliases.entries()) {
    if (varById.has(target)) varByAlias.set(alias, target);
  }

  sharedVars.sort((a, b) => {
    if (a.hasFlow !== b.hasFlow) return a.hasFlow ? -1 : 1;
    if (b.endpointCount !== a.endpointCount) return b.endpointCount - a.endpointCount;
    return a.id.localeCompare(b.id);
  });

  const showTypedStatus =
    typeof spec.show_typed_status === "boolean"
      ? spec.show_typed_status
      : typedCount > 0 && typedCount < spec.endpoints.length;

  return {
    spec,
    crateLabel: spec.crate_name || spec.brand || "Rust",
    brand: spec.brand || spec.title,
    categories,
    catByRaw,
    catBySlug,
    epById,
    epByName,
    profById,
    profStats,
    tokById,
    constById,
    constByName,
    enumByTy,
    encById,
    encByType,
    schemaById,
    schemaByName,
    schemaUsage,
    algoById,
    algoByRustName,
    epLocalSearch,
    epGlobalSearch,
    typedCount,
    showTypedStatus,
    sharedVars,
    varById,
    varByAlias,
  };
}

export function resolveVarId(
  db: IndexedSpec,
  raw: string | null | undefined
): string | null {
  if (!raw) return null;
  for (const part of String(raw).split(/\s*\/\s*/)) {
    const leaf = part
      .trim()
      .split(".")
      .pop()!
      .replace(/\[\]$/, "")
      .toLowerCase();
    const hit = db.varByAlias.get(leaf);
    if (hit) return hit;
  }
  return null;
}

export function resolveRefTip(db: IndexedSpec, raw: string): string | null {
  const key = raw.trim();
  const shortName = key.split("::").pop() || key;
  const aliases = db.spec.ref_aliases || {};
  if (aliases[key]) return aliases[key];
  if (aliases[shortName]) return aliases[shortName];
  if (db.epById.has(key)) return `endpoint:${key}`;
  if (db.epByName.has(key)) return `endpoint:${db.epByName.get(key)}`;
  if (db.algoById.has(key)) return `algo:${key}`;
  if (db.algoByRustName.has(key)) return `algo:${db.algoByRustName.get(key)}`;
  if (db.tokById.has(key)) return `token:${key}`;
  if (db.constById.has(key)) return `const:${key}`;
  if (db.constByName.has(key)) return `const:${db.constByName.get(key)}`;
  if (db.encById.has(key)) return `encoding:${key}`;
  if (db.encByType.has(key)) return `encoding:${db.encByType.get(key)}`;
  if (db.schemaById.has(key)) return `schema:${key}`;
  if (db.schemaByName.has(key)) return `schema:${db.schemaByName.get(key)}`;
  if (db.profById.has(key)) return `profile:${key}`;
  if (db.epByName.has(shortName)) return `endpoint:${db.epByName.get(shortName)}`;
  if (db.algoByRustName.has(shortName))
    return `algo:${db.algoByRustName.get(shortName)}`;
  if (db.constByName.has(shortName))
    return `const:${db.constByName.get(shortName)}`;
  if (db.enumByTy.has(shortName)) return `enum:${shortName}`;
  if (db.encByType.has(shortName)) return `encoding:${db.encByType.get(shortName)}`;
  if (db.schemaByName.has(shortName))
    return `schema:${db.schemaByName.get(shortName)}`;
  const varId = resolveVarId(db, shortName);
  if (varId) return `var:${varId}`;
  return null;
}

export function hrefForTip(db: IndexedSpec, tip: string): string {
  const idx = tip.indexOf(":");
  const kind = tip.slice(0, idx);
  const key = tip.slice(idx + 1);
  if (kind === "endpoint") return `#endpoint/${encodeURIComponent(key)}`;
  if (kind === "token") return `#tokens/${encodeURIComponent(key)}`;
  if (kind === "var") return `#variables/${encodeURIComponent(key)}`;
  if (kind === "const") return `#constants/${encodeURIComponent(key)}`;
  if (kind === "algo") return `#algorithms/${encodeURIComponent(key)}`;
  if (kind === "encoding") return `#encodings/${encodeURIComponent(key)}`;
  if (kind === "schema") return `#schemas/${encodeURIComponent(key)}`;
  if (kind === "enum") {
    const first = db.enumByTy.get(key)?.[0];
    return first ? `#constants/${encodeURIComponent(first.id)}` : "#constants";
  }
  return `#profiles/${encodeURIComponent(key)}`;
}

export function parseHashRoute(hash: string): ParsedRoute {
  const raw = (hash || "#overview").replace(/^#/, "");
  const [kind, ...rest] = raw.split("/");
  const arg = decodeURIComponent(rest.join("/"));
  const validKinds = new Set<ParsedRoute["kind"]>([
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
  const safeKind = validKinds.has(kind as ParsedRoute["kind"])
    ? (kind as ParsedRoute["kind"])
    : "overview";
  return { kind: safeKind, arg };
}

/**
 * Formats verbose producer strings like
 *   "GET /v2/api/bdusslogin?callback=&tpl=netdisk&clientfrom=winsdk&... -> $.bduss"
 * into clean display parts so long fixed query strings never overflow cards or popovers.
 */
export function formatProducerSummary(raw: string): {
  method?: string;
  path?: string;
  queryCount: number;
  field?: string;
  raw: string;
} {
  const trimmed = raw.trim();
  const arrowIdx = trimmed.indexOf(" -> ");
  const left = arrowIdx >= 0 ? trimmed.slice(0, arrowIdx).trim() : trimmed;
  const field = arrowIdx >= 0 ? trimmed.slice(arrowIdx + 4).trim() : undefined;
  const match = /^(GET|POST|PUT|DELETE|PATCH|GET\s*\/\s*POST)\s+(\S+)$/.exec(left);
  if (!match) return { queryCount: 0, field, raw: trimmed };
  const method = match[1];
  const urlPart = match[2];
  const qIdx = urlPart.indexOf("?");
  if (qIdx < 0) {
    return { method, path: urlPart, queryCount: 0, field, raw: trimmed };
  }
  const path = urlPart.slice(0, qIdx);
  const qs = urlPart.slice(qIdx + 1);
  const queryCount = qs.split("&").filter(Boolean).length;
  return { method, path, queryCount, field, raw: trimmed };
}

export function describeSchemaNode(node?: JsonSchemaNode | null): {
  label: string;
  nested: JsonSchemaNode | null;
} {
  if (!node) return { label: "any", nested: null };
  if (node.$ref) {
    return { label: node.$ref.replace("#/definitions/", ""), nested: node };
  }
  if (Array.isArray(node.anyOf) || Array.isArray(node.oneOf)) {
    const variants = node.anyOf || node.oneOf || [];
    const isNull = variants.some((v) => v.type === "null");
    const nonNull = variants.filter((v) => v.type !== "null");
    if (nonNull.length === 1) {
      const inner = describeSchemaNode(nonNull[0]);
      return {
        label: isNull ? `${inner.label} | null` : inner.label,
        nested: inner.nested,
      };
    }
    return {
      label: variants.map((v) => describeSchemaNode(v).label).join(" | "),
      nested: null,
    };
  }
  if (
    node.type === "array" ||
    (Array.isArray(node.type) && node.type.includes("array"))
  ) {
    const nullable = Array.isArray(node.type) && node.type.includes("null");
    const itemDesc = node.items
      ? describeSchemaNode(node.items)
      : { label: "any", nested: null };
    return {
      label: `${itemDesc.label}[]${nullable ? " | null" : ""}`,
      nested:
        itemDesc.nested || (node.items?.properties ? node.items : null),
    };
  }
  if (node.type) {
    const base = Array.isArray(node.type) ? node.type.join(" | ") : node.type;
    const label = node.format ? `${base} (${node.format})` : base;
    return { label, nested: node.properties ? node : null };
  }
  if (node.additionalProperties && typeof node.additionalProperties === "object") {
    const valDesc = describeSchemaNode(node.additionalProperties);
    return { label: `Map<string, ${valDesc.label}>`, nested: valDesc.nested };
  }
  return { label: "any", nested: null };
}

export function loadEmbeddedSpec(): ProtocolSpec | null {
  const el = document.getElementById("apidoc-spec");
  if (!el || !el.textContent) return null;
  const raw = el.textContent.trim();
  if (!raw || !raw.startsWith("{")) return null;
  return JSON.parse(raw) as ProtocolSpec;
}
