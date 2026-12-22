import { defineConfig, devices } from "@playwright/test";

const port = 4179;
const only = process.env["BROWSERS"]?.split(",");
const projects = [
  { name: "chromium", use: { ...devices["Desktop Chrome"] } },
  { name: "firefox", use: { ...devices["Desktop Firefox"] } },
  { name: "webkit", use: { ...devices["Desktop Safari"] } },
  { name: "phone", use: { ...devices["Pixel 7"] } },
];

export default defineConfig({
  testDir: "test",
  forbidOnly: Boolean(process.env["CI"]),
  retries: 0,
  reporter: process.env["CI"] ? [["list"], ["github"]] : "list",
  use: { baseURL: `http://127.0.0.1:${port}`, locale: "en-US", trace: "retain-on-failure" },
  projects: only ? projects.filter((p) => only.includes(p.name)) : projects,
  webServer: {
    command: "node serve.mjs",
    env: { PORT: String(port) },
    url: `http://127.0.0.1:${port}`,
    reuseExistingServer: false,
  },
});
