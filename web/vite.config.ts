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
      output: {
        // Vendor code and each class's data get their own files, so a code change does not re-download the data.
        manualChunks(id) {
          const data = /\/data\/([a-z_]+)\/(class|talents)\.json/.exec(id);
          if (data) return `class-${data[1]}`;
          if (id.includes("/data/raids.json") || id.includes("/data/buffs.json")) return "fights";
          if (id.includes("node_modules/react")) return "react";
          if (id.includes("node_modules/lucide-react")) return "icons";
        },
      },
      // lucide-react marks its modules "use client" for React Server Components; this app has none.
      onwarn(warning, warn) {
        if (warning.code === "MODULE_LEVEL_DIRECTIVE" && warning.message.includes("use client")) return;
        warn(warning);
      },
    },
  },
});
