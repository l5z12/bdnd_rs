import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import { App } from "./App";
import { loadEmbeddedSpec } from "./lib/spec";
import type { ProtocolSpec } from "./types/spec";

async function boot() {
  const rootEl = document.getElementById("root")!;
  let spec = loadEmbeddedSpec();

  if (!spec) {
    try {
      const res = await fetch("/spec.json");
      if (res.ok) spec = (await res.json()) as ProtocolSpec;
    } catch {
      // ignore
    }
  }

  if (!spec) {
    rootEl.innerHTML = `<div style="padding:32px;font-family:system-ui,sans-serif;color:#71717a">No embedded <code>apidoc-spec</code> JSON found. Run the docs generator or place <code>spec.json</code> in <code>public/</code> for dev mode.</div>`;
    return;
  }

  createRoot(rootEl).render(
    <StrictMode>
      <App spec={spec} />
    </StrictMode>
  );
}

boot();
