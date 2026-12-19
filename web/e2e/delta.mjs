// The DPS change against the previous run (`npm run build` first): none on a first run,
// shown after a change to the same character and boss, restorable, and gone on another boss.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");

const KEY = "forever-theorycraft:character";
const url = "http://127.0.0.1:4182/";
const shots = process.env.SHOTS;
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4182", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage(process.env.NARROW ? { viewport: { width: 390, height: 800 } } : {});
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  await page.evaluate(([k, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, JSON.stringify({ class: "rogue", race: "human", level: 60, version: 2 })]);
  await page.reload();

  const run = async () => {
    await page.getByRole("button", { name: "Simulate" }).click();
    await page.waitForFunction(() => /fights in/.test(document.querySelector(".runbox small")?.textContent ?? ""), null, { timeout: 120000 });
    return parseFloat(await page.locator(".summary .value").innerText());
  };
  const delta = page.locator(".summary .delta");
  const restore = page.getByRole("button", { name: /^Restore better setup/ });
  const level = page.getByLabel("Level");

  const first = await run();
  assert.equal(await delta.count(), 0, "no delta on a first run");

  await level.fill("50");
  await level.blur();
  const second = await run();
  assert.ok(second < first, `a lower level does less: ${second} vs ${first}`);
  assert.match(await delta.innerText(), /^-\d+\.\d \(-\d+\.\d%\)$/);
  assert.equal(await delta.getAttribute("title"), "vs previous run");
  assert.match(await restore.innerText(), new RegExp(`previous, ${first.toFixed(1)}`));
  if (shots) await page.screenshot({ path: `${shots}/delta-down${process.env.NARROW ? "-390" : ""}.png` });

  await restore.click();
  assert.equal(await level.inputValue(), "60", "restore puts the previous setup back");
  assert.equal(await restore.count(), 0, "the button leaves after use");

  // Running it again: the 60 run against the 50 run is a gain, and no button is offered.
  await run();
  assert.match(await delta.innerText(), /^\+\d+\.\d \(\+\d+\.\d%\)$/);
  assert.equal(await restore.count(), 0, "the current run is the better one");
  if (shots) await page.screenshot({ path: `${shots}/delta-up${process.env.NARROW ? "-390" : ""}.png` });

  // Another boss: the runs no longer compare.
  await page.getByLabel("Raid").selectOption({ label: "Hyjal Summit" });
  await run();
  assert.equal(await delta.count(), 0, "no delta on a different boss");
  assert.equal(await restore.count(), 0);
  console.log("delta: ok");
} finally {
  await browser.close();
  process.kill(-server.pid);
}
