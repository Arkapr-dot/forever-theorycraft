import { defineConfig } from "vite";

// Relative base so the build works on GitHub Pages under any repo path.
export default defineConfig({
  base: "./",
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
