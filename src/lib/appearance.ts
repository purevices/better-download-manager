import { useSyncExternalStore } from "react";
import { messages } from "./messages";

export type Theme = "dark" | "black" | "light" | "system";
export type Language = "en" | "es" | "ar";

const listeners = new Set<() => void>();
const system = window.matchMedia("(prefers-color-scheme: light)");

function readPreference(key: string) {
  try { return localStorage.getItem("bdm." + key); } catch { return null; }
}
function savePreference(key: string, value: string) {
  try { localStorage.setItem("bdm." + key, value); } catch { /* session only */ }
}

const savedTheme = readPreference("theme");
const savedLanguage = readPreference("language");
let theme: Theme = savedTheme === "light" || savedTheme === "dark" || savedTheme === "system" || savedTheme === "black"
  ? savedTheme : readPreference("trueBlack") === "true" ? "black" : "dark";
let language: Language = savedLanguage === "ar" || savedLanguage === "es" ? savedLanguage : "en";

function apply() {
  const root = document.documentElement;
  const light = theme === "light" || (theme === "system" && system.matches);
  root.dataset.theme = light ? "light" : "dark";
  root.dataset.black = String(theme === "black");
  root.style.colorScheme = light ? "light" : "dark";
  root.lang = language;
  root.dir = language === "ar" ? "rtl" : "ltr";
  listeners.forEach((listener) => listener());
}
system.addEventListener("change", apply);
apply();

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const useLanguage = () => useSyncExternalStore(subscribe, () => language);
export const useTheme = () => useSyncExternalStore(subscribe, () => theme);
export const locale = () => language === "ar" ? "ar-u-nu-latn" : language;

export function setLanguage(next: Language) {
  language = next;
  savePreference("language", language);
  apply();
}

export function setTheme(next: Theme) {
  theme = next;
  savePreference("theme", theme);
  apply();
}

// The English copy is the fallback key. Only UI strings are translated.
// Names, hosts, paths, hashes and arbitrary server text stay untouched.
export function tr(key: string, fields?: Record<string, string | number>): string {
  const pair = Object.hasOwn(messages, key) ? messages[key] : undefined;
  const value = language === "en" || !pair ? key : pair[language === "es" ? 0 : 1];
  return fields
    ? value.replace(/\{(\w+)\}/g, (match, name) => fields[name] == null ? match : String(fields[name]))
    : value;
}
