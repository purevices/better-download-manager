import { useSyncExternalStore, useRef, useCallback } from "react";
import type { Download, EngineEvent, ExtensionStatus, Settings, Category } from "./types";

export type SortKey = "newest" | "oldest" | "name" | "size" | "progress";
export type FilterKey = "all" | "active" | "completed" | "attention" | Category;

export interface UiState {
  ready: boolean;
  downloads: Record<string, Download>;
  /** Bumped on add/remove/status changes — not on progress — so the list only re-sorts when it matters. */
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

export function setState(patch: Partial<UiState> | ((s: UiState) => Partial<UiState>)) {
  const next = typeof patch === "function" ? patch(state) : patch;
  state = { ...state, ...next };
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
            if (prev.status !== u.status) structural = true;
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
      return ACTIVE.has(d.status) || d.status === "paused";
    case "completed":
      return d.status === "completed";
    case "attention":
      return d.status === "error" || d.status === "needs_refresh";
    default:
      return d.category === f;
  }
}

export function visibleIds(s: UiState): string[] {
  const q = s.search.trim().toLowerCase();
  const list = Object.values(s.downloads).filter(
    (d) => matchesFilter(d, s.filter) && (!q || d.fileName.toLowerCase().includes(q) || d.url.toLowerCase().includes(q)),
  );
  const cmp: Record<SortKey, (a: Download, b: Download) => number> = {
    newest: (a, b) => b.addedAt - a.addedAt,
    oldest: (a, b) => a.addedAt - b.addedAt,
    name: (a, b) => a.fileName.localeCompare(b.fileName, undefined, { numeric: true }),
    size: (a, b) => (b.totalBytes ?? -1) - (a.totalBytes ?? -1),
    progress: (a, b) => ratio(b) - ratio(a),
  };
  return list.sort(cmp[s.sort]).map((d) => d.id);
}

const ratio = (d: Download) => (d.totalBytes ? d.downloadedBytes / d.totalBytes : d.status === "completed" ? 1 : 0);

export const isActive = (d: Download) => ACTIVE.has(d.status);
