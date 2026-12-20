import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  testMatch: "**/*.spec.mjs",
  timeout: 30_000,
  outputDir: "src-tauri/target/playwright",
  reporter: "list",
  retries: 0,
  workers: 2,
  use: {
    viewport: { width: 1180, height: 740 },
    colorScheme: "dark",
    reducedMotion: "reduce",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
});
