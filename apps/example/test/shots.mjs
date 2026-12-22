// Save screenshots of every sample for visual review: node test/shots.mjs OUT
import { chromium } from "@playwright/test";
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";

const out = process.argv[2] ?? "shots";
mkdirSync(out, { recursive: true });
const server = spawn(process.execPath, ["serve.mjs"], { env: { ...process.env, PORT: "4180" } });
await new Promise((ready) => server.stdout.once("data", ready));
const browser = await chromium.launch();
try {
  for (const [size, viewport] of Object.entries({
    wide: { width: 1100, height: 900 },
    phone: { width: 390, height: 844 },
  })) {
    for (const colorScheme of ["light", "dark"]) {
      const page = await browser.newPage({ viewport, colorScheme, locale: "en-US" });
      for (const sample of ["memory-calculator", "what-if", "trend", "external-action", "unsupported"]) {
        await page.goto("http://127.0.0.1:4180/");
        await page.getByLabel("Interface").selectOption(sample);
        await page.locator('.iui[data-status="ready"]').waitFor();
        await page.waitForTimeout(100);
        await page.screenshot({ path: `${out}/${sample}-${size}-${colorScheme}.png`, fullPage: true });
      }
      await page.getByRole("switch", { name: "GoreeCloud UI" }).click();
      await page.getByLabel("Interface").selectOption("what-if");
      await page.getByRole("switch", { name: "Show details" }).click();
      await page.screenshot({ path: `${out}/plain-${size}-${colorScheme}.png`, fullPage: true });
      await page.getByRole("switch", { name: "GoreeCloud UI" }).click();
      await page.getByLabel("Interface").selectOption("external-action");
      await page.getByRole("textbox", { name: "Reason" }).fill("Uploads are stuck");
      await page.getByRole("button", { name: "Restart" }).click();
      await page.getByRole("dialog").waitFor();
      await page.waitForTimeout(400);
      await page.screenshot({ path: `${out}/dialog-${size}-${colorScheme}.png` });
      await page.close();
    }
  }
} finally {
  await browser.close();
  server.kill();
}
