import path from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { viteSingleFile } from "vite-plugin-singlefile";

function apidocPlaceholdersPlugin(): Plugin {
  return {
    name: "apidoc-placeholders",
    enforce: "post",
    transformIndexHtml: {
      order: "post",
      handler(html, ctx) {
        if (!ctx.bundle) return html;
        const dataScripts = [
          `<script id="apidoc-spec" type="application/json">__APIDOC_SPEC_JSON__</script>`,
          `<script>/*__APIDOC_EXTRA_JS__*/</script>`,
        ].join("\n");
        return html.replace("<!--__APIDOC_INJECT__-->", dataScripts);
      },
    },
  };
}

export default defineConfig({
  plugins: [
    react(),
    tailwindcss(),
    viteSingleFile({ removeViteModuleLoader: true }),
    apidocPlaceholdersPlugin(),
  ],
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  build: {
    outDir: path.resolve(__dirname, "../src/assets"),
    emptyOutDir: false,
    assetsInlineLimit: 100_000_000,
    cssCodeSplit: false,
    target: "es2020",
  },
});
