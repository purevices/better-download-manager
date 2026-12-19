import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { getApi, isTauri } from "./lib/api";
import { applyEvent, getState, setState, useStore } from "./lib/store";
import { actions, looksLikeUrl, toast } from "./lib/actions";
import { spring } from "./lib/motion";
import type { DownloadStatus, EngineEvent } from "./lib/types";
import { TitleBar } from "./components/TitleBar";
import { Toolbar } from "./components/Toolbar";
import { DownloadTable } from "./components/DownloadTable";
import { DetailPanel } from "./components/DetailPanel";
import { StatusBar, Toasts } from "./components/StatusBar";
import { AddDownloadSheet } from "./components/AddDownloadSheet";
import { RefreshSheet, SettingsSheet, readBlack } from "./components/MoreSheets";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { ExtensionSheet, maybePromptExtensionSetup } from "./components/ExtensionSheet";
import { Icon } from "./components/Icons";

const PANEL_KEY = "bdm.panelHeight";
const PANEL_MIN = 170;
const PANEL_DEFAULT = 258;

function readPanelHeight() {
  try {
    const v = Number(localStorage.getItem(PANEL_KEY));
    return v >= PANEL_MIN ? v : PANEL_DEFAULT;
  } catch {
    return PANEL_DEFAULT;
  }
}

export default function App() {
  useEngine();
  useGlobalKeys();
  useTaskbarProgress();
  const detailOpen = useStore((s) => s.detailOpen);
  const [panelH, setPanelH] = useState(readPanelHeight);
  const [dragOver, setDragOver] = useState(false);
  const reduce = useReducedMotion();

  useEffect(() => {
    document.documentElement.dataset.black = String(readBlack());
    // Browser-only preview hooks for the mock engine (?demo=add|settings|refresh).
    if (!isTauri) {
      const demo = new URLSearchParams(location.search).get("demo");
      if (demo === "add") setTimeout(() => actions.openAdd("https://download.blender.org/release/Blender5.1/blender-5.1.0-windows-x64.zip"), 400);
      if (demo === "settings") setTimeout(() => setState({ settingsOpen: true }), 400);
      if (demo === "extension") setTimeout(() => setState({ extensionOpen: true }), 400);
    } else {
      // First launch: offer to connect the browser once, after the window has settled.
      const t = setTimeout(maybePromptExtensionSetup, 1200);
      return () => clearTimeout(t);
    }
  }, []);

  const startResize = (e: React.PointerEvent) => {
    e.preventDefault();
    const startY = e.clientY;
    const startH = panelH;
    const max = Math.max(PANEL_MIN, window.innerHeight - 260);
    const move = (ev: PointerEvent) => setPanelH(Math.max(PANEL_MIN, Math.min(max, startH + (startY - ev.clientY))));
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      document.body.classList.remove("resizing");
      setPanelH((h) => {
        try {
          localStorage.setItem(PANEL_KEY, String(Math.round(h)));
        } catch {
          /* ignore */
        }
        return h;
      });
    };
    document.body.classList.add("resizing");
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div
      className="app"
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes("text/uri-list") || e.dataTransfer.types.includes("text/plain")) {
          e.preventDefault();
          setDragOver(true);
        }
      }}
      onDragLeave={(e) => {
        if (e.currentTarget === e.target || !e.relatedTarget) setDragOver(false);
      }}
      onDrop={(e) => {
        e.preventDefault();
        setDragOver(false);
        const text = e.dataTransfer.getData("text/uri-list") || e.dataTransfer.getData("text/plain");
        const urls = text
          .split(/\s+/)
          .filter((l) => looksLikeUrl(l) && !l.startsWith("#"))
          .join("\n");
        if (urls) actions.openAdd(urls);
      }}
    >
      <TitleBar />
      <Toolbar />
      <main className="main">
        <DownloadTable />
      </main>
      <AnimatePresence initial={false}>
        {detailOpen && (
          <motion.section
            key="detail"
            className="detail-wrap"
            initial={{ height: 0 }}
            animate={{ height: panelH + 7 }}
            exit={{ height: 0 }}
            transition={reduce ? { duration: 0 } : spring.smooth}
          >
            <div
              className="splitter"
              onPointerDown={startResize}
              onDoubleClick={() => setState({ detailOpen: false })}
              role="separator"
              aria-orientation="horizontal"
              aria-label="Resize details"
            >
              <span className="splitter__grip" />
            </div>
            <DetailPanel height={panelH} />
          </motion.section>
        )}
      </AnimatePresence>
      <StatusBar />
      <Toasts />
      <AddDownloadSheet />
      <RefreshSheet />
      <SettingsSheet />
      <ExtensionSheet />
      <ConfirmDialog />
      <AnimatePresence>
        {dragOver && (
          <motion.div className="dropzone" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }}>
            <motion.div className="dropzone__card glass" initial={{ scale: 0.94 }} animate={{ scale: 1 }} exit={{ scale: 0.96 }} transition={spring.sheet}>
              <Icon.Down size={26} />
              <div className="strong">Drop to download</div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

/** Connects to the engine, streams events into the store, and raises completion toasts. */
function useEngine() {
  useEffect(() => {
    let unsub: (() => void) | undefined;
    let cancelled = false;
    const prev = new Map<string, DownloadStatus>();

    const onEvent = (e: EngineEvent) => {
      if (e.type === "updated" || e.type === "progress") {
        const list = e.type === "updated" ? [e.download] : e.updates;
        for (const d of list) {
          const before = prev.get(d.id);
          if (before && before !== d.status) {
            const full = e.type === "updated" ? e.download : getState().downloads[d.id];
            const name = full && "fileName" in full ? full.fileName : "Download";
            if (d.status === "completed") toast({ kind: "done", title: "Download complete", body: name, action: { label: "Open", run: () => actions.open(d.id) } });
            else if (d.status === "error") toast({ kind: "error", title: "Download failed", body: `${name}${full && "error" in full && full.error ? ` — ${full.error}` : ""}` });
            else if (d.status === "needs_refresh")
              toast({ kind: "error", title: "Link expired", body: name, action: { label: "Refresh", run: () => setState({ refreshId: d.id }) } });
          }
          prev.set(d.id, d.status);
        }
      } else if (e.type === "snapshot") {
        e.downloads.forEach((d) => prev.set(d.id, d.status));
      } else if (e.type === "added") {
        prev.set(e.download.id, e.download.status);
      }
      applyEvent(e);
    };

    (async () => {
      const api = await getApi();
      try {
        const settings = await api.getSettings();
        if (!cancelled) setState({ settings });
      } catch (err) {
        toast({ kind: "error", title: "Couldn't load settings", body: String(err) });
      }
      try {
        const u = await api.subscribe(onEvent);
        if (cancelled) u();
        else unsub = u;
      } catch (err) {
        setState({ ready: true });
        toast({ kind: "error", title: "Engine unavailable", body: String(err) }, 8000);
      }
    })();

    // Show the native window only after the first frame, avoiding a white flash.
    if (isTauri) {
      requestAnimationFrame(() =>
        requestAnimationFrame(async () => {
          const { getCurrentWindow } = await import("@tauri-apps/api/window");
          const w = getCurrentWindow();
          await w.show();
          await w.setFocus();
        }),
      );
    }

    return () => {
      cancelled = true;
      unsub?.();
    };
  }, []);
}

function useGlobalKeys() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = getState();
      const modal = s.addOpen || s.settingsOpen || s.extensionOpen || !!s.refreshId;
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "n" && !modal) {
        e.preventDefault();
        actions.openAdd();
      } else if (mod && e.key.toLowerCase() === "f" && !modal) {
        e.preventDefault();
        document.getElementById("search-input")?.focus();
      } else if (mod && e.key.toLowerCase() === "d" && !modal) {
        e.preventDefault();
        setState({ detailOpen: !s.detailOpen });
      } else if (mod && e.key === "," && !modal) {
        e.preventDefault();
        setState({ settingsOpen: true });
      }
    };
    const onPaste = (e: ClipboardEvent) => {
      const s = getState();
      if (s.addOpen || s.settingsOpen || s.extensionOpen || s.refreshId) return;
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
      const text = e.clipboardData?.getData("text") ?? "";
      if (looksLikeUrl(text)) {
        e.preventDefault();
        actions.openAdd(text.trim());
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("paste", onPaste);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("paste", onPaste);
    };
  }, []);
}

/** Mirrors overall progress onto the Windows taskbar button. */
function useTaskbarProgress() {
  const last = useRef("");
  useEffect(() => {
    if (!isTauri) return;
    const t = setInterval(async () => {
      const list = Object.values(getState().downloads).filter((d) => d.status === "downloading" && d.totalBytes);
      const total = list.reduce((a, d) => a + (d.totalBytes ?? 0), 0);
      const done = list.reduce((a, d) => a + d.downloadedBytes, 0);
      const key = list.length ? `n:${Math.floor((done / total) * 100)}` : "none";
      if (key === last.current) return;
      last.current = key;
      try {
        const { getCurrentWindow, ProgressBarStatus } = await import("@tauri-apps/api/window");
        await getCurrentWindow().setProgressBar(
          list.length ? { status: ProgressBarStatus.Normal, progress: Math.floor((done / total) * 100) } : { status: ProgressBarStatus.None },
        );
      } catch {
        /* not critical */
      }
    }, 1000);
    return () => clearInterval(t);
  }, []);
}
