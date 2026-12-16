// A saved build keeps every setting across a reload (`npm run e2e` after `npm run build`).
// Version 2 saves keep a talent ability the user took out; version 1 saves get it back.
// Each build is stored the old way (one saved character), so the move into the list of
// characters is tested too.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

// Playwright is installed globally (CommonJS lookup finds it), not as a dependency.
const { chromium } = createRequire(import.meta.url)("playwright");

const KEY = "forever-theorycraft:character";
const STORE = "forever-theorycraft:characters";
const url = "http://127.0.0.1:4179/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4179", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  /** Saves `c` as the old single save, reloads, and returns the open character's build. */
  const reload = async (c) => {
    await page.evaluate(([k, s, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, STORE, JSON.stringify(c)]);
    await page.reload();
    await page.waitForFunction((s) => localStorage.getItem(s) !== null, STORE);
    const store = await page.evaluate((s) => JSON.parse(localStorage.getItem(s)), STORE);
    assert.equal(store.list.length, 1, "the old save becomes the only character");
    return store.list[0].build;
  };

  const rogue = await reload({ class: "rogue", race: "human", level: 60, version: 2 });
  const taken = ["hemorrhage", "ghostly_strike", "blade_flurry", "adrenaline_rush", "cold_blood"].find((id) => rogue.rotation.includes(id));
  assert.ok(taken, "the default rogue has a talent ability in its rotation");
  const settings = {
    rotation_conditions: { eviscerate: { min_energy: 50 } },
    ability_ranks: { eviscerate: 56 },
    min_combo_points: { eviscerate: 4 },
  };
  const edited = { ...rogue, ...settings, rotation: rogue.rotation.filter((id) => id !== taken) };

  const v2 = await reload(edited);
  assert.equal(v2.version, 2);
  assert.ok(!v2.rotation.includes(taken), `${taken} stays out of a version 2 save`);
  for (const [k, v] of Object.entries(settings)) assert.deepEqual(v2[k], v, `${k} survives a reload`);

  const { version: _v, ...old } = edited;
  const v1 = await reload(old);
  assert.equal(v1.version, 2, "a version 1 save is upgraded");
  assert.ok(v1.rotation.includes(taken), `${taken} is added to a version 1 save`);
  for (const [k, v] of Object.entries(settings)) assert.deepEqual(v1[k], v, `${k} survives the upgrade`);

  const raced = await reload({ ...edited, race: "night_elf" });
  assert.deepEqual(raced.rotation_conditions, settings.rotation_conditions, "a race change keeps the conditions");
  console.log("save-reload: ok");
} finally {
  await browser.close();
  process.kill(-server.pid); // npx and the Vite server it started
}
