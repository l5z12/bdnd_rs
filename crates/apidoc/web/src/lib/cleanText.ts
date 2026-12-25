function escRegex(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function tidyPunctuation(s: string): string {
  return s
    .replace(/\s+([.,;:])/g, "$1")
    .replace(/\s{2,}/g, " ")
    .trim();
}

/**
 * Strips redundant value echoes from enum/constant descriptions where the value is already
 * displayed in its own badge, e.g.:
 *   "Video files (`1`)." -> "Video files."
 *   "Windows PC desktop (`clienttype=8`)." -> "Windows PC desktop."
 *   "Standard VIP (`1`, `vip_member` active)." -> "Standard VIP (`vip_member` active)."
 */
export function cleanEnumDesc(desc: string, value: string): string {
  const v = value.trim();
  if (!v) return desc;
  const ev = escRegex(v);
  let out = desc.replace(
    new RegExp(`\\s*\\(\\s*\`?(?:[a-zA-Z0-9_-]+=)?"?${ev}"?\`?\\s*\\)`, "g"),
    ""
  );
  out = out.replace(
    new RegExp(`\\(\\s*\`?(?:[a-zA-Z0-9_-]+=)?"?${ev}"?\`?\\s*,\\s*`, "g"),
    "("
  );
  return tidyPunctuation(out);
}

/**
 * Strips redundant (`param_name`) and (`param_name=value`) echoes from parameter descriptions.
 */
export function cleanParamDesc(
  desc: string,
  name: string,
  fixedValue?: string
): string {
  const n = name.trim();
  if (!n) return desc;
  const en = escRegex(n);
  let out = desc.replace(new RegExp(`\\s*\\(\\s*\`?${en}\`?\\s*\\)`, "g"), "");
  if (fixedValue !== undefined) {
    const ev = escRegex(fixedValue.trim());
    out = out.replace(
      new RegExp(`\\s*\\(\\s*\`?${en}=${ev}\`?\\s*\\)`, "g"),
      ""
    );
  }
  return tidyPunctuation(out);
}

/**
 * Strips redundant (`field_name`) echoes from JSON Schema property descriptions.
 */
export function cleanFieldDesc(desc: string, fieldName: string): string {
  const f = fieldName.trim();
  if (!f) return desc;
  const ef = escRegex(f);
  const out = desc.replace(
    new RegExp(`\\s*\\(\\s*\`?${ef}\`?\\s*\\)`, "g"),
    ""
  );
  return tidyPunctuation(out);
}

/**
 * Strips redundant (`/api/path`) echoes from endpoint summaries when the path is already displayed.
 */
export function cleanEndpointSummary(summary: string, path: string): string {
  const p = path.trim();
  if (!p) return summary;
  const ep = escRegex(p);
  const out = summary.replace(
    new RegExp(`\\s*\\(\\s*\`?${ep}(?:\\?[^\`\\)\\s]*)?\`?\\s*\\)`, "g"),
    ""
  );
  return tidyPunctuation(out);
}
