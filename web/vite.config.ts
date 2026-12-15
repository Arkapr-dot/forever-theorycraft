import { defineConfig } from "vite";

// Relative base so the build works on GitHub Pages under any repo path.
export default defineConfig({
  base: "./",
  server: { fs: { allow: [".."] } },
  // The engine worker (src/engine.worker.ts) is an ES module.
  worker: { format: "es" },
});
