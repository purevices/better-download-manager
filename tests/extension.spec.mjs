import { test, expect, chromium } from "@playwright/test";
import { cp, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

test("Chromium loads the MV3 worker and remembers popup capture rules", async ({}, info) => {
  const extension = info.outputPath("extension");
  await cp(fileURLToPath(new URL("../extension", import.meta.url)), extension, { recursive: true });
  // The test gets its own extension ID and can never reach a registered BDM host.
  const manifestPath = join(extension, "manifest.json");
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  delete manifest.key;
  await writeFile(manifestPath, JSON.stringify(manifest));
  const script = join(extension, "background.js");
  await writeFile(script, (await readFile(script, "utf8")).replace('"dev.bdm.app"', '"test.bdm.unregistered"'));
  const context = await chromium.launchPersistentContext(info.outputPath("profile"), {
    channel: "chromium", headless: true, viewport: { width: 400, height: 600 },
    args: ["--disable-extensions-except=" + extension, "--load-extension=" + extension],
  });
  try {
    const worker = context.serviceWorkers()[0] ?? await context.waitForEvent("serviceworker");
    const id = new URL(worker.url()).hostname;
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto("chrome-extension://" + id + "/popup.html?tab=capture");
    await expect(page.locator("#ext-id")).toHaveText(id);
    await expect(page.locator("#tab-capture")).toHaveAttribute("aria-selected", "true");
    await expect(page.locator("#offline-banner")).toBeVisible();
    await page.locator("#sw-cookies").click();
    await expect(page.locator("#sw-cookies")).toHaveAttribute("aria-checked", "false");
    await page.locator("#file-types").fill("ZIP, *.tar.*, mp4");
    await page.locator("#skip-urls").fill("https://example.test/doc/*");
    await page.getByRole("button", { name: "Save rules" }).click();
    const saved = () => worker.evaluate(async () => (await chrome.storage.local.get("bdmCaptureSettings")).bdmCaptureSettings);
    await expect.poll(saved).toMatchObject({
      fileTypes: ["zip", "*.tar.*", "mp4"], excludedAddresses: ["https://example.test/doc/*"], forwardCookies: false,
    });
    await page.reload();
    await expect(page.locator("#file-types")).toHaveValue("zip, *.tar.*, mp4");
    await expect(page.locator("#sw-cookies")).toHaveAttribute("aria-checked", "false");
    await page.locator("#tab-downloads").click();
    await page.locator("#page-files summary").click();
    await page.locator("#page-scan").click();
    await expect(page.locator("#page-list")).toContainText("Open an ordinary web page");
    await expect(page.locator("#page-add")).toBeDisabled();
    expect(errors).toEqual([]);
  } finally {
    await context.close();
  }
});

test("popup renders its built-in example rows and icons with no desktop connector", async ({page}) => {
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  // ES modules require an origin. Route only the static popup assets in memory.
  await page.route("**/*", route => {
    const { origin, pathname } = new URL(route.request().url());
    if (origin !== "https://extension.test" || !/^\/(popup\.(html|js|css)|fonts\/[\w-]+\.woff2)$/.test(pathname)) return route.abort();
    return route.fulfill({path: fileURLToPath(new URL("../extension" + pathname, import.meta.url))});
  });
  await page.goto("https://extension.test/popup.html");
  await expect(page.getByRole("listitem")).toHaveCount(4);
  await expect(page.locator(".dl-glyph svg")).toHaveCount(4);
  await expect(page.getByRole("button", {name:"Open file"}).locator("svg")).toHaveCount(1);
  expect(errors).toEqual([]);
});
