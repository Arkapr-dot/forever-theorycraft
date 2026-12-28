// The Ideas tab (`npm run build` first): a search inside an idea gives two builds and a cost,
// the build can be used, a running search can be cancelled, and an own idea needs a rule.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");
const KEY = "forever-theorycraft:character";
const url = "http://127.0.0.1:4189/";
const shots = process.env.SHOTS;
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4189", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage(process.env.NARROW ? { viewport: { width: 390, height: 800 } } : { viewport: { width: 1280, height: 1000 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  // Few fights and a short fight: the test checks the page, not the numbers.
  await page.evaluate(([k, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, JSON.stringify({ class: "priest", race: "night_elf", level: 60, version: 2, boss: "custom", fight: { duration_seconds: 40, target_armor: 3731, iterations: 50, seed: 1 } })]);
  await page.reload();
  await page.getByRole("tab", { name: "Ideas" }).click();
  const find = page.getByRole("button", { name: /Find the build|Searching/ });

  // An own idea with no rule cannot run.
  await page.getByLabel("My own idea").check();
  assert.ok(await find.isDisabled());
  await page.locator(".idealist .cond", { hasText: "Main damage" }).locator("select").selectOption("holy");
  assert.ok(await find.isEnabled());

  // A ban is a rule of its own, and pressing it lifts it.
  await page.locator(".idealist .cond", { hasText: "Main damage" }).locator("select").selectOption("");
  await page.getByLabel("Never use an ability").selectOption("mind_blast");
  assert.ok(await find.isEnabled());
  if (shots) await page.screenshot({ path: `${shots}/ideas-own${process.env.NARROW ? "-390" : ""}.png`, fullPage: true });
  await find.click();
  await page.locator(".ideas .found").waitFor({ timeout: 280000 });
  assert.match(await page.locator(".ideas .foundhead strong").innerText(), /^no mind blast$/i);
  assert.doesNotMatch(await page.locator(".ideabuild").first().innerText(), /mind blast/i);
  await page.getByRole("button", { name: "Allow Mind blast again" }).click();
  assert.ok(await find.isDisabled());
  await page.getByRole("button", { name: "Dismiss" }).click();

  // Cancel frees the engine for the next job.
  await page.getByRole("radio", { name: /Holy priest DPS/ }).check();
  await find.click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { name: "Find the build" }).waitFor();
  assert.equal(await page.locator(".alert").count(), 0, "a cancelled search is not an error");

  if (process.env.GEAR) await page.getByRole("checkbox", { name: /Choose gear/ }).check();
  const started = Date.now();
  await find.click();
  const found = page.locator(".ideas .found");
  await found.waitFor({ timeout: 280000 });
  console.log(`search took ${((Date.now() - started) / 1000).toFixed(0)} s`);
  const dps = await found.locator(".ideabuild strong").allInnerTexts();
  assert.equal(dps.length, 2);
  assert.ok(parseFloat(dps[0]) <= parseFloat(dps[1]), `the idea costs DPS: ${dps}`);
  assert.match(await found.locator(".ideabuild dd").first().innerText(), /Holy \d+%/);
  if (shots) await page.screenshot({ path: `${shots}/ideas${process.env.NARROW ? "-390" : ""}.png`, fullPage: true });

  await page.getByRole("button", { name: "Use this build" }).click();
  await page.getByText("Applied to this character").waitFor();
  const saved = await page.evaluate(() => { const s = JSON.parse(localStorage.getItem("forever-theorycraft:characters") ?? "{}"); return s.list?.find((e) => e.id === s.open)?.build; });
  if (saved) assert.ok(Object.keys(saved.talents).length > 0);
  if (process.env.GEAR) assert.ok(Object.keys(saved.gear).length > 8);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth), false, "no sideways scroll");
  assert.deepEqual(errors, []);
  console.log("ideas: ok", dps.join(" / "));
} finally {
  await browser.close();
  process.kill(-server.pid);
}
