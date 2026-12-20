import { useSyncExternalStore, useRef, useCallback } from "react";
import { checksumWarning, downloadPercent } from "./format";
import type { Download, EngineEvent, ExtensionStatus, Settings, Category } from "./types";

export type SortKey = "newest" | "oldest" | "name" | "name_desc" | "size" | "size_asc" | "progress" | "progress_asc";
export type FilterKey = "all" | "active" | "completed" | "attention" | Category;

export interface UiState {
  ready: boolean;
  downloads: Record<string, Download>;
  /** Bumped on structural changes and when a live value affects the current sort. */
  structureVersion: number;
  globalDownBps: number;
  globalUpBps: number;
  checked: Record<string, true>;
  focusedId: string | null;
  detailOpen: boolean;
  sort: SortKey;
  filter: FilterKey;
  search: string;
  settings: Settings | null;
  deletingIds: string[] | null;
  addOpen: boolean;
  addPrefill: string;
  refreshId: string | null;
  settingsOpen: boolean;
  extensionOpen: boolean;
  extensionStatus: ExtensionStatus | null;
}

type Listener = () => void;

let state: UiState = {
  ready: false,
  downloads: {},
  structureVersion: 0,
  globalDownBps: 0,
  globalUpBps: 0,
  checked: {},
  focusedId: null,
  detailOpen: true,
  sort: "newest",
  filter: "all",
  search: "",
  settings: null,
  deletingIds: null,
  addOpen: false,
  addPrefill: "",
  refreshId: null,
  settingsOpen: false,
  extensionOpen: false,
  extensionStatus: null,
};
const listeners = new Set<Listener>();

export function getState() {
  return state;
}

export function modalOpen(s: UiState = state) {
  return !!(s.deletingIds || s.addOpen || s.settingsOpen || s.extensionOpen || s.refreshId);
}

export function setState(patch: Partial<UiState> | ((s: UiState) => Partial<UiState>)) {
  const next = typeof patch === "function" ? patch(state) : patch;
  const changesView = (next.filter != null && next.filter !== state.filter) || (next.search != null && next.search !== state.search);
  state = { ...state, ...next, ...(changesView ? { checked: {} } : {}) };
  // A row may leave the current filter on completion or after a rename.
  // Bulk delete must never silently include a hidden item.
  if (next.structureVersion != null || changesView) {
    const matches = (id: string) => state.downloads[id] && matchesView(state.downloads[id], state);
    const selected = Object.keys(state.checked);
    if (selected.some((id) => !matches(id))) {
      state.checked = Object.fromEntries(selected.filter(matches).map((id) => [id, true as const]));
    }
    if (!state.focusedId || !matches(state.focusedId)) state.focusedId = visibleIds(state)[0] ?? null;
    if (state.refreshId && !state.downloads[state.refreshId]) state.refreshId = null;
  }
  listeners.forEach((l) => l());
}

function subscribe(l: Listener) {
  listeners.add(l);
  return () => listeners.delete(l);
}

/** Select a slice of state; re-renders only when the selected value changes (Object.is). */
export function useStore<T>(selector: (s: UiState) => T): T {
  const sel = useRef(selector);
  sel.current = selector;
  const get = useCallback(() => sel.current(state), []);
  return useSyncExternalStore(subscribe, get, get);
}

export function applyEvent(e: EngineEvent) {
  switch (e.type) {
    case "snapshot": {
      const downloads: Record<string, Download> = {};
      for (const d of e.downloads) downloads[d.id] = d;
      setState((s) => ({
        ready: true,
        downloads,
        structureVersion: s.structureVersion + 1,
        focusedId: s.focusedId && downloads[s.focusedId] ? s.focusedId : pickFirst(e.downloads),
      }));
      break;
    }
    case "progress": {
      setState((s) => {
        let downloads = s.downloads;
        let structural = false;
        if (e.updates.length) {
          downloads = { ...s.downloads };
          for (const u of e.updates) {
            const prev = downloads[u.id];
            if (!prev) continue;
            if (prev.status !== u.status || prev.totalBytes !== u.totalBytes ||
              ((s.sort === "progress" || s.sort === "progress_asc") && prev.downloadedBytes !== u.downloadedBytes)) {
              structural = true;
            }
            downloads[u.id] = { ...prev, ...u };
          }
        }
        return {
          downloads,
          globalDownBps: e.globalDownBps,
          globalUpBps: e.globalUpBps,
          structureVersion: structural ? s.structureVersion + 1 : s.structureVersion,
        };
      });
      break;
    }
    case "added":
    case "updated": {
      setState((s) => ({
        downloads: { ...s.downloads, [e.download.id]: e.download },
        structureVersion: s.structureVersion + 1,
        focusedId: e.type === "added" ? e.download.id : s.focusedId,
      }));
      break;
    }
    case "removed": {
      setState((s) => {
        const downloads = { ...s.downloads };
        delete downloads[e.id];
        const checked = { ...s.checked };
        delete checked[e.id];
        return {
          downloads,
          checked,
          structureVersion: s.structureVersion + 1,
          focusedId: s.focusedId === e.id ? null : s.focusedId,
        };
      });
      break;
    }
  }
}

function pickFirst(list: Download[]): string | null {
  const active = list.find((d) => d.status === "downloading");
  return (active ?? [...list].sort((a, b) => b.addedAt - a.addedAt)[0])?.id ?? null;
}

const ACTIVE = new Set(["downloading", "queued", "probing", "verifying"]);

export function matchesFilter(d: Download, f: FilterKey): boolean {
  switch (f) {
    case "all":
      return true;
    case "active":
      return ACTIVE.has(d.status) || d.status === "paused" || !!d.seeding;
    case "completed":
      return d.status === "completed";
    case "attention":
      return d.status === "error" || d.status === "needs_refresh" || checksumWarning(d);
    default:
      return d.category === f;
  }
}

function matchesView(d: Download, s: UiState, q = s.search.trim().toLowerCase()) {
  return matchesFilter(d, s.filter) && (!q || d.fileName.toLowerCase().includes(q) || d.url.toLowerCase().includes(q));
}

export function visibleIds(s: UiState): string[] {
  const q = s.search.trim().toLowerCase();
  const list = Object.values(s.downloads).filter((d) => matchesView(d, s, q));
  const cmp: Record<SortKey, (a: Download, b: Download) => number> = {
    newest: (a, b) => b.addedAt - a.addedAt,
    oldest: (a, b) => a.addedAt - b.addedAt,
    name: (a, b) => a.fileName.localeCompare(b.fileName, undefined, { numeric: true }),
    name_desc: (a, b) => cmp.name(b, a),
    size_asc: (a, b) => cmp.size(b, a),
    progress_asc: (a, b) => cmp.progress(b, a),
    size: (a, b) => (b.totalBytes ?? -1) - (a.totalBytes ?? -1),
    progress: (a, b) => ratio(b) - ratio(a),
  };
  return list.sort(cmp[s.sort]).map((d) => d.id);
}

const ratio = (d: Download) => downloadPercent(d) ?? (d.status === "completed" ? 100 : 0);

export const isActive = (d: Download) => ACTIVE.has(d.status);
