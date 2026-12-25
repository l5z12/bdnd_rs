import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import { App } from "./App";
import { loadEmbeddedSpec } from "./lib/spec";
import type { ProtocolSpec } from "./types/spec";

async function boot() {
  const rootEl = document.getElementById("root")!;
  const baseAttr = rootEl.dataset.apidocBase || ".";
  const normalizedBase = baseAttr.endsWith("/") ? baseAttr : `${baseAttr}/`;
  const siteRootUrl = new URL(normalizedBase, window.location.href);
  const staticRoute = rootEl.dataset.apidocRoute || "";

  let spec = loadEmbeddedSpec();

  if (!spec) {
    try {
      const specUrl = new URL("spec.json", siteRootUrl).href;
      const res = await fetch(specUrl);
      if (res.ok) spec = (await res.json()) as ProtocolSpec;
    } catch {
      // ignore (e.g. file:// CORS block)
    }
  }

  if (!spec) {
    // Preserve pre-rendered static HTML when opened offline via file:// without fetch access.
    if (rootEl.children.length > 0) return;
    rootEl.innerHTML = `<div style="padding:32px;font-family:system-ui,sans-serif;color:#71717a">No embedded <code>apidoc-spec</code> JSON found. Run the docs generator or place <code>spec.json</code> in <code>public/</code> for dev mode.</div>`;
    return;
  }

  document.body.classList.add("apidoc-spa");
  createRoot(rootEl).render(
    <StrictMode>
      <App
        spec={spec}
        siteRootUrl={siteRootUrl.href}
        initialRoute={staticRoute}
      />
    </StrictMode>
  );
}

boot();
