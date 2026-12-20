import { expect, test } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";
import { loadDesktop, overflow } from "./desktop-fixture.mjs";

const small = { width: 860, height: 560 };

async function audit(page) {
  // Audit final styles once the page or modal has finished its entrance.
  for (const target of [".add-btn__inner", ".detail__pane", ".sheet", ".sheet__content"]) {
    const element = page.locator(target);
    if (await element.count()) await expect(element.first()).toHaveCSS("opacity", "1");
  }
  await page.evaluate(() => Promise.allSettled(document.getAnimations()
    .filter((a) => Number.isFinite(a.effect?.getComputedTiming().endTime)).map((a) => a.finished)));
  const results = await new AxeBuilder({page}).withTags(["wcag2a", "wcag2aa", "wcag21aa"]).analyze();
  expect(results.violations.map(({ id, nodes }) => [id, nodes.map((node) => node.target)])).toEqual([]);
}

async function closeDialog(page) {
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.locator("#root")).not.toHaveAttribute("inert", "");
}

for (const [lang, theme, heading] of [
  ["en", "dark", "Settings"], ["ar", "light", "الإعدادات"], ["es", "light", "Configuración"],
]) {
  test(lang + " • queue, settings, media and checksum fit the minimum window", async ({page}) => {
    await page.setViewportSize(small);
    const errors = await loadDesktop(page,lang,theme);
    await expect(page.locator("html")).toHaveAttribute("dir",lang==="ar"?"rtl":"ltr");
    await expect(page.locator("html")).toHaveAttribute("data-theme",theme);
    await expect.poll(() => overflow(page)).toEqual([]);
    await audit(page);
    await page.keyboard.press("Control+,");
    const dialog = page.getByRole("dialog");
    await expect(dialog).toHaveAccessibleName(heading);
    await expect(page.locator("#root")).toHaveAttribute("inert","");
    await expect(dialog.locator(".settings__body")).toBeVisible();
    await expect.poll(() => overflow(page)).toEqual([]);
    await audit(page);
    for (const index of [1,2,3,4]) {
      const button=dialog.locator(".settings > .segmented button").nth(index);
      await button.click();
      await expect(button).toHaveAttribute("aria-checked","true");
      await expect.poll(() => overflow(page)).toEqual([]);
    }
    await closeDialog(page);
    await page.keyboard.press("Control+n");
    await dialog.locator("textarea").fill("https://example.test/my-file.zip");
    await expect(dialog.locator(".probe-card__meta")).toBeVisible();
    await dialog.locator("summary").click();
    const hash = dialog.locator(".advanced input:not([type=number])");
    await hash.fill("bad");
    const submit = dialog.locator("button[type=submit]");
    await expect(submit).toBeDisabled();
    await hash.fill("a".repeat(64));
    await expect(submit).toBeEnabled();
    await expect(submit).toBeInViewport({ ratio: 1 });
    await expect.poll(() => overflow(page)).toEqual([]);
    await audit(page);
    await dialog.locator(".add > .segmented button").nth(1).click();
    await expect(hash).toHaveCount(0);
    await expect(dialog.getByText(/MKV/)).toBeVisible();
    await expect.poll(() => overflow(page)).toEqual([]);
    await closeDialog(page);
    expect(errors).toEqual([]);
  });
}

test("theme, locale, system preference and last chosen language survive reload", async ({ page }) => {
  await loadDesktop(page);
  await page.keyboard.press("Control+,");
  await page.getByRole("radio", {name:"System",exact:true}).click();
  await page.emulateMedia({colorScheme:"light"});
  await expect(page.locator("html")).toHaveAttribute("data-theme","light");
  await page.emulateMedia({colorScheme:"dark"});
  await expect(page.locator("html")).toHaveAttribute("data-theme","dark");
  await page.getByRole("radio", {name:"OLED"}).click();
  await expect(page.locator("html")).toHaveAttribute("data-black","true");
  await page.getByRole("radio", {name:"Light",exact:true}).click();
  await page.getByRole("combobox",{name:"Language"}).selectOption("ar");
  await expect(page.getByRole("dialog")).toHaveAccessibleName("الإعدادات");
  await page.getByRole("combobox",{name:"اللغة"}).selectOption("es");
  await expect(page.getByRole("dialog")).toHaveAccessibleName("Configuración");
  await page.reload();
  await expect(page.getByRole("grid")).toHaveAccessibleName("Descargas");
  await expect(page.locator("html")).toHaveAttribute("data-theme","light");
  await expect(page.locator("html")).toHaveAttribute("dir","ltr");
  await expect(page.locator(".detail__tabs")).toContainText("Conexiones");
});

test("toolbar menus close on a second press and switch in one click", async ({ page }) => {
  await loadDesktop(page);
  const menu = page.getByRole("menu");
  const button = (name) => page.getByRole("button", { name, exact: true });
  for (const name of ["All files", "Newest", "Menu"]) {
    const trigger = button(name);
    await trigger.click();
    await expect(menu).toBeVisible();
    await trigger.click();
    await expect(menu).toHaveCount(0, { timeout: 1500 });
  }
  await button("All files").click();
  await button("Newest").click();
  await expect(menu).toHaveCount(1);
  await expect(menu).toContainText("Sort by");
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await button("All files").press("Enter");
  await expect(menu).toBeVisible();
  await button("All files").press("Enter");
  await expect(menu).toHaveCount(0);
  await button("Menu").click();
  await page.locator("#search-input").click();
  await expect(menu).toHaveCount(0);
});

test("queue keyboard navigation scrolls, sorts, and clears hidden selections",async({page})=>{
  await page.setViewportSize(small);
  await loadDesktop(page);
  const grid=page.getByRole("grid");
  await grid.focus();
  await page.keyboard.press("End");
  await expect(grid.locator(".row--focused")).toBeInViewport();
  await expect(grid.locator(".row--focused")).toHaveAttribute("aria-rowindex","10");
  await page.keyboard.press("Home");
  await expect(grid.locator(".row--focused")).toBeInViewport();
  await expect(grid.locator(".row--focused")).toHaveAttribute("aria-rowindex","2");
  const size=page.getByRole("columnheader",{name:"Size"});
  await size.getByRole("button").click();
  await expect(size).toHaveAttribute("aria-sort","descending");
  await size.getByRole("button").click();
  await expect(size).toHaveAttribute("aria-sort","ascending");
  await grid.getByRole("checkbox",{name:"Select all"}).click();
  await expect(page.locator(".selection__count")).toContainText("9");
  await page.keyboard.press("Control+f");
  await page.keyboard.type("ubuntu");
  await expect(grid.locator(".row")).toHaveCount(1);
  await expect(grid.getByRole("checkbox",{name:"Select all"})).toHaveAttribute("aria-checked","false");
  await page.keyboard.press("Escape");
  await expect(grid.locator(".row")).toHaveCount(9);
  await grid.getByRole("checkbox").nth(1).focus();
  await page.keyboard.press("Space");
  await expect(grid.getByRole("checkbox").nth(1)).toBeChecked();
  const tabs = page.getByRole("tablist");
  await tabs.getByRole("tab").first().focus();
  await page.keyboard.press("ArrowRight");
  await expect(tabs.getByRole("tab",{name:"Progress"})).toHaveAttribute("aria-selected","true");
  const resizer=page.getByRole("separator",{name:"Resize details"});
  await resizer.focus();
  await page.keyboard.press("ArrowDown");
  await expect(resizer).toHaveAttribute("aria-valuenow","238");
});

test("invalid and mixed links cannot start, magnets always require explicit opt-in",async({page})=>{
  await loadDesktop(page);
  await page.keyboard.press("Control+n");
  const links=page.locator("textarea");
  const submit=page.locator("button[type=submit]");
  for (const url of ["ftp://host.test/file", "https://name:pass@example.test/secret", "https://cdn.test/a.zip\nftp://invalid.test/"]) {
    await links.fill(url);
    await expect(submit).toBeDisabled();
    await expect(page.getByRole("alert")).toBeVisible();
  }
  await links.fill("https://cdn.test/a.zip\nhttps://cdn.test/b.zip");
  await expect(submit).toBeEnabled();
  await expect(submit).toContainText("Download 2");
  await links.fill("magnet:?xt=urn:btih:"+"a".repeat(40));
  await expect(page.getByRole("radio",{name:"BitTorrent"})).toBeChecked();
  await expect(submit).toBeDisabled();
  await page.getByRole("button",{name:"Enable BitTorrent"}).click();
  await expect(submit).toBeEnabled();
  await expect(page.getByRole("button",{name:"Open .torrent"})).toBeVisible();
  await closeDialog(page);
});

test("rapid changes persist together and a schedule survives switching sections",async({page})=>{
  await loadDesktop(page);
  await page.keyboard.press("Control+,");
  const tray=page.getByRole("switch",{name:"Close to tray"});
  const notices=page.getByRole("switch",{name:"Windows notifications"});
  await tray.click();
  await notices.click();
  const schedule=page.getByRole("radio",{name:"Schedule",exact:true});
  await schedule.click();
  const inputs=page.locator('input[type="time"]');
  await inputs.first().fill("22:30");
  await inputs.last().fill("22:30");
  await expect(page.getByRole("button",{name:"Enable",exact:true})).toBeDisabled();
  await inputs.last().fill("06:30");
  await page.getByRole("button",{name:"Enable",exact:true}).click();
  await expect(page.getByRole("button",{name:"Save window"})).toBeDisabled();
  await page.getByRole("radio",{name:"General",exact:true}).click();
  await expect(tray).not.toBeChecked();
  await expect(notices).not.toBeChecked();
  await schedule.click();
  await expect(inputs.first()).toHaveValue("22:30");
  await expect(inputs.last()).toHaveValue("06:30");
});

test("keeps the queue visible after the window shrinks",async({page})=>{
  await loadDesktop(page);
  await page.getByRole("separator",{name:"Resize details"}).focus();
  for (let i=0;i<12;i++) await page.keyboard.press("ArrowUp");
  await page.setViewportSize(small);
  await expect.poll(()=>page.locator(".table__body").evaluate(el=>el.clientHeight)).toBeGreaterThanOrEqual(92);
  await expect(page.locator(".statusbar")).toBeInViewport({ratio:1});
});

test("delete confirmation blocks shortcuts and returns focus on Escape",async({page})=>{
  await loadDesktop(page);
  const grid = page.getByRole("grid");
  await grid.getByRole("checkbox").nth(1).click();
  const trigger = page.getByRole("button",{name:"Delete files",exact:true});
  await trigger.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toHaveAccessibleName("Delete files");
  await page.keyboard.press("Control+n");
  await page.keyboard.press("Control+,");
  await expect(dialog).toHaveCount(1);
  await page.keyboard.press("Shift+Tab");
  await expect(dialog.getByRole("button",{name:"Delete",exact:true})).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(dialog.getByRole("button",{name:"Cancel"})).toBeFocused();
  await closeDialog(page);
  await expect(trigger).toBeFocused();
  await expect(grid.locator(".row")).toHaveCount(9);
});
