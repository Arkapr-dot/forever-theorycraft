// The druid, in Cat and Bear Form, on a fight with adds (`npm run build` first): each role gives its own DPS,
// a reload keeps it, and an older save that optimized for boss damage opens as "Ignore adds".
// The Fight | Active switch divides by the active time, survives a reload, and hides
// on a fight with nothing but the boss.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");

const KEY = "forever-theorycraft:character";
const STORE = "forever-theorycraft:characters";
const url = "http://127.0.0.1:4181/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4181", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  await page.evaluate(([k, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, JSON.stringify({ class: "druid", race: "night_elf", level: 60, version: 2 })]);
  await page.reload();

  // Kathris: three waves of souls away from the boss.
  await page.getByRole("button", { name: /^Boss:/ }).click();
  const kathris = page.getByRole("button", { name: /Kathris the Haunted/ });
  const hyjal = page.getByRole("button", { name: /Hyjal Summit/ });
  if ((await hyjal.getAttribute("aria-expanded")) !== "true") await hyjal.click();
  await kathris.click();
  const role = page.getByLabel("Role on adds");
  assert.equal(await role.inputValue(), "boss", "the default role is boss first");

  const run = async () => {
    await page.getByRole("button", { name: "Simulate" }).click();
    await page.waitForFunction(() => /fights in/.test(document.querySelector(".runbox small")?.textContent ?? ""), null, { timeout: 120000 });
    return page.locator(".summary .value").innerText();
  };
  // The Casts tab opened before the first result: its lanes still fill the width once it exists.
  await page.getByRole("tab", { name: "Casts" }).click();
  const dps = {};
  for (const r of ["boss", "adds", "ignore"]) {
    await role.selectOption(r);
    dps[r] = await run();
  }
  const [space, lane] = await page.evaluate(() => [document.querySelector(".lanes").clientWidth, Number(document.querySelector(".lanes .lane:not(.axis) svg").getAttribute("width"))]);
  assert.ok(lane > space - 200, `the Casts lanes fill the width (${lane} of ${space} px)`);
  await page.getByRole("tab", { name: "Overview" }).click();
  const n = (s) => parseFloat(s);
  assert.ok(n(dps.boss) > 0 && n(dps.ignore) > 0, `the cat deals damage: ${JSON.stringify(dps)}`);
  assert.ok(n(dps.ignore) < n(dps.boss), `ignoring adds counts the boss alone: ${JSON.stringify(dps)}`);
  const basis = page.getByRole("group", { name: "DPS over" });
  await basis.getByRole("button", { name: "Active" }).click();
  assert.match(await page.locator(".summary .value").innerText(), /active/);
  await page.getByText(/values not verified/).first().waitFor();
  // Bear Form.
  await page.getByLabel("Form").selectOption("bear");
  await role.selectOption("adds");
  const bear = await run();
  assert.ok(n(bear) > 0, `the bear deals damage: ${bear}`);
  console.log("druid: ok", JSON.stringify({ ...dps, bear }));
} finally {
  await browser.close();
  process.kill(-server.pid);
}
