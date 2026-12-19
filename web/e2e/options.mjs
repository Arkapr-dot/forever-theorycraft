// Class options on the card (`npm run build` first): a warrior's stance and boss attacks, a warlock's demon and a
// Moonkin druid each reach the engine and give damage; a Moonkin shows spell power, not attack power.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");
const KEY = "forever-theorycraft:character";
const url = "http://127.0.0.1:4182/";
const server = spawn("npx", ["vite", "preview", "--host", "127.0.0.1", "--port", "4182", "--strictPort"], { stdio: "ignore", detached: true });
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  for (let i = 0; ; i++) {
    try { await page.goto(url); break; } catch (e) { if (i > 50) throw e; await new Promise((r) => setTimeout(r, 200)); }
  }
  const start = async (cls, race) => {
    await page.evaluate(([k, v]) => { localStorage.clear(); localStorage.setItem(k, v); }, [KEY, JSON.stringify({ class: cls, race, level: 60, version: 2 })]);
    await page.reload();
  };
  const run = async () => {
    await page.getByRole("button", { name: "Simulate" }).click();
    await page.waitForFunction(() => /fights in/.test(document.querySelector(".runbox small")?.textContent ?? ""), null, { timeout: 120000 });
    return parseFloat(await page.locator(".summary .value").innerText());
  };

  await start("warrior", "orc");
  await page.getByLabel("Stance").selectOption("battle");
  await page.getByLabel("Boss attacks", { exact: true }).check();
  await page.getByLabel("Boss attack interval").fill("1.5");
  assert.ok((await run()) > 0, "the warrior deals damage");
  await page.reload();
  assert.equal(await page.getByLabel("Stance").inputValue(), "battle", "the stance survives a reload");
  assert.equal(await page.getByLabel("Boss attack interval").inputValue(), "1.5", "boss attacks survive a reload");

  await start("warlock", "human");
  await page.getByLabel("Demon", { exact: true }).selectOption("succubus");
  assert.ok((await run()) > 0, "the warlock deals damage");
  assert.ok(await page.getByText("Spell power").first().isVisible(), "a warlock shows spell power");

  await start("druid", "night_elf");
  assert.ok(await page.getByText("Attack power").first().isVisible(), "a cat shows attack power");
  await page.getByRole("button", { name: "Moonkin" }).click();
  assert.ok(await page.getByText("Spell power").first().isVisible(), "a Moonkin shows spell power");
  assert.ok((await run()) > 0, "the Moonkin deals damage");
  console.log("options e2e ok");
} finally {
  await browser.close();
  try { process.kill(-server.pid); } catch {}
}
