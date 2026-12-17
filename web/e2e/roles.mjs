// The role on a fight with adds (`npm run build` first): each role gives its own DPS,
// a reload keeps it, and an older save that optimized for boss damage opens as "Ignore adds".
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");

const KEY = "forever-theorycraft:character";
const STORE = "forever-theorycraft:characters";
const url = "http://127.0.0.1:4180/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4180", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  await page.evaluate(([k, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, JSON.stringify({ class: "rogue", race: "human", level: 60, version: 2 })]);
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
  const dps = {};
  for (const r of ["boss", "adds", "ignore"]) {
    await role.selectOption(r);
    dps[r] = await run();
  }
  // The souls stand away from Kathris: only "adds first" deals damage to them, and while
  // they are up Kathris cannot be hit, so it is the highest. A rogue hits nothing else in reach.
  const n = (s) => parseFloat(s);
  assert.ok(n(dps.adds) > n(dps.boss), `adds first counts the souls: ${JSON.stringify(dps)}`);
  assert.equal(dps.ignore, dps.boss, "nothing in reach: ignoring adds changes nothing");
  assert.match(dps.adds, /total DPS/);

  await role.selectOption("adds");
  await page.waitForFunction((s) => JSON.parse(localStorage.getItem(s) ?? "{}").list?.[0]?.build?.fight?.adds === "focus", STORE);
  await page.reload();
  assert.equal(await page.getByLabel("Role on adds").inputValue(), "adds", "a reload keeps the role");

  // An older save: one character, its fight optimized for boss damage, no add plan.
  const build = await page.evaluate((s) => JSON.parse(localStorage.getItem(s)).list[0].build, STORE);
  const { adds: _a, ...fight } = build.fight;
  await page.evaluate(([k, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, JSON.stringify({ ...build, fight: { ...fight, goal: "boss" } })]);
  await page.reload();
  assert.equal(await page.getByLabel("Role on adds").inputValue(), "ignore", "an old boss-damage save opens as ignore adds");
  console.log("roles: ok", JSON.stringify(dps));
} finally {
  await browser.close();
  process.kill(-server.pid);
}
