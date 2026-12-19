import { getApi } from "./api";
import { getState, setState } from "./store";
import type { Download, Priority, Settings } from "./types";

// ---- toasts --------------------------------------------------------------------
export interface Toast {
  id: number;
  title: string;
  body?: string;
  kind: "info" | "done" | "error";
  action?: { label: string; run: () => void };
}
let toastSeq = 0;
let toasts: Toast[] = [];
const toastListeners = new Set<() => void>();
export const toastStore = {
  get: () => toasts,
  subscribe: (l: () => void) => {
    toastListeners.add(l);
    return () => toastListeners.delete(l);
  },
};
export function toast(t: Omit<Toast, "id">, ttl = 4200) {
  const id = ++toastSeq;
  toasts = [...toasts.slice(-3), { ...t, id }];
  toastListeners.forEach((l) => l());
  setTimeout(() => dismissToast(id), ttl);
}
export function dismissToast(id: number) {
  toasts = toasts.filter((t) => t.id !== id);
  toastListeners.forEach((l) => l());
}

async function run<T>(p: Promise<T>): Promise<T | undefined> {
  try {
    return await p;
  } catch (e) {
    toast({ kind: "error", title: "Something went wrong", body: String(e instanceof Error ? e.message : e) });
    return undefined;
  }
}

// ---- download actions -------------------------------------------------------------
export const actions = {
  async pause(id: string) {
    await run((await getApi()).pause(id));
  },
  async resume(id: string) {
    const d = getState().downloads[id];
    if (d?.status === "needs_refresh") {
      setState({ refreshId: id });
      return;
    }
    await run((await getApi()).resume(id));
  },
  async toggle(d: Download) {
    if (d.status === "downloading" || d.status === "queued" || d.status === "probing") return actions.pause(d.id);
    if (d.status === "completed") return actions.open(d.id);
    return actions.resume(d.id);
  },
  async remove(ids: string[], deleteFile: boolean) {
    const api = await getApi();
    for (const id of ids) await run(api.remove(id, deleteFile));
    setState((s) => {
      const checked = { ...s.checked };
      ids.forEach((id) => delete checked[id]);
      return { checked };
    });
  },
  async pauseMany(ids: string[]) {
    const api = await getApi();
    await Promise.all(ids.map((id) => run(api.pause(id))));
  },
  async resumeMany(ids: string[]) {
    for (const id of ids) await actions.resume(id);
  },
  async pauseAll() {
    await run((await getApi()).pauseAll());
  },
  async resumeAll() {
    await run((await getApi()).resumeAll());
  },
  async open(id: string) {
    await run((await getApi()).openFile(id));
  },
  async showInFolder(id: string) {
    await run((await getApi()).showInFolder(id));
  },
  async setPriority(id: string, p: Priority) {
    await run((await getApi()).setPriority(id, p));
  },
  async refreshUrl(id: string, url: string) {
    const r = await run((await getApi()).refreshUrl(id, url));
    return r !== undefined;
  },
  async copyLink(id: string) {
    const d = getState().downloads[id];
    if (!d) return;
    try {
      await navigator.clipboard.writeText(d.url);
      toast({ kind: "info", title: "Link copied" }, 1800);
    } catch {
      /* clipboard may be unavailable */
    }
  },
  async updateSettings(patch: Partial<Settings>) {
    const cur = getState().settings;
    if (!cur) return;
    const next = { ...cur, ...patch };
    setState({ settings: next }); // optimistic
    const saved = await run((await getApi()).updateSettings(next));
    if (saved) setState({ settings: saved });
    else setState({ settings: cur });
  },
  openAdd(prefill = "") {
    setState({ addOpen: true, addPrefill: prefill });
  },
};

export function looksLikeUrl(text: string): boolean {
  return /^(https?|ftp|magnet):/i.test(text.trim());
}
