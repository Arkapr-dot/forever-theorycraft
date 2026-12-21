import { readFileSync } from "node:fs";
import { defineConfig } from "vite";

const { version } = JSON.parse(readFileSync("package.json", "utf8")) as { version: string };

// Relative base so the build works on GitHub Pages under any repo path.
export default defineConfig({
  base: "./",
  define: { __APP_VERSION__: JSON.stringify(version) },
  server: { fs: { allow: [".."] } },
  // The engine worker (src/engine.worker.ts) is an ES module.
  worker: { format: "es" },
  build: {
    rollupOptions: {
      // lucide-react marks its modules "use client" for React Server Components; this app has none.
      onwarn(warning, warn) {
        if (warning.code === "MODULE_LEVEL_DIRECTIVE" && warning.message.includes("use client")) return;
        warn(warning);
      },
    },
  },
});
