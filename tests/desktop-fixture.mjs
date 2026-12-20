import { fileURLToPath } from "node:url";
import { resolve, sep } from "node:path";
import { expect } from "@playwright/test";
const root = fileURLToPath(new URL("../dist", import.meta.url));
const origin = "https://bdm.test";

export async function loadDesktop(page, language="en", theme="dark", search="") {
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.route("**/*", async route => {
    const url = new URL(route.request().url());
    if (url.origin !== origin) return route.abort();
    const file = resolve(root, "." + (url.pathname === "/" ? "/index.html" : decodeURIComponent(url.pathname)));
    if (!file.startsWith(root + sep)) return route.abort();
    try {
      await route.fulfill({path:file,headers:{"Cache-Control":"no-cache"}});
    } catch { await route.fulfill({status:404}); }
  });
  await page.addInitScript(({language, theme}) => {
    if (!localStorage.getItem("bdm.language")) localStorage.setItem("bdm.language",language);
    if (!localStorage.getItem("bdm.theme")) localStorage.setItem("bdm.theme",theme);
  }, {language,theme});
  await page.goto(origin + "/" + search);
  await expect(page.locator(".row").first()).toBeVisible();
  await page.evaluate(() => document.fonts.ready);
  return errors;
}

export async function overflow(page) {
  return page.evaluate(() => Array.from(document.querySelectorAll(
    ".toolbar,.statusbar,.table__body,.settings__body,.sheet__content,.segmented__item,.setting-row,.sheet__footer,.detail__pane,.setting-row__control,.detail__tabs,.dialog,.add__grid,.status-bar__pct"
  )).filter(el => el.clientWidth > 0 && el.scrollWidth>el.clientWidth+3)
    .map(el => ({name:el.className, text:el.textContent.slice(0,45), extra:el.scrollWidth-el.clientWidth})));
}
