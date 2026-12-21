// The Characters page (`npm run e2e` after `npm run build`): two characters keep their own
// build and DPS across switches and a reload; a build file is imported, a bad one refused;
// a copy is made and deleted.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");

const STORE = "forever-theorycraft:characters";
const url = "http://127.0.0.1:4181/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4181", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  await page.evaluate(() => localStorage.clear());
  await page.reload();
  const store = () => page.evaluate((s) => JSON.parse(localStorage.getItem(s)), STORE);
  const open = async () => { const s = await store(); return s.list.find((e) => e.id === s.open); };
  /** Simulates the open character and returns the DPS it stored. */
  const simulate = async () => {
    const before = (await open()).id;
    await page.getByRole("button", { name: "Simulate", exact: true }).click();
    await page.waitForFunction(([s, id]) => JSON.parse(localStorage.getItem(s)).list.find((e) => e.id === id)?.dps !== undefined, [STORE, before]);
    return (await open()).dps;
  };
  const pageNav = (name) => page.getByRole("navigation", { name: "Pages" }).getByRole("button", { name });

  // The first character, then a second one made a rogue.
  const first = await open();
  const firstDps = await simulate();
  await page.getByLabel("Saved characters").selectOption({ label: "+ New character…" });
  await page.getByRole("dialog").getByLabel("Name").fill("Second");
  await page.getByRole("dialog").getByLabel("Class").selectOption("rogue");
  await page.getByRole("button", { name: "Create" }).click();
  assert.equal((await store()).list.length, 2);
  const second = await open();
  assert.notEqual(second.id, first.id);
  assert.equal(second.build.class, "rogue");
  const secondDps = await simulate();

  // Switching keeps each build; a reload keeps both, and the same DPS comes back.
  await page.getByLabel("Open character").selectOption(first.id);
  assert.equal((await open()).build.class, first.build.class);
  await page.reload();
  const kept = await store();
  assert.equal(kept.open, first.id);
  assert.deepEqual(kept.list.map((e) => e.id), [first.id, second.id]);
  assert.equal(await simulate(), firstDps);
  await page.getByLabel("Open character").selectOption(second.id);
  assert.equal(await simulate(), secondDps);
  assert.equal((await open()).build.class, "rogue");

  // Import a build file as the CLI reads it; refuse one with an unknown class.
  await pageNav("Characters").click();
  const file = {
    version: 2, class: "rogue", name: "Imported Rogue", race: "night_elf", level: 60,
    talents: { precision: 3 }, gear: { "Main Hand": 280021, "Off Hand": 18392 }, buffs: ["sunder_armor"],
    rotation: ["slice_and_dice", "sinister_strike", "eviscerate"], min_combo_points: { eviscerate: 4 },
    fight: { duration_seconds: 120, target_armor: 3731, iterations: 100, seed: 3 },
  };
  const input = page.getByLabel("Import a build file");
  await input.setInputFiles({ name: "rogue.json", mimeType: "application/json", buffer: Buffer.from(JSON.stringify(file)) });
  await page.getByRole("heading", { name: "Imported Rogue" }).waitFor();
  const imported = (await store()).list.at(-1).build;
  assert.deepEqual(imported.gear, file.gear);
  assert.deepEqual(imported.buffs, file.buffs);
  assert.deepEqual(imported.min_combo_points, file.min_combo_points);
  await input.setInputFiles({ name: "bad.json", mimeType: "application/json", buffer: Buffer.from('{"class":"bard"}') });
  await page.getByRole("alert").filter({ hasText: 'Unknown class "bard"' }).waitFor();
  assert.equal((await store()).list.length, 3);

  // A copy goes right after the original and can be deleted after a confirmation.
  await page.getByRole("button", { name: "Duplicate Imported Rogue" }).click();
  assert.deepEqual((await store()).list.map((e) => e.build.name).slice(-2), ["Imported Rogue", "Imported Rogue (copy)"]);
  page.once("dialog", (d) => d.accept());
  await page.getByRole("button", { name: "Delete Imported Rogue (copy)" }).click();
  assert.equal((await store()).list.length, 3);
  console.log("characters: ok");
} finally {
  await browser.close();
  process.kill(-server.pid);
}
