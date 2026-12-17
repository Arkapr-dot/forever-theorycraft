// The role on a fight with adds (`npm run build` first): each role gives its own DPS,
// a reload keeps it, and an older save that optimized for boss damage opens as "Ignore adds".
// The Fight | Active switch divides by the active time, survives a reload, and hides
// on a fight with nothing but the boss.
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
  await page.getByLabel("Raid").selectOption({ label: "Hyjal Summit" });
  await page.getByRole("button", { name: /^Boss:/ }).click();
  // The boss menu lists the chosen raid's bosses only, drawn above the tabs below it.
  assert.equal(await page.locator(".bosspop").getByText(/Chillhowl/).count(), 0, "no other raid's bosses in the menu");
  const kathris = page.getByRole("button", { name: /Kathris the Haunted/ });
  const box = await kathris.boundingBox();
  assert.ok(await page.evaluate(([x, y]) => !!document.elementFromPoint(x, y)?.closest(".bosspop"), [box.x + box.width / 2, box.y + box.height / 2]), "the boss menu is on top");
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
  // Kathris cannot be hit while the souls are up, so every role attacks them then: boss
  // first and adds first are the same fights, and ignoring adds leaves the souls uncounted.
  const n = (s) => parseFloat(s);
  assert.equal(dps.boss, dps.adds, `no idle time with the boss first: ${JSON.stringify(dps)}`);
  assert.ok(n(dps.ignore) < n(dps.boss), `ignoring adds counts the boss alone: ${JSON.stringify(dps)}`);
  assert.match(dps.adds, /total DPS/);
  assert.match(dps.ignore, /boss DPS/);

  // Fight | Active: the active time leaves out the waves, so the number is higher.
  const basis = page.getByRole("group", { name: "DPS over" });
  const fightDps = n(await page.locator(".summary .value").innerText());
  await basis.getByRole("button", { name: "Active" }).click();
  const activeText = await page.locator(".summary .value").innerText();
  assert.ok(n(activeText) > fightDps, `active ${activeText} above fight ${fightDps}`);
  assert.match(activeText, /active/);
  await page.reload();
  await run();
  assert.equal(await basis.getByRole("button", { name: "Active" }).getAttribute("aria-pressed"), "true", "a reload keeps the basis");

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

  // A custom target with no windows: nothing is lost, so there is no switch.
  await page.getByLabel("Raid").selectOption({ label: "Custom target" });
  await run();
  assert.equal(await page.getByRole("group", { name: "DPS over" }).count(), 0, "no switch without downtime");
  // Picking Onyxia after that run keeps the chart on the simulated fight: no flight phase.
  await page.getByLabel("Raid").selectOption({ label: "Onyxia's Lair" });
  assert.equal(await page.locator(".chart svg text", { hasText: "Flight" }).count(), 0, "the chart keeps the simulated boss's phases");
  await run();
  assert.equal(await page.locator(".chart svg text", { hasText: "Flight" }).count(), 1, "Onyxia's flight shows once simulated");
  console.log("roles: ok", JSON.stringify(dps));
} finally {
  await browser.close();
  process.kill(-server.pid);
}
