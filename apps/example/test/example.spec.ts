import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";

const SAMPLES = ["memory-calculator", "what-if", "trend", "external-action", "unsupported", "language", "text-only"];

async function show(page: Page, sample: string) {
  await page.goto("/");
  await page.getByLabel("Interface").selectOption(sample);
  await expect(page.locator(".iui")).toHaveAttribute("data-status", "ready");
}

const metric = (page: Page, name: string) =>
  page.locator(".iui-metric", { has: page.getByText(name, { exact: true }) }).locator("strong");

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (error) => {
    throw error;
  });
  page.on("console", (message) => {
    // Includes content security policy violations.
    if (message.type() === "error") throw new Error(message.text());
  });
});

test("the keyboard recalculates locally, without any request", async ({ page }) => {
  await show(page, "memory-calculator");
  const requests: string[] = [];
  page.on("request", (r) => requests.push(r.url()));
  await expect(metric(page, "Required memory")).toHaveText("6.5 GiB");
  const fits = page.getByRole("status").filter({ hasText: "Fits in memory" });
  await expect(fits).toBeVisible();

  const services = page.getByRole("slider", { name: "Services" });
  await services.focus();
  await page.keyboard.press("End");
  await expect(metric(page, "Required memory")).toHaveText("32 GiB");
  await expect(page.getByRole("alert").filter({ hasText: "Memory capacity exceeded" })).toBeVisible();
  await expect(fits).toHaveCount(0);
  await expect(page.getByRole("progressbar")).toHaveAttribute("aria-valuetext", "200 of 100");
  // Redrawing must not take focus away from the control in use.
  await expect(services).toBeFocused();

  await page.getByRole("button", { name: "Reset" }).click();
  await expect(metric(page, "Required memory")).toHaveText("6.5 GiB");
  expect(requests).toEqual([]);
});

test("typing passes through incomplete numbers without losing them", async ({ page }) => {
  await show(page, "what-if");
  const amount = page.getByRole("spinbutton", { name: "Monthly amount" });
  await amount.fill("");
  await expect(page.getByText("Enter a number")).toBeVisible();
  await expect(amount).toHaveValue("");
  await amount.pressSequentially("200.5");
  await expect(amount).toHaveValue("200.5");
  await expect(page.getByText("Enter a number")).toHaveCount(0);
  await expect(metric(page, "Balance")).toHaveText(/7887\.33$/);

  await amount.fill("100001");
  await expect(amount).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByText("Not accepted: out of range")).toBeVisible();
  await amount.blur();
  await expect(amount).toHaveValue("200.5");
});

test("details appear and disappear with their switch", async ({ page }) => {
  await show(page, "what-if");
  const table = page.getByRole("region", { name: "Details" });
  await expect(table).toHaveCount(0);
  await page.getByRole("switch", { name: "Show details" }).click();
  await expect(table.getByRole("row")).toHaveCount(4);
  await page.getByRole("switch", { name: "Show details" }).click();
  await expect(table).toHaveCount(0);
});

test("a missing value is explained and recovers", async ({ page }) => {
  await show(page, "trend");
  await expect(metric(page, "Average per day")).toHaveText("Not available: division by zero");
  await page.getByRole("slider", { name: "Days" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(metric(page, "Average per day")).toHaveText("1,240 EUR");
  await page.getByRole("combobox", { name: "Currency" }).selectOption("USD");
  await expect(page.getByRole("combobox", { name: "Currency" })).toHaveValue("1");
});

async function requestRestart(page: Page) {
  await show(page, "external-action");
  const restart = page.getByRole("button", { name: "Restart" });
  await expect(restart).toBeDisabled();
  await page.getByRole("textbox", { name: "Reason" }).fill("Slow");
  await restart.click();
}

test("an action runs only after confirming in the app's own dialog", async ({ page }) => {
  await requestRestart(page);
  const dialog = page.getByRole("dialog", { name: "Restart a service" });
  await expect(dialog).toContainText("Slow");
  // The dialog must not be something an interface could draw.
  await expect(page.locator(".iui dialog")).toHaveCount(0);
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeFocused();
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await dialog.getByRole("button", { name: "Confirm" }).click();
  await expect(page.getByLabel("Actions")).toHaveText("service.restart: succeeded (simulated)");
  await expect(dialog).toHaveCount(0);
});

test("Escape and Cancel decline", async ({ page }) => {
  await requestRestart(page);
  await page.keyboard.press("Escape");
  await expect(page.getByLabel("Actions")).toHaveText("service.restart: you declined");
  await page.getByRole("textbox", { name: "Reason" }).fill("Again");
  await page.getByRole("button", { name: "Restart" }).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByLabel("Actions").getByRole("listitem")).toHaveCount(2);
});

test("a revoked permission is denied without asking", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("switch", { name: "Allow restarts" }).click();
  await page.getByLabel("Interface").selectOption("external-action");
  await page.getByRole("textbox", { name: "Reason" }).fill("Slow");
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(page.getByLabel("Actions")).toContainText("denied");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a streamed interface grows and unlocks when complete", async ({ page }) => {
  await show(page, "memory-calculator");
  await page.getByRole("button", { name: "Stream it" }).click();
  const view = page.locator(".iui");
  await expect(view).toHaveAttribute("aria-busy", "true");
  await expect(page.getByRole("slider", { name: "Services" })).toBeDisabled();
  await expect(view).toHaveAttribute("aria-busy", "false");
  await expect(page.getByRole("slider", { name: "Services" })).toBeEnabled();
});

test("flawed parts are replaced and hostile text stays text", async ({ page }) => {
  await show(page, "unsupported");
  await expect(page.getByRole("note").first()).toContainText("Hologram is not available here.");
  await expect(page.getByRole("note").nth(1)).toContainText("Hold seats");
  await expect(page.locator(".iui").getByText("<img src=x onerror=alert(1)> is shown as text.")).toBeVisible();
  await expect(page.locator(".iui img")).toHaveCount(0);
  await page.getByRole("button", { name: "One more" }).click();
  await expect(page.getByRole("spinbutton", { name: "Seats" })).toHaveValue("3");
});

for (const scheme of ["light", "dark"] as const) {
  test(`every sample is accessible and fits the screen, ${scheme}`, async ({ page }) => {
    test.setTimeout(240_000); // 14 full accessibility scans
    await page.emulateMedia({ colorScheme: scheme, reducedMotion: "reduce" });
    for (const styled of [true, false]) {
      for (const sample of SAMPLES) {
        await show(page, sample);
        if (!styled) await page.getByRole("switch", { name: "GoreeCloud UI" }).click();
        for (const details of await page.locator(".iui details").all()) {
          await details.locator("summary").click();
        }
        const name = `${sample}, ${styled ? "GoreeCloud UI" : "plain"}`;
        const { violations } = await new AxeBuilder({ page }).analyze();
        expect(violations.map((v) => `${name}: ${v.id} ${v.nodes.map((n) => n.html).join(" | ")}`)).toEqual([]);
        const size = page.viewportSize();
        await page.setViewportSize({ width: 320, height: 640 });
        const overflow = await page.evaluate(
          () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
        );
        expect(overflow, `${name} is too wide at 320 pixels`).toBeLessThanOrEqual(0);
        if (size) await page.setViewportSize(size);
      }
    }
  });
}
