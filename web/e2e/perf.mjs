// Page load and first simulation in Chromium against `vite preview` (`npm run build` first): `node e2e/perf.mjs [runs]`.
// Prints the median of N cold-cache runs, on a desktop CPU and with 4x CPU throttling: time to first render
// (the Simulate button), time to first result (click until "fights in"), the engine's own time, and the DPS shown.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");
const runs = Number(process.argv[2] ?? 5);
const url = "http://127.0.0.1:4183/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4183", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
const median = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
try {
  for (let i = 0; ; i++) {
    try { const p = await browser.newPage(); await p.goto(url); await p.close(); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  for (const [label, rate] of [["desktop", 1], ["4x CPU", 4]]) {
    const rows = [];
    for (let i = 0; i < runs; i++) {
      const ctx = await browser.newContext({ deviceScaleFactor: 1, viewport: { width: 1280, height: 900 } });
      const page = await ctx.newPage();
      await (await ctx.newCDPSession(page)).send("Emulation.setCPUThrottlingRate", { rate });
      const t0 = Date.now();
      await page.goto(url, { waitUntil: "commit" });
      const button = page.getByRole("button", { name: "Simulate" });
      await button.waitFor();
      const render = Date.now() - t0;
      const t1 = Date.now();
      await button.click();
      await page.waitForFunction(() => /fights in/.test(document.querySelector(".runbox small")?.textContent ?? ""), null, { timeout: 120000 });
      const result = Date.now() - t1;
      const note = await page.locator(".runbox small").innerText();
      const dps = await page.locator(".summary .value").innerText();
      rows.push({ render, result, note, dps });
      await ctx.close();
    }
    console.log(`${label}: first render ${median(rows.map((r) => r.render))} ms, ` +
      `first result ${median(rows.map((r) => r.result))} ms after click, "${rows[0].note}", DPS ${rows[0].dps}`);
  }
} finally {
  await browser.close();
  try { process.kill(-server.pid); } catch {}
}
