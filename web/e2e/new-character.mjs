// The new-character flow (`npm run build` first): the saved-characters dropdown opens a dialog; Create needs a name;
// the race list follows the class; the note is stored and shown; an old save without a note still loads.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");

const STORE = "forever-theorycraft:characters";
const url = "http://127.0.0.1:4182/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4182", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  // An old save: no note, no store.
  await page.evaluate(() => { localStorage.clear(); localStorage.setItem("forever-theorycraft:character", JSON.stringify({ class: "rogue", race: "human", level: 60, version: 2 })); });
  await page.reload();
  const store = () => page.evaluate((s) => JSON.parse(localStorage.getItem(s)), STORE);
  assert.equal((await store()).list[0].build.class, "rogue");
  assert.equal((await store()).list[0].build.spec_note, undefined);
  assert.ok(await page.getByText("Rogue · beta", { exact: false }).first().isVisible(), "the class shows its version");

  await page.getByLabel("Saved characters").selectOption({ label: "+ New character…" });
  const dlg = page.getByRole("dialog");
  const create = dlg.getByRole("button", { name: "Create" });
  assert.ok(await create.isDisabled(), "Create waits for a name");
  await dlg.getByLabel("Class").selectOption("warrior");
  const races = await dlg.getByLabel("Race").locator("option").allTextContents();
  await dlg.getByLabel("Class").selectOption("hunter");
  const hunterRaces = await dlg.getByLabel("Race").locator("option").allTextContents();
  assert.ok(races.length > 0 && hunterRaces.length > 0 && races.join() !== hunterRaces.join(), "the race list follows the class");
  await dlg.getByLabel("Class").selectOption("warrior");
  await dlg.getByLabel("Name").fill("Tank Alt");
  await dlg.getByLabel("Talent specialization").fill("Arms 31/20/0");
  assert.ok(await create.isEnabled());
  await create.click();
  const s = await store();
  const made = s.list.find((e) => e.id === s.open).build;
  assert.equal(s.list.length, 2);
  assert.equal(made.name, "Tank Alt");
  assert.equal(made.class, "warrior");
  assert.equal(made.spec_note, "Arms 31/20/0");
  await page.getByText("Arms 31/20/0").waitFor();
  await page.screenshot({ path: process.env.SHOT ? `${process.env.SHOT}-390.png` : undefined, fullPage: false });
  // The note does not break the simulation.
  await page.getByRole("button", { name: "Simulate", exact: true }).first().click();
  await page.waitForFunction((k) => { const s = JSON.parse(localStorage.getItem(k)); return s.list.find((e) => e.id === s.open).dps > 0; }, STORE);
  console.log("new-character: ok");
} finally {
  await browser.close();
  process.kill(-server.pid);
}
