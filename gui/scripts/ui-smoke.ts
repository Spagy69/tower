// Smoke test of the UI in the browser preview (preview.html, mocked backend): every case loads,
// renders and passes its steps. Fails on page errors, console errors and visible "undefined",
// "NaN" or unfilled "{placeholder}" text. The cases grow with the pages (gui/TASKS.md).
//
//   npm run test:ui            in Chrome (Windows renders the app with Chromium)
//   npm run test:ui:webkit     in WebKit (macOS and Linux render the app with it)
//
// Chrome is the installed one (CHROME_PATH=/path/to/chrome overrides it);
// WebKit is Playwright's build: npx playwright-core install webkit.
//
// Node runs this file as it is (type stripping): erasable TypeScript only, no enums or
// parameter properties; svelte-check type-checks it with the rest (tsconfig.json).

import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { type Browser, type Page, chromium, webkit } from "playwright-core";
import { createServer } from "vite";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** One page load of the preview. */
interface Case {
  /** The preview's query string (its parameters select the mocked state). */
  query: string;
  /** Text the page shows once it has rendered. */
  ready: string;
  /** What to do then; each step waits for what it expects to see. */
  steps?: (page: Page) => Promise<void>;
}

const CASES: Case[] = [
  { query: "", ready: "kitchen" },
  { query: "nodes=0", ready: "No nodes yet" },
  { query: "gateway=searching", ready: "Plug the Radio Dongle into USB" },
  { query: "gateway=busy", ready: "Another program holds the Radio Dongle" },
  { query: "gateway=refused", ready: "cannot be the gateway" },
  { query: "gateway=lost", ready: "The gateway could not start" },
  { query: "link=mismatch", ready: "built from another version" },
  { query: "link=failed", ready: "Cannot reach the MQTT broker" },
  { query: "simulated=1", ready: "Simulated mode" },
  { query: "pairing=open", ready: "Waiting for a node" },
  { query: "pairing=joined", ready: "004321" },
  { query: "lang=cs", ready: "Spárovat uzel" },
  { query: "theme=dark&nodes=1", ready: "kitchen" },
  {
    query: "pairing=",
    ready: "Pair a node",
    steps: async (page) => {
      await page.getByRole("button", { name: "Pair a node" }).click();
      await page.getByRole("button", { name: "Open the window" }).click();
      await page.getByText("Waiting for a node").waitFor();
      await page.getByText("Node 0xcd34 joined").waitFor({ timeout: 8_000 });
      await page.getByRole("button", { name: "Keep" }).click();
      await page.locator('tr[data-addr="0x0000cd34"]').waitFor();
    },
  },
  {
    query: "nodes=2",
    ready: "kitchen",
    steps: async (page) => {
      await page.getByRole("button", { name: "kitchen" }).click();
      const input = page.getByRole("textbox", { name: "Name" });
      await input.fill("pantry");
      await input.press("Enter");
      await page.getByRole("button", { name: "pantry" }).waitFor();
      const row = page.locator('tr[data-addr="0x0000ab11"]');
      await row.getByRole("button", { name: "Remove" }).click();
      await page.getByText("Remove living room?").waitFor();
      await row.getByRole("button", { name: "Remove" }).click();
      await row.waitFor({ state: "detached" });
    },
  },
  {
    query: "nodes=1",
    ready: "kitchen",
    steps: async (page) => {
      await page.getByRole("button", { name: "Gateway log" }).click();
      await page.getByText("serial: opened").waitFor();
      await page.locator('[data-tab="rules"]').click();
      await page.getByText("Coming in a later version").waitFor();
    },
  },
  {
    query: "nodes=2&mqtt=",
    ready: "kitchen",
    steps: async (page) => {
      await page.locator('[data-tab="mqtt"]').click();
      await page.getByText("gateway/status", { exact: true }).waitFor();
      // The mock streams a message every 2 s; the first is the button's.
      await page.getByText("nodes/0x0000ab10/event/button").first().waitFor({ timeout: 6_000 });
      const filter = page.getByRole("searchbox", { name: "Filter" });
      await filter.fill("nodes/+/event/#");
      await page.getByText("gateway/status", { exact: true }).waitFor({ state: "detached" });
      await filter.fill("");
      // An open row stops following; what arrives meanwhile is counted, and a publish follows again.
      await page.locator(".row button.line").first().click();
      await page.locator('[data-action="newest"]').waitFor({ timeout: 6_000 });
      await page.getByRole("combobox", { name: "Topic" }).fill("tower/nodes/0x0000ab10/set/led");
      await page.getByRole("textbox", { name: "Payload" }).fill('{"value":true}');
      if (!(await page.getByRole("switch", { name: "Retain", exact: true }).isDisabled()))
        throw new Error("Retain is offered for a request topic");
      await page.getByRole("button", { name: "Publish", exact: true }).click();
      await page.getByText("Published", { exact: true }).waitFor();
      await page.locator('[data-action="newest"]').waitFor({ state: "detached" });
      await page.waitForFunction(() => {
        const list = document.querySelector(".list");
        return !!list && list.scrollHeight - list.scrollTop - list.clientHeight < 24;
      });
      const row = page.locator(".row", { hasText: "nodes/0x0000ab10/set/led" });
      await row.locator("button.line").click();
      await row.getByRole("button", { name: "Pin" }).click();
      await page.locator('.pin[data-topic="tower/nodes/0x0000ab10/set/led"]').waitFor();
      await page.locator('[data-action="pause"]').click();
      await page.locator('[data-action="resume"]').click();
    },
  },
  {
    query: "mqtt=empty",
    ready: "kitchen",
    steps: async (page) => {
      await page.locator('[data-tab="mqtt"]').click();
      await page.getByText("No messages yet").waitFor();
    },
  },
  {
    query: "lang=cs&mqtt=quiet&theme=dark",
    ready: "Spárovat uzel",
    steps: async (page) => {
      await page.locator('[data-tab="mqtt"]').click();
      await page.getByText("gateway/status", { exact: true }).waitFor();
      await page.getByRole("button", { name: "Publikovat", exact: true }).waitFor();
      await page.getByRole("radio", { name: "Do brány" }).click();
      await page.getByText("Filtru neodpovídá žádná zpráva.").waitFor();
    },
  },
];

/** Text that only a rendering bug puts on screen. */
const BAD_TEXT: RegExp[] = [/\bundefined\b/, /\bNaN\b/, /\{[a-z_]+\}/];

const server = await createServer({
  root: ROOT,
  logLevel: "error",
  server: { port: 1431, strictPort: false },
});
await server.listen();
const url = server.resolvedUrls?.local[0] ?? "http://localhost:1431/";
const engine = process.argv.includes("--webkit") ? "webkit" : "chrome";
const browser: Browser =
  engine === "webkit"
    ? await webkit.launch()
    : await chromium.launch(
        process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH } : { channel: "chrome" },
      );
console.log(`UI smoke test in ${engine}`);

/** The problems of one case: none means it passed. */
async function run({ query, ready, steps }: Case): Promise<string[]> {
  const page = await browser.newPage({ viewport: { width: 1060, height: 820 } });
  const problems: string[] = [];
  page.on("pageerror", (e) => problems.push(`page error: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") problems.push(`console: ${m.text()}`);
  });
  try {
    await page.goto(`${url}preview.html?${query}`);
    await page.getByText(ready).first().waitFor({ timeout: 10_000 });
    await steps?.(page);
    const text = await page.evaluate(() => document.querySelector("main")?.innerText ?? "");
    for (const bad of BAD_TEXT) {
      const m = text.match(bad);
      if (m) problems.push(`shows "${m[0]}"`);
    }
  } catch (e) {
    problems.push((e instanceof Error ? e.message : String(e)).split("\n")[0]);
  } finally {
    await page.close();
  }
  return [...new Set(problems)];
}

const failures: string[] = [];
try {
  for (const c of CASES) {
    const name = c.query || "(default)";
    const problems = await run(c);
    if (problems.length) failures.push(`${name}\n  ${problems.join("\n  ")}`);
    else console.log(`ok  ${name}`);
  }
} finally {
  await browser.close();
  await server.close();
}

if (failures.length) {
  console.error(`\n${failures.length} case(s) failed:\n${failures.join("\n")}`);
  process.exit(1);
}
