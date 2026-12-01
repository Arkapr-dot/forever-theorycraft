// Exercise the installed Windows application on the ephemeral CI account.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, existsSync } from "node:fs";
import { get } from "node:http";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { chromium } from "playwright-core";

if (
  process.platform !== "win32" ||
  !process.env.INSTALLED_APP ||
  process.env.GITHUB_ACTIONS !== "true"
)
  throw Error(
    "Run this smoke test against the installed application on the Windows CI runner.",
  );
const remote = new Set();
const errors = [];
let child, exited, browser;

async function start() {
  const listener = createServer();
  listener.listen(0, "127.0.0.1");
  await once(listener, "listening");
  const port = listener.address().port;
  await new Promise(resolve => listener.close(resolve));
  const folder = mkdtempSync(join(tmpdir(), "forever-webview-"));
  const endpoint = "http://127.0.0.1:" + port;
  child = spawn(process.env.INSTALLED_APP, [], {
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: folder,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
        "--remote-debugging-port=" + port + " --disable-background-networking",
    },
    stdio: "inherit",
  });
  exited = once(child, "exit");
  let socket;
  for (let i = 0; i < 240 && !socket; i++) {
    if (child.exitCode !== null)
      throw Error(
        "Application exited before opening a window: " + child.exitCode,
      );
    // Contact loopback directly even when the runner has an HTTP proxy.
    socket = await new Promise(resolve => {
      const request = get(endpoint + "/json/version", {agent: false}, res => {
        let body = "";
        res.on("data", data => { body += data; });
        res.on("end", () => {
          try { resolve(JSON.parse(body).webSocketDebuggerUrl); }
          catch { resolve(undefined); }
        });
      });
      request.setTimeout(800, () => request.destroy());
      request.on("error", () => resolve(undefined));
    });
    if (!socket) await delay(250);
  }
  if (!socket) {
    const info = execFileSync("powershell.exe", ["-NoProfile", "-Command",
      "Get-Process -Id " + child.pid + " | Select-Object ProcessName,MainWindowTitle,Responding | Format-List; " +
      "(Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Measure-Object).Count"], {encoding:"utf8"});
    throw Error("WebView2 never opened its test endpoint. Browser data created: " +
      existsSync(join(folder,"EBWebView")) + ". Window and WebView2 process count: " + info);
  }
  browser = await chromium.connectOverCDP(socket, {timeout: 20000});
  const context = browser.contexts()[0];
  const page = context.pages()[0] ?? (await context.waitForEvent("page"));
  page.setDefaultTimeout(15000);
  page.on("pageerror", (e) => errors.push(e.message));
  // Permit only packaged assets and Tauri IPC. Any renderer request to the internet fails the test.
  await context.route(/^https?:\/\//, (route) => {
    const host = new URL(route.request().url()).hostname;
    if (["tauri.localhost", "ipc.localhost"].includes(host))
      return route.continue();
    remote.add(host);
    return route.abort();
  });
  await page.waitForURL(/tauri\.localhost/);
  await page.reload();
  await page.getByRole("heading", { name: "Character library" }).waitFor();
  return page;
}

async function windowClose() {
  const pid = child.pid;
  assert(Number.isInteger(pid));
  execFileSync("powershell.exe", [
    "-NoProfile",
    "-NonInteractive",
    "-Command",
    "if (!(Get-Process -Id " + pid + ").CloseMainWindow()) { exit 1 }",
  ]);
}
async function closed() {
  let timer;
  try {
    await Promise.race([
      exited,
      new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error("Window did not close.")), 15000);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
  child = undefined;
  await browser.close().catch(() => {});
}

try {
  let page = await start();
  await page
    .getByRole("button", { name: "Create character", exact: true })
    .click();
  await page.getByLabel("Character name").fill("Acceptance sheet");
  await page.getByRole("button", { name: "Cancel", exact: true }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => document.activeElement?.textContent?.trim() === "Cancel");
  await page.getByLabel("Race", { exact: true }).fill("Manual ancestry");
  await page.getByLabel("Class", { exact: true }).fill("Hybrid");
  await page.getByLabel("Level", { exact: true }).fill("44");
  await page
    .getByRole("textbox", { name: "Critical strike value", exact: true })
    .fill("0.00");
  await page.getByLabel("Game build").fill("observed-test-build");
  await page.getByLabel("Buff state").selectOption("buffed");
  await page.getByLabel("Active buffs").fill("Test observation");
  await page.getByRole("button", { name: "Save character" }).click();
  await page.getByText("Acceptance sheet", { exact: true }).waitFor();
  await windowClose();
  await closed();

  page = await start();
  await page.getByText("Acceptance sheet", { exact: true }).click();
  assert.equal(
    await page
      .getByLabel("Critical strike value", { exact: true })
      .inputValue(),
    "0.00",
  );
  assert.equal(
    await page.getByLabel("Critical strike unit", { exact: true }).inputValue(),
    "%",
  );
  assert.equal(
    await page.getByLabel("Maximum mana value", { exact: true }).inputValue(),
    "",
  );
  assert.equal(
    await page.getByLabel("Active buffs").inputValue(),
    "Test observation",
  );
  assert.equal(await page.getByLabel("Buff state").inputValue(), "buffed");
  assert.equal(
    await page.getByLabel("Game build").inputValue(),
    "observed-test-build",
  );
  await page.getByLabel("Character name").fill("Edited acceptance sheet");
  await windowClose();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Keep working" })
    .click();
  await page.getByRole("button", { name: "Save character" }).click();
  await page
    .getByRole("button", {
      name: "Duplicate Edited acceptance sheet",
      exact: true,
    })
    .click();
  await page
    .getByRole("button", {
      name: "Delete Edited acceptance sheet (copy)",
      exact: true,
    })
    .click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Keep working" })
    .click();
  await page
    .getByRole("button", {
      name: "Delete Edited acceptance sheet (copy)",
      exact: true,
    })
    .click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Delete character" })
    .click();
  await page.getByText("1 character", { exact: true }).waitFor();
  await windowClose();
  await closed();
  assert.deepEqual([...remote], []);
  assert.deepEqual(errors, []);
  console.log(
    "Installed Windows app passed create, save, close, reopen, edit, duplicate and delete with external web requests blocked.",
  );
} finally {
  if (child && child.exitCode === null) child.kill();
  if (browser) await browser.close().catch(() => {});
}
