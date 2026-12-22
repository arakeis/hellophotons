import { fileURLToPath } from "node:url";
import { defineConfig, searchForWorkspaceRoot } from "vite";
import { dependencyCreditsPlugin } from "./dependency-credits.mjs";

// Configuration recommandée par Tauri : port fixe, pas d'écran effacé pour garder les erreurs Rust visibles.
export default defineConfig({
  plugins: [dependencyCreditsPlugin()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
    fs: { allow: [searchForWorkspaceRoot(process.cwd()), fileURLToPath(new URL("../docs/fiches", import.meta.url))] },
  },
  build: {
    target: "safari15",
    outDir: "dist",
    rollupOptions: { output: { manualChunks: { "wiki-markdown": ["markdown-it", "katex"] } } },
  },
});
